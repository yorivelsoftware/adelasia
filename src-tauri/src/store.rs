use crate::family_graph::{self, FamilyGraph};
#[cfg(native_mac)]
use crate::person_edit::{self, FamilyEdit, FamilyTarget, PlaceInput, Relative, VitalDates};
use genealogy_core::{
    date,
    exchange::{self, Import, ImportReport},
    gedcom::{self, Version},
    model::{Entity, Kind},
};
use rusqlite::{
    backup::Backup, params, Connection, OpenFlags, OptionalExtension, Transaction,
    TransactionBehavior,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tempfile::{Builder, NamedTempFile};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const APPLICATION_ID: i32 = 1330009170;
const SCHEMA_VERSION: i32 = 1;
const BACKUP_INTERVAL: Duration = Duration::from_secs(900);
const IMPORT_LIMIT: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Change {
    before: Option<Entity>,
    after: Option<Entity>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Step {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    searches: Option<(String, String)>,
    changes: Vec<Change>,
    import: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) counts: BTreeMap<String, i64>,
    pub(crate) can_undo: bool,
    pub(crate) can_redo: bool,
    pub(crate) backup_warning: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    pub search: String,
    pub sort: String,
    pub filter: String,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Serialize)]
pub struct List {
    pub(crate) total: i64,
    pub(crate) rows: Vec<Entity>,
}

pub struct Store {
    pub(crate) path: PathBuf,
    db: Connection,
    last_backup: Option<SystemTime>,
    dirty: bool,
    backup_warning: Option<String>,
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path.as_os_str());
    name.push(suffix);
    PathBuf::from(name)
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn normalize(value: &str) -> String {
    if value.is_ascii() {
        return value.to_ascii_lowercase();
    }
    value
        .nfkd()
        .filter(|&ch| !is_combining_mark(ch))
        .flat_map(char::to_lowercase)
        .collect()
}

fn transaction(db: &mut Connection) -> rusqlite::Result<Transaction<'_>> {
    db.transaction_with_behavior(TransactionBehavior::Immediate)
}

fn read_json<T: DeserializeOwned>(input: &str) -> Result<T> {
    Ok(serde_json::from_str(input)?)
}

pub(crate) fn records(
    db: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> Result<Vec<Entity>> {
    let mut prepared = db.prepare_cached(sql)?;
    let rows = prepared.query_map(params, |row| row.get::<_, String>(0))?;
    rows.map(|row| read_json(&row?)).collect()
}

pub(crate) fn get(db: &Connection, id: &str) -> Result<Option<Entity>> {
    let value: Option<String> = db
        .query_row("SELECT payload FROM records WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    value.map(|value| read_json(&value)).transpose()
}

fn references(record: &Entity) -> HashSet<&str> {
    let data = &record.data;
    let mut refs: HashSet<_> = [
        &data.owner_id,
        &data.place_id,
        &data.parent_id,
        &data.repository_id,
        &data.source_id,
    ]
    .into_iter()
    .map(String::as_str)
    .filter(|value| !value.is_empty())
    .collect();
    refs.extend(data.members.iter().map(|member| member.person_id.as_str()));
    refs.remove("");
    refs
}

fn write_record(db: &Connection, record: &Entity) -> Result<()> {
    write_payload(db, record, &serde_json::to_string(record)?, false)
}

fn write_payload(db: &Connection, record: &Entity, payload: &str, new_import: bool) -> Result<()> {
    let data = &record.data;
    let mut search = vec![
        record.title.clone(),
        data.date.clone(),
        data.place_text.clone(),
        data.author.clone(),
        data.page.clone(),
        data.file_name.clone(),
        data.text.clone(),
        data.event_type.clone(),
    ];
    search.extend(data.names.iter().map(|name| name.display()));
    search.extend(data.place_aliases.iter().map(|a| a.name.clone()));
    search.extend(
        [&data.wiki_body, &data.wiki_activity, &data.wiki_nationality]
            .into_iter()
            .filter(|s| !s.is_empty())
            .cloned(),
    );
    let sort_name = if record.kind == Kind::Person {
        data.names.first().map_or_else(
            || record.title.clone(),
            |name| format!("{} {}", name.surname, name.given),
        )
    } else {
        record.title.clone()
    };
    db.prepare_cached(
        "INSERT INTO records VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
         ON CONFLICT(id) DO UPDATE SET kind=excluded.kind, sort_name=excluded.sort_name,
            search_text=excluded.search_text, owner_id=excluded.owner_id, date_key=excluded.date_key,
            event_type=excluded.event_type, living=excluded.living, payload=excluded.payload",
    )?.execute(params![record.id, record.kind.as_str(), normalize(&sort_name),
        normalize(&search.join(" ")), data.owner_id, date::ordering_key(&data.date), data.event_type,
        data.living, payload])?;
    if !new_import {
        db.prepare_cached("DELETE FROM record_refs WHERE record_id=?1")?
            .execute([&record.id])?;
    }
    let references = references(record);
    if references.is_empty() {
        return Ok(());
    }
    let mut insert = db.prepare_cached("INSERT INTO record_refs VALUES (?1,?2)")?;
    for target in references {
        insert.execute(params![record.id, target])?;
    }
    Ok(())
}

fn cursor(db: &Connection) -> Result<i64> {
    Ok(db.query_row(
        "SELECT CAST(value AS INTEGER) FROM metadata WHERE name='history_cursor'",
        [],
        |row| row.get(0),
    )?)
}

fn set_cursor(db: &Connection, sequence: i64) -> Result<()> {
    db.execute(
        "UPDATE metadata SET value=?1 WHERE name='history_cursor'",
        [sequence],
    )?;
    Ok(())
}

fn record_step(db: &Connection, step: &impl Serialize) -> Result<()> {
    let current = cursor(db)?;
    db.execute("DELETE FROM history WHERE sequence > ?1", [current])?;
    // A discarded import can no longer be replayed after branching.
    db.execute("DELETE FROM imports WHERE active=0", [])?;
    db.execute(
        "INSERT INTO history VALUES (?1,?2)",
        params![current + 1, serde_json::to_string(step)?],
    )?;
    set_cursor(db, current + 1)
}

#[cfg(native_mac)]
fn link_place(
    db: &Connection,
    event: &mut Entity,
    input: &PlaceInput,
    changes: &mut Vec<Change>,
) -> Result<()> {
    if !input.changed {
        return Ok(());
    }
    event.data.place_text = input.text.trim().to_owned();
    event.data.place_id.clear();
    let Some(place) = &input.selected else {
        return Ok(());
    };
    if !place.id.is_empty() {
        event.data.place_id.clone_from(&place.id);
        return Ok(());
    }
    let candidates = records(
        db,
        "SELECT payload FROM records WHERE kind='place' AND sort_name=?1",
        [normalize(&place.title)],
    )?;
    let mut place = place.clone();
    if let Some(mut found) =
        candidates
            .into_iter()
            .find(|e| match (e.data.latitude, e.data.longitude) {
                (Some(lat), Some(lon)) => {
                    place.data.latitude.is_some_and(|x| (x - lat).abs() < 0.001)
                        && place
                            .data
                            .longitude
                            .is_some_and(|x| (x - lon).abs() < 0.001)
                }
                (None, None) => true,
                _ => false,
            })
    {
        if found.data.latitude.is_none() {
            found.data.latitude = place.data.latitude;
            found.data.longitude = place.data.longitude;
        }
        place = found;
    }
    event.data.place_id = save_record(db, place, changes)?.id;
    Ok(())
}

fn save_record(db: &Connection, mut record: Entity, changes: &mut Vec<Change>) -> Result<Entity> {
    if record.id.is_empty() {
        record.id = Uuid::new_v4().to_string();
    }
    record.normalize();
    let before = get(db, &record.id)?;
    if let Some(previous) = &before {
        if previous.kind != record.kind {
            return Err("The record type cannot be changed.".into());
        }
        record
            .data
            .stored_file
            .clone_from(&previous.data.stored_file);
    } else {
        record.data.stored_file.clear();
    }
    validate(db, &record, before.as_ref())?;
    if before.as_ref() != Some(&record) {
        write_record(db, &record)?;
        changes.push(Change {
            before,
            after: Some(record.clone()),
        });
    }
    Ok(record)
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut temp = NamedTempFile::new_in(parent(path))?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    Ok(())
}

pub(crate) fn protected_file(path: &Path) -> Result<File> {
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err("File is missing or is not a regular file.".into());
    }
    Ok(File::open(path)?)
}

pub(crate) fn list_records(db: &Connection, kind: Kind, query: Query) -> Result<List> {
    let search = normalize(query.search.trim());
    let additional = match query.filter.as_str() {
        "living" if kind == Kind::Person => " AND living=1",
        "other" if kind == Kind::Person => " AND living=0",
        "linked" => {
            " AND (EXISTS(SELECT 1 FROM record_refs WHERE record_id=records.id)
                            OR EXISTS(SELECT 1 FROM record_refs WHERE target_id=records.id))"
        }
        "unlinked" => {
            " AND NOT EXISTS(SELECT 1 FROM record_refs WHERE record_id=records.id)
                            AND NOT EXISTS(SELECT 1 FROM record_refs WHERE target_id=records.id)"
        }
        _ => "",
    };
    let predicate = format!("kind=?1 AND (?2='' OR instr(search_text,?2)>0){additional}");
    let ordering = match query.sort.as_str() {
        "desc" => "sort_name DESC, id DESC",
        "date" if kind == Kind::Event => "date_key IS NULL, date_key, sort_name, id",
        _ => "sort_name, id",
    };
    let values = params![kind.as_str(), search];
    let total = db.query_row(
        &format!("SELECT count(*) FROM records WHERE {predicate}"),
        values,
        |row| row.get(0),
    )?;
    let limit = if query.limit == 0 {
        80
    } else {
        query.limit.min(200)
    };
    let rows = records(
        db,
        &format!(
            "SELECT payload FROM records WHERE {predicate} ORDER BY {ordering} LIMIT ?3 OFFSET ?4"
        ),
        params![kind.as_str(), search, limit, query.offset],
    )?;
    Ok(List { total, rows })
}

impl Store {
    pub fn convert(source: &Path, path: &Path) -> Result<(Self, ImportReport)> {
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("oftree"))
        {
            return Err("Estensione richiesta .oftree".into());
        }
        // Build in a private directory on the destination volume so invalid
        // input or a name collision cannot overwrite an existing tree.
        let temp = tempfile::tempdir_in(path.parent().ok_or("Cartella non disponibile")?)?;
        let file = temp.path().join("import.oftree");
        let mut store = Store::create(&file)?;
        let report = store.import_path(source)?;
        drop(store);
        let mut copy = tempfile::NamedTempFile::new_in(temp.path())?;
        std::io::copy(&mut std::fs::File::open(file)?, &mut copy)?;
        copy.as_file().sync_all()?;
        copy.persist_noclobber(path)?;
        Ok((Self::open(path)?, report))
    }

    pub fn create(path: &Path) -> Result<Self> {
        OpenOptions::new().create_new(true).write(true).open(path)?;
        match Self::connect(path, true) {
            Ok(store) => Ok(store),
            Err(error) => {
                let _ = fs::remove_file(path);
                Err(error)
            }
        }
    }

    pub fn open(path: &Path) -> Result<Self> {
        protected_file(path)?;
        Self::connect(path, false)
    }

    fn connect(path: &Path, new: bool) -> Result<Self> {
        let path = path.canonicalize()?;
        let mut db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.busy_timeout(Duration::from_secs(5))?;
        let (app_id, version): (i32, i32) = (
            db.pragma_query_value(None, "application_id", |row| row.get(0))?,
            db.pragma_query_value(None, "user_version", |row| row.get(0))?,
        );
        if !new && app_id != APPLICATION_ID {
            return Err("This file is not an Adelasia tree.".into());
        }
        if version > SCHEMA_VERSION {
            return Err("This tree requires a newer version of the application.".into());
        }
        db.pragma_update(None, "foreign_keys", "ON")?;
        db.pragma_update(None, "journal_mode", "DELETE")?;
        db.pragma_update(None, "synchronous", "FULL")?;
        if version < 1 {
            let tx = transaction(&mut db)?;
            tx.execute_batch(include_str!("../migrations/001_initial.sql"))?;
            tx.commit()?;
        }
        let mut store = Self {
            path,
            db,
            last_backup: None,
            dirty: false,
            backup_warning: None,
        };
        if !new {
            store.backup_if_due(true);
        }
        Ok(store)
    }

    pub fn summary(&self) -> Result<Summary> {
        let mut query = self
            .db
            .prepare_cached("SELECT kind, COUNT(*) FROM records GROUP BY kind")?;
        let counts = query
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let sequence = cursor(&self.db)?;
        let can_redo = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM history WHERE sequence>?1)",
            [sequence],
            |row| row.get(0),
        )?;
        Ok(Summary {
            name: self
                .path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            path: self.path.clone(),
            counts,
            can_undo: sequence > 0,
            can_redo,
            backup_warning: self.backup_warning.clone(),
        })
    }

    pub fn list(&self, kind: Kind, query: Query) -> Result<List> {
        list_records(&self.db, kind, query)
    }

    #[cfg(native_mac)]
    pub fn native_graph(&self, focus: &str, levels: usize) -> Result<Option<FamilyGraph>> {
        self.graph_portraits(family_graph::load_native(&self.db, focus, levels)?, 512)
    }

    pub fn entire_tree(&self, focus: &str, portrait_size: u32) -> Result<Option<FamilyGraph>> {
        self.graph_portraits(family_graph::load_all(&self.db, focus)?, portrait_size)
    }

    pub fn get(&self, id: &str) -> Result<Option<Entity>> {
        get(&self.db, id)
    }

    pub fn related(&self, id: &str) -> Result<Vec<Entity>> {
        records(
            &self.db,
            "SELECT r.payload FROM record_refs x JOIN records r ON r.id=x.record_id
            WHERE x.target_id=?1 ORDER BY r.date_key IS NULL, r.date_key, r.sort_name, r.id",
            [id],
        )
    }

    pub fn family_graph(&self, focus: &str, levels: u8) -> Result<Option<FamilyGraph>> {
        self.graph_portraits(family_graph::load(&self.db, focus, levels)?, 192)
    }

    fn graph_portraits(
        &self,
        graph: Option<FamilyGraph>,
        size: u32,
    ) -> Result<Option<FamilyGraph>> {
        let Some(mut graph) = graph else {
            return Ok(None);
        };
        for (person_id, details) in &mut graph.details {
            details.portrait = self.portrait_at(person_id, size)?;
        }
        Ok(Some(graph))
    }

    pub fn birth_places(&self) -> Result<Vec<crate::birth_places::BirthPlace>> {
        crate::birth_places::load(&self.db)
    }

    pub fn person_portrait(&self, person_id: &str) -> Result<Option<String>> {
        self.portrait_at(person_id, 192)
    }

    fn portrait_at(&self, person_id: &str, size: u32) -> Result<Option<String>> {
        let media = records(
            &self.db,
            "SELECT payload FROM records WHERE kind='media' AND owner_id=?1
            AND coalesce(json_extract(payload,'$.data.storedFile'),'') <> ''
            ORDER BY coalesce(json_extract(payload,'$.data.portrait'),0) DESC, rowid LIMIT 20",
            [person_id],
        )?;
        for attachment in media {
            if let Some(thumbnail) = self.thumbnail(&attachment.data.stored_file, size) {
                return Ok(Some(thumbnail));
            }
        }
        Ok(None)
    }

    pub(crate) fn decode_image(path: &Path) -> Option<image::DynamicImage> {
        use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
        use std::io::BufReader;

        let file = protected_file(path).ok()?;
        if file.metadata().ok()?.len() > 20 * 1024 * 1024 {
            return None;
        }
        let mut reader = ImageReader::new(BufReader::new(file))
            .with_guessed_format()
            .ok()?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(12_000);
        limits.max_image_height = Some(12_000);
        limits.max_alloc = Some(96 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = reader.into_decoder().ok()?;
        let orientation = decoder.orientation().ok();
        let mut source = DynamicImage::from_decoder(decoder).ok()?;
        if let Some(orientation) = orientation {
            source.apply_orientation(orientation);
        }
        Some(source)
    }

    fn thumbnail(&self, stored_file: &str, size: u32) -> Option<String> {
        use base64::{engine::general_purpose::STANDARD, Engine};
        use std::io::Cursor;
        let source = Self::decode_image(&self.media_path(stored_file).ok()?)?;
        let mut output = Cursor::new(Vec::new());
        source
            .thumbnail(size, size)
            .write_to(&mut output, image::ImageFormat::Png)
            .ok()?;
        Some(format!(
            "data:image/png;base64,{}",
            STANDARD.encode(output.into_inner())
        ))
    }

    #[cfg(native_mac)]
    pub fn save_event(&mut self, mut event: Entity, place: &PlaceInput) -> Result<Entity> {
        let tx = transaction(&mut self.db)?;
        let mut changes = Vec::new();
        link_place(&tx, &mut event, place, &mut changes)?;
        let saved = save_record(&tx, event, &mut changes)?;
        if !changes.is_empty() {
            record_step(
                &tx,
                &Step {
                    changes,
                    import: None,
                    searches: None,
                },
            )?;
        }
        tx.commit()?;
        self.changed(false);
        Ok(saved)
    }

    pub fn save(&mut self, record: Entity) -> Result<Entity> {
        let tx = transaction(&mut self.db)?;
        let mut changes = Vec::new();
        let saved = save_record(&tx, record, &mut changes)?;
        if !changes.is_empty() {
            record_step(
                &tx,
                &Step {
                    changes,
                    import: None,
                    searches: None,
                },
            )?;
        }
        tx.commit()?;
        self.changed(false);
        Ok(saved)
    }

    #[cfg(native_mac)]
    pub fn vital_dates(&self, person: &str) -> Result<VitalDates> {
        VitalDates::load(&self.db, person)
    }

    #[cfg(native_mac)]
    pub fn parents(&self, person: &str) -> Result<Vec<Entity>> {
        person_edit::parents(&self.db, person)
    }

    #[cfg(native_mac)]
    pub fn family_options(
        &self,
        anchor: &str,
        relative: Relative,
    ) -> Result<Vec<(FamilyTarget, String)>> {
        person_edit::family_options(&self.db, anchor, relative)
    }

    #[cfg(native_mac)]
    pub fn save_person(
        &mut self,
        record: Entity,
        dates: &VitalDates,
        family: Option<&FamilyEdit>,
    ) -> Result<Entity> {
        if record.kind != Kind::Person {
            return Err("La scheda deve essere una persona.".into());
        }
        if record.title.trim().is_empty()
            && record
                .data
                .names
                .iter()
                .all(|name| name.display().is_empty())
        {
            return Err("Inserisci almeno nome o cognome.".into());
        }
        let tx = transaction(&mut self.db)?;
        let existing = !record.id.is_empty();
        if existing && get(&tx, &record.id)?.is_none() {
            return Err("La persona non è più presente.".into());
        }
        let mut changes = Vec::new();
        let saved = save_record(&tx, record, &mut changes)?;
        for (input, tag, label) in [
            (&dates.birth, "BIRT", "Nascita"),
            (&dates.death, "DEAT", "Morte"),
        ] {
            if let Some(mut event) = input.changed_event(&tx, &saved.id, tag, label)? {
                link_place(&tx, &mut event, &input.place, &mut changes)?;
                save_record(&tx, event, &mut changes)?;
            }
        }
        if let Some(edit) = family {
            let family = edit.apply(&tx, &saved, existing)?;
            save_record(&tx, family, &mut changes)?;
        }
        if !changes.is_empty() {
            record_step(
                &tx,
                &Step {
                    changes,
                    import: None,
                    searches: None,
                },
            )?;
        }
        tx.commit()?;
        self.changed(false);
        Ok(saved)
    }

    #[cfg(native_mac)]
    pub fn link_relative(&mut self, id: &str, edit: &FamilyEdit) -> Result<Entity> {
        let tx = transaction(&mut self.db)?;
        let person = get(&tx, id)?
            .filter(|row| row.kind == Kind::Person)
            .ok_or("La persona da collegare non è più presente.")?;
        let family = edit.apply(&tx, &person, true)?;
        let mut changes = Vec::new();
        save_record(&tx, family, &mut changes)?;
        record_step(
            &tx,
            &Step {
                changes,
                import: None,
                searches: None,
            },
        )?;
        tx.commit()?;
        self.changed(false);
        Ok(person)
    }

    #[cfg(native_mac)]
    pub fn merge_people(&mut self, keep: &str, remove: &str) -> Result<Entity> {
        use genealogy_core::model::Role;
        let tx = transaction(&mut self.db)?;
        let person = |id: &str| -> Result<Entity> {
            get(&tx, id)?
                .filter(|r| r.kind == Kind::Person)
                .ok_or_else(|| "Persona non disponibile".into())
        };
        let mut main = person(keep)?;
        let other = person(remove)?;
        if person_edit::reaches_descendant(&tx, keep, remove)?
            || person_edit::reaches_descendant(&tx, remove, keep)?
        {
            return Err("La fusione creerebbe un ciclo genealogico.".into());
        }
        let mut changes = Vec::new();
        for name in &other.data.names {
            if !main.data.names.contains(name) {
                main.data.names.push(name.clone())
            }
        }
        if main.data.sex.is_empty() {
            main.data.sex.clone_from(&other.data.sex);
        }
        main.data.living |= other.data.living;
        for (field, value) in [
            (&mut main.data.wiki_body, &other.data.wiki_body),
            (&mut main.data.text, &other.data.text),
        ] {
            if field != value && !value.is_empty() {
                if !field.is_empty() {
                    field.push_str("\n\n");
                }
                field.push_str(value);
            }
        }
        for (label, field, value) in [
            (
                "Attività",
                &mut main.data.wiki_activity,
                &other.data.wiki_activity,
            ),
            (
                "Nazionalità",
                &mut main.data.wiki_nationality,
                &other.data.wiki_nationality,
            ),
        ] {
            if field.is_empty() {
                field.clone_from(value)
            } else if value != field && !value.is_empty() {
                main.data
                    .wiki_body
                    .push_str(&format!("\n\n{label} · {value}"))
            }
        }
        let main = save_record(&tx, main, &mut changes)?;
        for mut row in records(&tx,"SELECT payload FROM records r JOIN record_refs x ON r.id=x.record_id WHERE x.target_id=?1",[remove])?{
            if row.data.owner_id==remove{row.data.owner_id=keep.into();}
            if row.kind==Kind::Family{
                let previous=row.data.members.iter().find(|m|m.person_id==keep).cloned();
                if let Some(existing)=previous{
                    if existing.role==Role::Partner || row.data.members.iter().any(|m|m.person_id==remove&&(m.role!=existing.role||m.relationship!=existing.relationship)){
                        return Err("Conflitto nello stesso nucleo. Controlla partner e filiazione.".into());
                    }
                    row.data.members.retain(|m|m.person_id!=remove);
                }else{
                    for m in &mut row.data.members{if m.person_id==remove{m.person_id=keep.into();}}
                }
            }
            save_record(&tx,row,&mut changes)?;
        }
        let mut searches = None;
        if let Some(original) = tx
            .query_row(
                "SELECT value FROM metadata WHERE name='explore_searches'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            let mut saved: crate::explore::SavedSearches = read_json(&original)?;
            for group in &mut saved.groups {
                if group.ids.iter().any(|id| id == remove) {
                    group.ids.retain(|id| id != remove);
                    if !group.ids.iter().any(|id| id == keep) {
                        group.ids.push(keep.to_owned());
                    }
                }
            }
            let updated = serde_json::to_string(&saved)?;
            tx.execute(
                "UPDATE metadata SET value=?1 WHERE name='explore_searches'",
                [&updated],
            )?;
            searches = Some((original, updated));
        }
        tx.execute("DELETE FROM records WHERE id=?1", [remove])?;
        changes.push(Change {
            before: Some(other),
            after: None,
        });
        record_step(
            &tx,
            &Step {
                changes,
                import: None,
                searches,
            },
        )?;
        tx.commit()?;
        self.changed(false);
        Ok(main)
    }

    pub fn delete(&mut self, id: &str) -> Result<()> {
        let tx = transaction(&mut self.db)?;
        let mut deleted = BTreeMap::new();
        let mut pending = vec![id.to_owned()];
        while let Some(id) = pending.pop() {
            if deleted.contains_key(&id) {
                continue;
            }
            if let Some(record) = get(&tx, &id)? {
                pending.extend(
                    records(&tx, "SELECT payload FROM records WHERE owner_id=?1", [&id])?
                        .into_iter()
                        .map(|child| child.id),
                );
                deleted.insert(id, record);
            }
        }
        if deleted.is_empty() {
            return Ok(());
        }
        let mut modified = BTreeMap::new();
        for id in deleted.keys() {
            let referring = records(&tx, "SELECT r.payload FROM record_refs x JOIN records r ON r.id=x.record_id WHERE x.target_id=?1", [id])?;
            for record in referring {
                if !deleted.contains_key(&record.id) {
                    modified.entry(record.id.clone()).or_insert(record);
                }
            }
        }
        let mut changes = Vec::new();
        for before in modified.into_values() {
            let mut after = before.clone();
            let data = &mut after.data;
            for reference in [
                &mut data.parent_id,
                &mut data.place_id,
                &mut data.source_id,
                &mut data.repository_id,
            ] {
                if deleted.contains_key(reference.as_str()) {
                    reference.clear();
                }
            }
            data.members
                .retain(|member| !deleted.contains_key(&member.person_id));
            write_record(&tx, &after)?;
            changes.push(Change {
                before: Some(before),
                after: Some(after),
            });
        }
        for before in deleted.into_values() {
            tx.execute("DELETE FROM records WHERE id=?1", [&before.id])?;
            changes.push(Change {
                before: Some(before),
                after: None,
            });
        }
        record_step(
            &tx,
            &Step {
                changes,
                import: None,
                searches: None,
            },
        )?;
        tx.commit()?;
        self.changed(false);
        Ok(())
    }

    pub fn history(&mut self, redo: bool) -> Result<()> {
        let tx = transaction(&mut self.db)?;
        let current = cursor(&tx)?;
        let sequence = if redo { current + 1 } else { current };
        let payload: Option<String> = tx
            .query_row(
                "SELECT payload FROM history WHERE sequence=?1",
                [sequence],
                |row| row.get(0),
            )
            .optional()?;
        let Some(payload) = payload else {
            return Ok(());
        };
        let step: Step = read_json(&payload)?;
        for change in step.changes {
            let (restore, remove) = if redo {
                (change.after, change.before)
            } else {
                (change.before, change.after)
            };
            if let Some(record) = restore {
                write_record(&tx, &record)?;
            } else if let Some(record) = remove {
                tx.prepare_cached("DELETE FROM records WHERE id=?1")?
                    .execute([record.id])?;
            }
        }
        if let Some((before, after)) = step.searches {
            let (from, to) = if redo {
                (before, after)
            } else {
                (after, before)
            };
            tx.execute(
                "UPDATE metadata SET value=?1 WHERE name='explore_searches' AND value=?2",
                params![to, from],
            )?;
        }
        if let Some(id) = step.import {
            tx.execute(
                "UPDATE imports SET active=?2 WHERE id=?1",
                params![id, redo],
            )?;
        }
        set_cursor(&tx, if redo { sequence } else { sequence - 1 })?;
        tx.commit()?;
        self.changed(false);
        Ok(())
    }

    pub fn import_bytes(&mut self, bytes: &[u8]) -> Result<ImportReport> {
        let document = gedcom::parse(bytes)?;
        let import = Import {
            id: Uuid::new_v4().to_string(),
            document,
        };
        let projected = exchange::project(&import);
        let report = exchange::report(&import, &projected);
        let tx = transaction(&mut self.db)?;
        // Imported IDs have a fresh UUID namespace. Reuse each serialized
        // entity for the undo log instead of building a second copy.
        #[derive(Serialize)]
        struct Insert {
            before: Option<()>,
            after: Box<serde_json::value::RawValue>,
        }
        #[derive(Serialize)]
        struct ImportStep {
            changes: Vec<Insert>,
            import: String,
        }
        let mut changes = Vec::with_capacity(projected.len());
        for row in projected {
            let after = serde_json::value::to_raw_value(&row.entity)?;
            write_payload(&tx, &row.entity, after.get(), true)?;
            changes.push(Insert {
                before: None,
                after,
            });
        }
        tx.execute(
            "INSERT INTO imports VALUES (?1,1,?2)",
            params![import.id, serde_json::to_string(&import)?],
        )?;
        record_step(
            &tx,
            &ImportStep {
                changes,
                import: import.id,
            },
        )?;
        tx.commit()?;
        self.changed(true);
        Ok(report)
    }

    pub fn import_path(&mut self, path: &Path) -> Result<ImportReport> {
        if protected_file(path)?.metadata()?.len() > IMPORT_LIMIT {
            return Err("GEDCOM file exceeds 256 MiB.".into());
        }
        self.import_bytes(&fs::read(path)?)
    }

    pub fn export(&self, path: &Path, version: Version, product: &str) -> Result<Vec<String>> {
        if path.exists() && path.canonicalize()? == self.path {
            return Err("Choose a GEDCOM file outside the active database.".into());
        }
        let tx = self.db.unchecked_transaction()?;
        let mut entities = records(&tx, "SELECT payload FROM records ORDER BY rowid", [])?;
        let raw = {
            let mut sql =
                tx.prepare_cached("SELECT payload FROM imports WHERE active=1 ORDER BY rowid")?;
            let rows = sql.query_map([], |row| row.get::<_, String>(0))?;
            rows.map(|row| read_json::<Import>(&row?))
                .collect::<Result<Vec<_>>>()?
        };
        tx.commit()?;
        let media_folder = sibling(path, ".media");
        let folder_name = media_folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        for entity in entities
            .iter_mut()
            .filter(|entity| !entity.data.stored_file.is_empty())
        {
            let source = self.media_path(&entity.data.stored_file)?;
            fs::create_dir_all(&media_folder)?;
            let target = media_folder.join(&entity.data.stored_file);
            if source != target.canonicalize().unwrap_or_default() {
                let mut temp = NamedTempFile::new_in(&media_folder)?;
                std::io::copy(&mut protected_file(&source)?, &mut temp)?;
                temp.as_file().sync_all()?;
                temp.persist(&target)?;
            }
            entity.data.file_name = format!("{folder_name}/{}", entity.data.stored_file);
        }
        let document = exchange::export(&entities, &raw, version, product);
        write_atomic(path, document.render().as_bytes())?;
        Ok(document.warnings)
    }

    pub fn explore_records(&self) -> Result<Vec<Entity>> {
        records(
            &self.db,
            "SELECT payload FROM records ORDER BY sort_name,id",
            [],
        )
    }

    #[cfg(native_mac)]
    pub fn explore_preferences(&self) -> Result<crate::explore::SavedSearches> {
        let json: Option<String> = self
            .db
            .query_row(
                "SELECT value FROM metadata WHERE name='explore_searches'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        json.map_or_else(|| Ok(Default::default()), |value| read_json(&value))
    }

    #[cfg(native_mac)]
    pub fn save_explore_preferences(&self, saved: &crate::explore::SavedSearches) -> Result<()> {
        self.db.execute(
            "INSERT INTO metadata(name,value) VALUES ('explore_searches',?1)
           ON CONFLICT(name) DO UPDATE SET value=excluded.value",
            [serde_json::to_string(saved)?],
        )?;
        Ok(())
    }

    #[cfg(native_mac)]
    pub fn attachment_image(&self, id: &str) -> Result<image::DynamicImage> {
        let row = self
            .get(id)?
            .filter(|row| row.kind == Kind::Media)
            .ok_or("Seleziona un allegato fotografico.")?;
        Self::decode_image(&self.media_path(&row.data.stored_file)?).ok_or_else(|| {
            "Immagine non leggibile. Usa PNG, JPEG, GIF o WebP fino a 20 MiB.".into()
        })
    }

    #[cfg(native_mac)]
    pub fn attach_portrait(&mut self, path: &Path, person_id: String) -> Result<Entity> {
        if self
            .get(&person_id)?
            .is_none_or(|person| person.kind != Kind::Person)
        {
            return Err("Seleziona una persona.".into());
        }
        Self::decode_image(path).ok_or("Usa una foto PNG, JPEG, GIF o WebP fino a 20 MiB.")?;
        self.attach_file(path, person_id, true)
    }

    pub fn attach(&mut self, path: &Path, owner_id: String) -> Result<Entity> {
        self.attach_file(path, owner_id, false)
    }

    fn attach_file(&mut self, path: &Path, owner_id: String, portrait: bool) -> Result<Entity> {
        let name = path
            .file_name()
            .ok_or("Missing attachment filename.")?
            .to_string_lossy()
            .into_owned();
        let id = Uuid::new_v4().to_string();
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let stored_file = if !extension.is_empty()
            && extension.len() <= 10
            && extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
        {
            format!("{id}.{extension}")
        } else {
            id.clone()
        };
        let mut entity = Entity::new(&id, Kind::Media, &name);
        entity.data.owner_id = owner_id;
        entity.data.file_name = name;
        entity.data.stored_file = stored_file.clone();
        entity.data.media_type = extension;
        entity.data.portrait = portrait;

        let mut source = protected_file(path)?;
        let destination = self.media_path(&stored_file)?;
        let tx = transaction(&mut self.db)?;
        validate(&tx, &entity, None)?;
        fs::create_dir_all(parent(&destination))?;
        let mut temp = NamedTempFile::new_in(parent(&destination))?;
        std::io::copy(&mut source, &mut temp)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(&destination)?;
        let mut changes = Vec::new();
        if portrait {
            let previous = records(
                &tx,
                "SELECT payload FROM records WHERE kind='media' AND owner_id=?1
                AND json_extract(payload,'$.data.portrait')=1",
                [&entity.data.owner_id],
            )?;
            for mut item in previous {
                item.data.portrait = false;
                save_record(&tx, item, &mut changes)?;
            }
        }
        // Keep the copied blob if SQLite reports an uncertain commit result.
        write_record(&tx, &entity)?;
        changes.push(Change {
            before: None,
            after: Some(entity.clone()),
        });
        record_step(
            &tx,
            &Step {
                changes,
                import: None,
                searches: None,
            },
        )?;
        tx.commit()?;
        self.changed(false);
        Ok(entity)
    }

    fn media_path(&self, stored_file: &str) -> Result<PathBuf> {
        let (id, extension) = stored_file.split_once('.').unwrap_or((stored_file, ""));
        if Uuid::parse_str(id).is_err()
            || !extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
        {
            return Err("Invalid stored attachment name.".into());
        }
        let dir = sibling(&self.path, ".media");
        if dir.exists() && !fs::symlink_metadata(&dir)?.file_type().is_dir() {
            return Err("The media directory must be a local directory.".into());
        }
        Ok(dir.join(stored_file))
    }

    pub fn preview(&self, id: &str) -> Result<Option<String>> {
        use base64::{engine::general_purpose::STANDARD, Engine};
        use std::io::Read;
        let entity = self.get(id)?.ok_or("Attachment was removed.")?;
        if entity.kind != Kind::Media || entity.data.stored_file.is_empty() {
            return Ok(None);
        }
        let path = self.media_path(&entity.data.stored_file)?;
        let mut file = protected_file(&path)?;
        if file.metadata()?.len() > 20 * 1024 * 1024 {
            return Ok(None);
        }
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;
        let mime = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
            "image/png"
        } else if data.starts_with(b"\xff\xd8\xff") {
            "image/jpeg"
        } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
            "image/gif"
        } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
            "image/webp"
        } else {
            return Ok(None);
        };
        Ok(Some(format!(
            "data:{mime};base64,{}",
            STANDARD.encode(data)
        )))
    }

    pub fn save_attachment(&self, id: &str, path: &Path) -> Result<()> {
        if path.exists() && path.canonicalize()? == self.path {
            return Err("Choose a destination outside the active database.".into());
        }
        let entity = self.get(id)?.ok_or("Attachment was removed.")?;
        let mut file = protected_file(&self.media_path(&entity.data.stored_file)?)?;
        let mut temporary = NamedTempFile::new_in(parent(path))?;
        std::io::copy(&mut file, &mut temporary)?;
        temporary.as_file().sync_all()?;
        temporary.persist(path)?;
        Ok(())
    }

    pub fn flush_backup(&mut self) {
        if self.dirty {
            self.backup_if_due(true);
        }
    }

    fn changed(&mut self, snapshot_now: bool) {
        self.dirty = true;
        self.backup_if_due(snapshot_now);
    }

    fn backup_if_due(&mut self, force: bool) {
        if !force
            && self
                .last_backup
                .and_then(|time| time.elapsed().ok())
                .is_some_and(|elapsed| elapsed < BACKUP_INTERVAL)
        {
            return;
        }
        let result = self.backup();
        self.last_backup = Some(SystemTime::now());
        self.dirty = result.is_err();
        self.backup_warning = result.err().map(|error| error.to_string());
    }

    fn backup(&self) -> Result<()> {
        let root = sibling(&self.path, ".backup");
        if root.exists() && !fs::symlink_metadata(&root)?.file_type().is_dir() {
            return Err("The backup directory must be a local directory.".into());
        }
        fs::create_dir_all(&root)?;
        let staged = Builder::new().prefix(".staging-").tempdir_in(&root)?;
        let database_file = self.path.file_name().ok_or("Invalid database name.")?;
        let staged_db = staged.path().join(database_file);
        let mut destination = Connection::open(&staged_db)?;
        Backup::new(&self.db, &mut destination)?.run_to_completion(
            512,
            Duration::from_millis(10),
            None,
        )?;
        drop(destination);
        let media_folder = sibling(&self.path, ".media");
        if media_folder.exists() {
            if !fs::symlink_metadata(&media_folder)?.file_type().is_dir() {
                return Err("The media directory must be a local directory.".into());
            }
            let snapshot_folder = sibling(&staged_db, ".media");
            fs::create_dir(&snapshot_folder)?;
            for item in fs::read_dir(media_folder)? {
                let item = item?;
                if item.file_type()?.is_file() {
                    fs::copy(item.path(), snapshot_folder.join(item.file_name()))?;
                }
            }
        }
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        fs::rename(
            staged.path(),
            root.join(format!("snapshot-{timestamp}-{}", Uuid::new_v4())),
        )?;
        let mut snapshots = Vec::new();
        for item in fs::read_dir(&root)? {
            let item = item?;
            let name = item.file_name();
            if item.file_type()?.is_dir()
                && name
                    .to_string_lossy()
                    .strip_prefix("snapshot-")
                    .and_then(|suffix| suffix.split_once('-'))
                    .is_some_and(|(stamp, id)| {
                        stamp.parse::<u128>().is_ok() && Uuid::parse_str(id).is_ok()
                    })
            {
                snapshots.push(item.path());
            }
        }
        snapshots.sort_unstable();
        let remove = snapshots.len().saturating_sub(3);
        for snapshot in snapshots.into_iter().take(remove) {
            fs::remove_dir_all(snapshot)?;
        }
        Ok(())
    }
}

fn validate(db: &Connection, entity: &Entity, before: Option<&Entity>) -> Result<()> {
    let fields = &entity.data;
    if matches!(
        entity.kind,
        Kind::Person | Kind::Place | Kind::Source | Kind::Repository | Kind::Task
    ) && entity.title.is_empty()
    {
        return Err("A name or title is required.".into());
    }
    if fields
        .latitude
        .is_some_and(|value| !(-90.0..=90.0).contains(&value))
        || fields
            .longitude
            .is_some_and(|value| !(-180.0..=180.0).contains(&value))
    {
        return Err("Coordinates are outside their valid range.".into());
    }
    let old_references = before.map(references).unwrap_or_default();
    for target in references(entity) {
        if target == entity.id {
            return Err("A record cannot reference itself.".into());
        }
        if !old_references.contains(target) && get(db, target)?.is_none() {
            return Err("A linked record does not exist in this tree.".into());
        }
    }
    for (field, allowed) in [
        (&fields.parent_id, &[Kind::Place][..]),
        (&fields.place_id, &[Kind::Place][..]),
        (&fields.repository_id, &[Kind::Repository][..]),
        (&fields.source_id, &[Kind::Source][..]),
    ] {
        if !field.is_empty() && get(db, field)?.is_some_and(|value| !allowed.contains(&value.kind))
        {
            return Err("A linked record has the wrong type.".into());
        }
    }
    let mut members = HashSet::new();
    for member in &fields.members {
        if !members.insert(&member.person_id) {
            return Err("A person can appear only once in the same family.".into());
        }
        if get(db, &member.person_id)?.is_some_and(|person| person.kind != Kind::Person) {
            return Err("A family member must be a person.".into());
        }
    }
    for (initial, owner) in [(&fields.parent_id, false), (&fields.owner_id, true)] {
        let mut current = initial.clone();
        let mut seen = HashSet::new();
        while !current.is_empty() && seen.insert(current.clone()) {
            if current == entity.id {
                return Err("The relationship would create a cycle.".into());
            }
            current = get(db, &current)?.map_or_else(String::new, |value| {
                if owner {
                    value.data.owner_id
                } else {
                    value.data.parent_id
                }
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use genealogy_core::model::{Member, Name, Relationship, Role};
    use std::{fmt::Write as _, time::Instant};

    const SAMPLE: &[u8] = include_bytes!("../../samples/valdieri-7.ged");

    #[test]
    fn saves_reopens_and_undoes_changes_in_each_tree() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("Valdieri.oftree");
        let mut store = Store::create(&path)?;
        assert!(Store::create(&path).is_err());
        let mut person = Entity::new("", Kind::Person, "");
        person.data.names = vec![Name {
            given: "Áda".into(),
            surname: "Valdieri".into(),
            ..Name::default()
        }];
        person.data.living = true;
        let person = store.save(person)?;
        let mut family = Entity::new("", Kind::Family, "Valdieri");
        family.data.members.push(Member {
            person_id: person.id.clone(),
            role: Role::Child,
            relationship: Relationship::Adoptive,
        });
        let family = store.save(family)?;
        assert_eq!(
            store
                .list(
                    Kind::Person,
                    Query {
                        search: "ada".into(),
                        filter: "living".into(),
                        ..Query::default()
                    }
                )?
                .total,
            1
        );
        assert!(store
            .related(&person.id)?
            .iter()
            .any(|record| record.id == family.id));

        let mut note = Entity::new("", Kind::Note, "A note");
        note.data.owner_id = person.id.clone();
        let note = store.save(note)?;
        let png_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/icon.png");
        let photo = store.attach(&png_path, person.id.clone())?;
        assert!(store
            .preview(&photo.id)?
            .unwrap()
            .starts_with("data:image/png;base64,"));
        let export = temp.path().join("family.ged");
        store.export(&export, Version::V7, "TEST")?;
        assert!(sibling(&export, ".media")
            .join(&photo.data.stored_file)
            .is_file());
        let exported = gedcom::parse(&fs::read(&export)?)?;
        let person_ref = exported
            .roots
            .iter()
            .find(|node| node.tag == "INDI")
            .unwrap();
        let media = exported
            .roots
            .iter()
            .find(|node| node.tag == "OBJE")
            .unwrap();
        assert_eq!(person_ref.value("OBJE"), media.xref.as_deref().unwrap());
        assert_eq!(media.child("FILE").unwrap().value("FORM"), "image/png");

        store.delete(&person.id)?;
        assert!(store.get(&note.id)?.is_none());
        assert!(store.get(&photo.id)?.is_none());
        assert!(store.get(&family.id)?.unwrap().data.members.is_empty());
        drop(store);
        let mut store = Store::open(&path)?;
        store.history(false)?;
        assert_eq!(store.get(&person.id)?, Some(person.clone()));
        assert_eq!(store.get(&photo.id)?, Some(photo.clone()));
        assert_eq!(store.get(&note.id)?, Some(note));
        assert_eq!(store.get(&family.id)?, Some(family));
        store.history(true)?;
        assert!(store.get(&person.id)?.is_none());
        store.history(false)?;
        store.save(Entity::new("", Kind::Note, "New branch"))?;
        assert!(!store.summary()?.can_redo);

        let other = Store::create(&temp.path().join("Other.oftree"))?;
        assert!(other.summary()?.counts.is_empty());
        assert!(fs::read_dir(sibling(&path, ".backup"))?.count() >= 1);
        Ok(())
    }

    #[test]
    fn imports_exports_and_replays_gedcom_as_one_step() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let mut store = Store::create(&temp.path().join("Valdieri.oftree"))?;
        let report = store.import_bytes(SAMPLE)?;
        assert_eq!(report.people, 6);
        assert_eq!(report.families, 2);
        let path = temp.path().join("sample.ged");
        store.export(&path, Version::V7, "TEST")?;
        assert_eq!(
            gedcom::parse(SAMPLE)?.roots,
            gedcom::parse(&fs::read(&path)?)?.roots
        );
        store.history(false)?;
        assert!(store.summary()?.counts.is_empty());
        store.history(true)?;
        assert_eq!(store.summary()?.counts["person"], 6);
        assert!(store.import_bytes(b"not gedcom").is_err());
        assert_eq!(store.summary()?.counts["person"], 6);
        Ok(())
    }

    #[test]
    fn imports_ten_thousand_people_within_ten_seconds() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let mut store = Store::create(&temp.path().join("Large.oftree"))?;
        let mut sample = String::from("0 HEAD\n1 GEDC\n2 VERS 7.0\n1 SOUR BENCH\n");
        for index in 1..=10_000 {
            writeln!(sample, "0 @I{index}@ INDI\n1 NAME Person {index} /Benchmark/\n1 BIRT\n2 DATE ABT 1900\n2 PLAC Orvieto\n1 _BENCH {index}")?;
        }
        sample.push_str("0 TRLR\n");
        let source = temp.path().join("import.ged");
        fs::write(&source, &sample)?;
        let start = Instant::now();
        assert_eq!(store.import_path(&source)?.people, 10_000);
        let elapsed = start.elapsed();
        eprintln!("10,000 people imported and committed in {elapsed:?}");
        assert!(elapsed < Duration::from_secs(10), "{elapsed:?}");
        let path = temp.path().join("reexport.ged");
        store.export(&path, Version::V7, "TEST")?;
        assert_eq!(
            gedcom::parse(sample.as_bytes())?.roots,
            gedcom::parse(&fs::read(path)?)?.roots
        );
        let rows = store.list(
            Kind::Person,
            Query {
                offset: 9_920,
                limit: 80,
                ..Query::default()
            },
        )?;
        assert_eq!((rows.total, rows.rows.len()), (10_000, 80));
        Ok(())
    }
}

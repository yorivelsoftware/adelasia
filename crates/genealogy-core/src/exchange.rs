use crate::{
    gedcom::{is_pointer, Document, Node, Version},
    model::{Entity, Kind, Member, Name, PlaceAlias, Relationship, Role},
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const EVENT_TAGS: &[&str] = &[
    "BIRT", "BAPM", "CHR", "MARR", "DIV", "DEAT", "BURI", "RESI", "OCCU", "EVEN", "ADOP", "CENS",
    "CREM", "ENGA", "EMIG", "IMMI", "GRAD", "RETI", "NATU", "PROB", "WILL", "BARM", "BASM", "BLES",
    "CHRA", "CONF", "FCOM", "ORDN", "MARC", "MARB", "MARS", "MARL", "DIVF", "ANUL", "FACT",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Import {
    pub id: String,
    pub document: Document,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Projection {
    pub entity: Entity,
    pub path: Option<Vec<usize>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub version: Version,
    pub people: usize,
    pub families: usize,
    pub records: usize,
    pub warnings: Vec<String>,
}

fn id_for(namespace: &str, path: &[usize]) -> String {
    format!(
        "{namespace}:{}",
        path.iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(".")
    )
}

fn root_kind(node: &Node) -> Option<Kind> {
    Some(match node.tag.as_str() {
        "INDI" => Kind::Person,
        "FAM" => Kind::Family,
        "SOUR" => Kind::Source,
        "REPO" => Kind::Repository,
        "OBJE" => Kind::Media,
        "NOTE" | "SNOTE" => Kind::Note,
        "_LOC" => Kind::Place,
        "_OFT_TASK" => Kind::Task,
        "_OFT_EVENT" => Kind::Event,
        "_OFT_CITATION" => Kind::Citation,
        _ => return None,
    })
}

fn tag_kind(node: &Node, owner: Kind) -> Option<Kind> {
    if EVENT_TAGS.contains(&node.tag.as_str()) && matches!(owner, Kind::Person | Kind::Family) {
        return Some(Kind::Event);
    }
    Some(match node.tag.as_str() {
        "SOUR" | "_OFT_CITATION"
            if matches!(
                owner,
                Kind::Person | Kind::Family | Kind::Event | Kind::Note
            ) =>
        {
            Kind::Citation
        }
        "NOTE" | "SNOTE" => Kind::Note,
        "OBJE" => Kind::Media,
        "_OFT_TASK" => Kind::Task,
        _ => return None,
    })
}

fn name(node: &Node) -> Name {
    let literal = node.text();
    let mut parts = literal.splitn(3, '/');
    let given = parts.next().unwrap_or_default().trim();
    let surname = parts.next().unwrap_or_default().trim();
    let suffix = parts.next().unwrap_or_default().trim();
    Name {
        given: node
            .child("GIVN")
            .map_or(given, |child| &child.value)
            .into(),
        surname: node
            .child("SURN")
            .map_or(surname, |child| &child.value)
            .into(),
        prefix: node.value("NPFX").into(),
        suffix: node
            .child("NSFX")
            .map_or(suffix, |child| &child.value)
            .into(),
        kind: node.value("TYPE").into(),
    }
}

fn relationship(value: &str) -> Relationship {
    match value.to_ascii_lowercase().as_str() {
        "birth" | "biological" => Relationship::Biological,
        "adopted" | "adoptive" => Relationship::Adoptive,
        "foster" => Relationship::Foster,
        "step" => Relationship::Step,
        _ => Relationship::Unknown,
    }
}

fn coordinate(value: &str) -> Option<f64> {
    match value.as_bytes().first() {
        Some(b'N' | b'E') => value[1..].parse().ok(),
        Some(b'S' | b'W') => value[1..].parse::<f64>().ok().map(|number| -number),
        _ => value.parse().ok(),
    }
}

fn coordinates(node: &Node) -> (Option<f64>, Option<f64>) {
    node.child("MAP").map_or((None, None), |map| {
        (coordinate(map.value("LATI")), coordinate(map.value("LONG")))
    })
}

struct ReadContext<'a> {
    import: &'a Import,
    pointers: HashMap<&'a str, usize>,
    places: HashMap<String, String>,
    records: Vec<Projection>,
}

impl<'a> ReadContext<'a> {
    fn resolve(&self, value: &str) -> String {
        self.pointers
            .get(value)
            .map(|&index| id_for(&self.import.id, &[index]))
            .unwrap_or_default()
    }

    fn target(&self, value: &str) -> Option<&'a Node> {
        self.pointers
            .get(value)
            .map(|&index| &self.import.document.roots[index])
    }

    fn read_place(&mut self, node: &Node, owner: &str) -> String {
        let title = node.text();
        let loc = self.resolve(node.value("_LOC"));
        if !loc.is_empty() {
            return loc;
        }
        if title.trim().is_empty() {
            return String::new();
        }
        let key = title.to_lowercase();
        if let Some(id) = self.places.get(&key) {
            return id.clone();
        }
        let mut place = Entity::new(format!("{owner}:place"), Kind::Place, title);
        (place.data.latitude, place.data.longitude) = coordinates(node);
        let id = place.id.clone();
        self.places.insert(key, id.clone());
        self.records.push(Projection {
            entity: place,
            path: None,
        });
        id
    }

    fn read(&mut self, node: &'a Node, path: Vec<usize>, kind: Kind, owner: &str) {
        let id = id_for(&self.import.id, &path);
        let mut record = Entity::new(&id, kind, "");
        let data = &mut record.data;
        data.owner_id = if owner.is_empty() {
            self.resolve(node.value("_OFT_OWNER"))
        } else {
            owner.into()
        };
        match kind {
            Kind::Person => {
                data.names = node
                    .children
                    .iter()
                    .filter(|child| child.tag == "NAME")
                    .map(name)
                    .collect();
                data.sex = node.value("SEX").into();
                data.wiki_body = node.child("_OFT_WIKI").map(Node::text).unwrap_or_default();
                data.wiki_activity = node.value("_OFT_ACTIVITY").into();
                data.wiki_nationality = node.value("_OFT_NATIONALITY").into();
                data.living = node.value("_OFT_LIVING") == "Y";
                record.title = data.names.first().map(Name::display).unwrap_or_default();
            }
            Kind::Family => {
                record.title = node.value("_OFT_TITLE").into();
                for child in &node.children {
                    let role = match child.tag.as_str() {
                        "HUSB" | "WIFE" | "_OFT_PARTNER" => Role::Partner,
                        "CHIL" => Role::Child,
                        _ => continue,
                    };
                    let person_id = self.resolve(&child.value);
                    if person_id.is_empty() {
                        continue;
                    }
                    let pedigree = if !child.value("_OFT_REL").is_empty() {
                        child.value("_OFT_REL")
                    } else {
                        self.target(&child.value)
                            .and_then(|person| {
                                person.children.iter().find(|link| {
                                    link.tag == "FAMC" && Some(&link.value) == node.xref.as_ref()
                                })
                            })
                            .map_or("", |link| link.value("PEDI"))
                    };
                    data.members.push(Member {
                        person_id,
                        role,
                        relationship: relationship(pedigree),
                    });
                }
                if record.title.is_empty() {
                    let display = |child: &Node| {
                        self.target(&child.value)
                            .and_then(|person| person.child("NAME"))
                            .map(name)
                            .map(|name| name.display())
                            .filter(|name| !name.is_empty())
                    };
                    let partners = node
                        .children
                        .iter()
                        .filter(|child| {
                            matches!(child.tag.as_str(), "HUSB" | "WIFE" | "_OFT_PARTNER")
                        })
                        .filter_map(display)
                        .collect::<Vec<_>>();
                    record.title = if partners.is_empty() {
                        node.children
                            .iter()
                            .filter(|child| child.tag == "CHIL")
                            .find_map(display)
                            .unwrap_or_default()
                    } else {
                        partners.join(" · ")
                    };
                }
            }
            Kind::Event => {
                data.event_type = if node.tag == "_OFT_EVENT" {
                    node.value("TYPE").into()
                } else {
                    node.tag.clone()
                };
                data.date = node.value("DATE").into();
                if data.date.is_empty() {
                    data.date = node
                        .child("DATE")
                        .map_or("", |date| date.value("PHRASE"))
                        .into();
                }
                record.title = if matches!(node.tag.as_str(), "EVEN" | "FACT") {
                    node.value("TYPE").into()
                } else {
                    node.value.clone()
                };
                if !node.value("_OFT_TITLE").is_empty() {
                    record.title = node.value("_OFT_TITLE").into();
                }
                if matches!(record.title.as_str(), "Y" | "N") {
                    record.title.clear();
                }
                if let Some(place) = node.child("PLAC") {
                    data.place_text = place.text();
                    data.place_id = self.read_place(place, &id);
                }
            }
            Kind::Place => {
                record.title = node.value("NAME").into();
                (data.latitude, data.longitude) = coordinates(node);
                data.parent_id = self.resolve(node.value("_LOC"));
                data.place_category = node.value("TYPE").into();
                data.place_template = node.value("_OFT_ADMIN").into();
                data.place_aliases = node
                    .children
                    .iter()
                    .filter(|child| child.tag == "_OFT_ALIAS")
                    .map(|child| PlaceAlias {
                        name: child.value.clone(),
                        language: child.value("LANG").into(),
                        period: child.value("DATE").into(),
                    })
                    .collect();
            }
            Kind::Source => {
                record.title = node.child("TITL").map(Node::text).unwrap_or_default();
                data.author = node.child("AUTH").map(Node::text).unwrap_or_default();
                data.repository_id = self.resolve(node.value("REPO"));
                data.text = node.child("TEXT").map(Node::text).unwrap_or_default();
            }
            Kind::Repository => {
                record.title = node.value("NAME").into();
                data.text = node.child("ADDR").map(Node::text).unwrap_or_default();
            }
            Kind::Citation => {
                data.source_id = self.resolve(&node.value);
                data.page = node.child("PAGE").map(Node::text).unwrap_or_default();
                data.text = node
                    .child("DATA")
                    .and_then(|value| value.child("TEXT"))
                    .map(Node::text)
                    .or_else(|| node.child("TEXT").map(Node::text))
                    .unwrap_or_default();
                record.title = node.value("_OFT_TITLE").into();
                if record.title.is_empty() && !is_pointer(&node.value) {
                    record.title = node.value.clone();
                }
            }
            Kind::Media => {
                let media = self.target(&node.value).unwrap_or(node);
                data.portrait =
                    node.value("_OFT_PORTRAIT") == "Y" || media.value("_OFT_PORTRAIT") == "Y";
                data.file_name = media.value("FILE").into();
                data.media_type = media
                    .child("FILE")
                    .map_or("", |file| file.value("FORM"))
                    .into();
                record.title = media
                    .child("FILE")
                    .map_or("", |file| file.value("TITL"))
                    .into();
                if record.title.is_empty() {
                    record.title = media.value("TITL").into();
                }
            }
            Kind::Note => {
                data.text = self.target(&node.value).unwrap_or(node).text();
                record.title = node.value("_OFT_TITLE").into();
            }
            Kind::Task => {
                record.title = node.value("TITL").into();
                data.text = node.child("TEXT").map(Node::text).unwrap_or_default();
                data.done = node.value("_OFT_DONE") == "Y";
            }
        }
        self.records.push(Projection {
            entity: record,
            path: Some(path.clone()),
        });
        for (index, child) in node.children.iter().enumerate() {
            if child.tag == "OBJE"
                && self.target(&child.value).is_some_and(|media| {
                    let owner = self.resolve(media.value("_OFT_OWNER"));
                    !owner.is_empty() && owner == id
                })
            {
                continue;
            }
            if let Some(child_kind) = tag_kind(child, kind) {
                let mut child_path = path.clone();
                child_path.push(index);
                self.read(child, child_path, child_kind, &id);
            }
        }
    }
}

fn pointers(document: &Document) -> HashMap<&str, usize> {
    let mut pointers = HashMap::new();
    for (index, node) in document.roots.iter().enumerate() {
        if let Some(xref) = &node.xref {
            pointers.entry(xref.as_str()).or_insert(index);
        }
    }
    pointers
}

pub fn project(import: &Import) -> Vec<Projection> {
    let mut context = ReadContext {
        import,
        pointers: pointers(&import.document),
        places: HashMap::new(),
        records: Vec::new(),
    };
    for (index, root) in import
        .document
        .roots
        .iter()
        .enumerate()
        .filter(|(_, root)| root.tag == "_LOC")
    {
        context.places.insert(
            root.value("NAME").to_lowercase(),
            id_for(&import.id, &[index]),
        );
    }
    for (index, root) in import.document.roots.iter().enumerate() {
        if let Some(kind) = root_kind(root) {
            context.read(root, vec![index], kind, "");
        }
    }
    context.records
}

pub fn report(import: &Import, records: &[Projection]) -> ImportReport {
    let mut warnings = import.document.warnings.clone();
    let pointers = pointers(&import.document);
    let mut unknown = HashSet::new();
    let mut missing = HashSet::new();
    let mut seen = HashSet::new();
    fn inspect<'a>(
        node: &'a Node,
        pointers: &HashMap<&str, usize>,
        unknown: &mut HashSet<&'a str>,
        missing: &mut HashSet<&'a str>,
    ) {
        if node.tag.starts_with('_') && !node.tag.starts_with("_OFT_") {
            unknown.insert(&node.tag);
        }
        if is_pointer(&node.value)
            && node.value != "@VOID@"
            && !pointers.contains_key(node.value.as_str())
        {
            missing.insert(&node.value);
        }
        for child in &node.children {
            inspect(child, pointers, unknown, missing);
        }
    }
    for node in &import.document.roots {
        if let Some(xref) = &node.xref {
            if !seen.insert(xref) && warnings.len() < 30 {
                warnings.push(format!("Duplicate identifier {xref}."));
            }
        }
        inspect(node, &pointers, &mut unknown, &mut missing);
    }
    let mut tags: Vec<_> = unknown.into_iter().collect();
    tags.sort_unstable();
    if !tags.is_empty() {
        warnings.push(format!(
            "Preserved extension tags ({}): {}.",
            tags.len(),
            tags.into_iter().take(20).collect::<Vec<_>>().join(", ")
        ));
    }
    if !missing.is_empty() {
        warnings.push(format!(
            "Found {} unresolved GEDCOM references.",
            missing.len()
        ));
    }
    ImportReport {
        version: import.document.version,
        people: records
            .iter()
            .filter(|row| row.entity.kind == Kind::Person)
            .count(),
        families: records
            .iter()
            .filter(|row| row.entity.kind == Kind::Family)
            .count(),
        records: records.len(),
        warnings,
    }
}

fn pointer<'a>(xrefs: &'a HashMap<String, String>, id: &str) -> &'a str {
    xrefs.get(id).map_or("", String::as_str)
}

fn set_child_text(node: &mut Node, tag: &str, text: &str) {
    if let Some(child) = node.children.iter_mut().find(|child| child.tag == tag) {
        child.set_text(text);
        if text.is_empty() && child.children.is_empty() {
            node.set(tag, text);
        }
    } else if !text.is_empty() {
        let mut child = Node::new(tag, "");
        child.set_text(text);
        node.children.push(child);
    }
}

fn set_names(node: &mut Node, names: &[Name], previous: &[Name]) {
    let mut index = 0;
    node.children.retain_mut(|child| {
        if child.tag != "NAME" {
            return true;
        }
        let current = index;
        index += 1;
        if let Some(name) = names.get(current) {
            if previous.get(current) != Some(name) {
                set_name(child, name);
            }
            true
        } else {
            false
        }
    });
    for name in names.iter().skip(index) {
        let mut child = Node::new("NAME", "");
        set_name(&mut child, name);
        node.children.push(child);
    }
}

fn set_name(node: &mut Node, name: &Name) {
    let given = [&name.prefix, &name.given]
        .into_iter()
        .filter(|part| !part.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    node.value = format!("{given} /{}/ {}", name.surname, name.suffix)
        .trim()
        .into();
    node.set("GIVN", &name.given);
    node.set("SURN", &name.surname);
    node.set("NPFX", &name.prefix);
    node.set("NSFX", &name.suffix);
    node.set("TYPE", &name.kind);
}

fn set_coordinates(node: &mut Node, lat: Option<f64>, lng: Option<f64>) {
    if lat.is_none() && lng.is_none() {
        node.children.retain(|child| child.tag != "MAP");
        return;
    }
    if node.child("MAP").is_none() {
        node.children.push(Node::new("MAP", ""));
    }
    let map = node
        .children
        .iter_mut()
        .find(|child| child.tag == "MAP")
        .unwrap();
    let directional = |value: Option<f64>, positive: char, negative: char| {
        value.map_or_else(String::new, |number| {
            format!(
                "{}{}",
                if number < 0.0 { negative } else { positive },
                number.abs()
            )
        })
    };
    map.set("LATI", &directional(lat, 'N', 'S'));
    map.set("LONG", &directional(lng, 'E', 'W'));
}

fn relation_value(value: Relationship) -> &'static str {
    match value {
        Relationship::Biological => "birth",
        Relationship::Adoptive => "adopted",
        Relationship::Foster => "foster",
        Relationship::Step => "step",
        Relationship::Unknown => "",
    }
}

fn media_format(value: &str, version: Version) -> &str {
    if version == Version::V551 {
        return match value {
            "image/jpeg" | "jpeg" => "jpg",
            "image/tiff" | "tiff" => "tif",
            "audio/wav" | "audio/x-wav" => "wav",
            _ => value.rsplit('/').next().unwrap_or(value),
        };
    }
    if value.contains('/') {
        return value;
    }
    match value {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "tiff" | "tif" => "image/tiff",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

struct WriteContext<'a> {
    records: HashMap<&'a str, &'a Entity>,
    xrefs: HashMap<String, String>,
    version: Version,
    changed_places: HashSet<String>,
}

impl WriteContext<'_> {
    fn patch(&self, mut node: Node, entity: &Entity, original: Option<&Entity>) -> Node {
        let empty = Entity::new("", entity.kind, "");
        let before = original.unwrap_or(&empty);
        let a = &entity.data;
        let b = &before.data;
        let title_changed = entity.title != before.title;
        match entity.kind {
            Kind::Person => {
                if a.names != b.names {
                    set_names(&mut node, &a.names, &b.names);
                }
                if a.names.is_empty() && title_changed {
                    node.set("NAME", &entity.title);
                }
                if a.sex != b.sex {
                    node.set("SEX", &a.sex);
                }
                if a.wiki_body != b.wiki_body {
                    set_child_text(&mut node, "_OFT_WIKI", &a.wiki_body);
                }
                if a.wiki_activity != b.wiki_activity {
                    node.set("_OFT_ACTIVITY", &a.wiki_activity);
                }
                if a.wiki_nationality != b.wiki_nationality {
                    node.set("_OFT_NATIONALITY", &a.wiki_nationality);
                }
                if a.living != b.living {
                    node.set("_OFT_LIVING", if a.living { "Y" } else { "" });
                }
            }
            Kind::Family => {
                if title_changed {
                    node.set("_OFT_TITLE", &entity.title);
                }
                if a.members != b.members {
                    let mut old = HashMap::new();
                    node.children.retain(|child| {
                        if matches!(
                            child.tag.as_str(),
                            "HUSB" | "WIFE" | "_OFT_PARTNER" | "CHIL"
                        ) {
                            old.insert(child.value.clone(), child.clone());
                            false
                        } else {
                            true
                        }
                    });
                    let mut used = HashSet::new();
                    for member in &a.members {
                        let value = pointer(&self.xrefs, &member.person_id);
                        if value.is_empty() {
                            continue;
                        }
                        let previous = old.remove(value);
                        let mut tag = if member.role == Role::Child {
                            "CHIL"
                        } else {
                            previous
                                .as_ref()
                                .and_then(|child| match child.tag.as_str() {
                                    "HUSB" => Some("HUSB"),
                                    "WIFE" => Some("WIFE"),
                                    "_OFT_PARTNER" => Some("_OFT_PARTNER"),
                                    _ => None,
                                })
                                .unwrap_or_else(|| {
                                    if self
                                        .records
                                        .get(member.person_id.as_str())
                                        .is_some_and(|person| person.data.sex == "F")
                                    {
                                        "WIFE"
                                    } else {
                                        "HUSB"
                                    }
                                })
                        };
                        if matches!(tag, "HUSB" | "WIFE") && !used.insert(tag) {
                            tag = if tag == "HUSB" { "WIFE" } else { "HUSB" };
                            if !used.insert(tag) {
                                tag = "_OFT_PARTNER";
                            }
                        }
                        let mut child = previous.clone().unwrap_or_else(|| Node::new(tag, value));
                        child.tag = tag.into();
                        if member.role == Role::Child {
                            child.set("_OFT_REL", relation_value(member.relationship));
                        }
                        node.children.push(child);
                    }
                }
            }
            Kind::Event => {
                if node.tag == "_OFT_EVENT" {
                    if a.event_type != b.event_type {
                        node.set("TYPE", &a.event_type);
                    }
                    if title_changed {
                        node.value = entity.title.clone();
                    }
                } else {
                    if a.event_type != b.event_type {
                        node.tag = if EVENT_TAGS.contains(&a.event_type.as_str()) {
                            a.event_type.clone()
                        } else {
                            "EVEN".into()
                        };
                    }
                    if title_changed || a.event_type != b.event_type {
                        if matches!(node.tag.as_str(), "EVEN" | "FACT") {
                            node.set("TYPE", &entity.title);
                            if node.tag == "EVEN" {
                                node.value.clear();
                            } else {
                                node.value = entity.title.clone();
                            }
                        } else if node.tag == "OCCU" {
                            node.value = entity.title.clone();
                        } else if !entity.title.is_empty() {
                            node.set("_OFT_TITLE", &entity.title);
                        }
                    }
                    if original.is_none()
                        && node.value.is_empty()
                        && matches!(node.tag.as_str(), "BIRT" | "DEAT" | "MARR")
                        && node.children.is_empty()
                    {
                        node.value = "Y".into();
                    }
                }
                if a.date != b.date {
                    node.set("DATE", &a.date);
                    if let Some(date) = node.children.iter_mut().find(|child| child.tag == "DATE") {
                        date.set("PHRASE", "");
                    }
                }
                let place = self.records.get(a.place_id.as_str());
                let place_changed = self.changed_places.contains(&a.place_id);
                if a.place_id != b.place_id || a.place_text != b.place_text || place_changed {
                    node.set(
                        "PLAC",
                        place.map_or(a.place_text.as_str(), |place| &place.title),
                    );
                    if let Some(plac) = node.children.iter_mut().find(|child| child.tag == "PLAC") {
                        plac.set("_LOC", pointer(&self.xrefs, &a.place_id));
                        if let Some(place) = place {
                            set_coordinates(plac, place.data.latitude, place.data.longitude);
                        }
                    }
                }
            }
            Kind::Place => {
                if title_changed {
                    node.set("NAME", &entity.title);
                }
                if a.latitude != b.latitude || a.longitude != b.longitude {
                    set_coordinates(&mut node, a.latitude, a.longitude);
                }
                if a.parent_id != b.parent_id {
                    node.set("_LOC", pointer(&self.xrefs, &a.parent_id));
                }
                if a.place_category != b.place_category {
                    node.set("TYPE", &a.place_category);
                }
                if a.place_template != b.place_template {
                    node.set("_OFT_ADMIN", &a.place_template);
                }
                if a.place_aliases != b.place_aliases {
                    node.children.retain(|child| child.tag != "_OFT_ALIAS");
                    for alias in &a.place_aliases {
                        let mut child = Node::new("_OFT_ALIAS", &alias.name);
                        child.set("LANG", &alias.language);
                        child.set("DATE", &alias.period);
                        node.children.push(child);
                    }
                }
            }
            Kind::Source => {
                if title_changed {
                    set_child_text(&mut node, "TITL", &entity.title);
                }
                if a.author != b.author {
                    set_child_text(&mut node, "AUTH", &a.author);
                }
                if a.text != b.text {
                    set_child_text(&mut node, "TEXT", &a.text);
                }
                if a.repository_id != b.repository_id {
                    node.set("REPO", pointer(&self.xrefs, &a.repository_id));
                }
            }
            Kind::Repository => {
                if title_changed {
                    node.set("NAME", &entity.title);
                }
                if a.text != b.text {
                    set_child_text(&mut node, "ADDR", &a.text);
                }
            }
            Kind::Citation => {
                if a.source_id != b.source_id {
                    node.value = pointer(&self.xrefs, &a.source_id).into();
                }
                if title_changed {
                    node.set("_OFT_TITLE", &entity.title);
                }
                if a.page != b.page {
                    set_child_text(&mut node, "PAGE", &a.page);
                }
                if a.text != b.text {
                    if node.child("DATA").is_none() {
                        node.children.push(Node::new("DATA", ""));
                    }
                    set_child_text(
                        node.children
                            .iter_mut()
                            .find(|child| child.tag == "DATA")
                            .unwrap(),
                        "TEXT",
                        &a.text,
                    );
                }
            }
            Kind::Media => {
                if a.portrait != b.portrait {
                    node.set("_OFT_PORTRAIT", if a.portrait { "Y" } else { "" });
                }
                if a.file_name != b.file_name || a.media_type != b.media_type || title_changed {
                    if is_pointer(&node.value) {
                        node.value.clear();
                    }
                    node.set("FILE", &a.file_name);
                    if let Some(file) = node.children.iter_mut().find(|child| child.tag == "FILE") {
                        if a.media_type != b.media_type || original.is_none() {
                            file.set("FORM", media_format(&a.media_type, self.version));
                        }
                        if title_changed || original.is_none() {
                            file.set("TITL", &entity.title);
                        }
                    } else if title_changed {
                        node.set("TITL", &entity.title);
                    }
                }
            }
            Kind::Note => {
                if a.text != b.text {
                    node.set_text(&a.text);
                }
                if title_changed {
                    node.set("_OFT_TITLE", &entity.title);
                }
            }
            Kind::Task => {
                if title_changed {
                    node.set("TITL", &entity.title);
                }
                if a.text != b.text {
                    set_child_text(&mut node, "TEXT", &a.text);
                }
                if a.done != b.done {
                    node.set("_OFT_DONE", if a.done { "Y" } else { "" });
                }
            }
        }
        node
    }

    fn fresh(&self, entity: &Entity, child: bool) -> Node {
        let mut tag = match entity.kind {
            Kind::Person => "INDI",
            Kind::Family => "FAM",
            Kind::Source => "SOUR",
            Kind::Repository => "REPO",
            Kind::Place => "_LOC",
            Kind::Media => "OBJE",
            Kind::Note if !child && self.version == Version::V7 => "SNOTE",
            Kind::Note => "NOTE",
            Kind::Task => "_OFT_TASK",
            Kind::Event if child => "EVEN",
            Kind::Event => "_OFT_EVENT",
            Kind::Citation if child && !entity.data.source_id.is_empty() => "SOUR",
            Kind::Citation => "_OFT_CITATION",
        };
        if entity.kind == Kind::Event
            && child
            && EVENT_TAGS.contains(&entity.data.event_type.as_str())
        {
            tag = &entity.data.event_type;
        }
        let mut node = Node::new(tag, "");
        if !child {
            node.xref = self.xrefs.get(&entity.id).cloned();
            node.set("_OFT_OWNER", pointer(&self.xrefs, &entity.data.owner_id));
        }
        self.patch(node, entity, None)
    }
}

fn convert(node: &mut Node, from: Version, to: Version, depth: usize) {
    if from == to {
        return;
    }
    match (from, to) {
        (Version::V551, Version::V7) => {
            if node.tag == "NOTE" && (is_pointer(&node.value) || depth == 0) {
                node.tag = "SNOTE".into();
            }
            if node.children.iter().any(|child| child.tag == "CONC") {
                node.set_text(&node.text());
            }
            if node.tag == "DATE" {
                for (legacy, modern) in [
                    ("@#DGREGORIAN@", "GREGORIAN"),
                    ("@#DJULIAN@", "JULIAN"),
                    ("@#DHEBREW@", "HEBREW"),
                    ("@#DFRENCH R@", "FRENCH_R"),
                ] {
                    node.value = node.value.replace(legacy, modern);
                }
                if node.value.starts_with('(') && node.value.ends_with(')') {
                    let phrase = node.value[1..node.value.len() - 1].to_owned();
                    node.value.clear();
                    node.set("PHRASE", &phrase);
                }
            }
        }
        (Version::V7, Version::V551) => {
            if node.tag == "SNOTE" {
                node.tag = "NOTE".into();
            }
            if node.tag == "DATE" {
                node.value = node
                    .value
                    .split(' ')
                    .map(|part| match part {
                        "GREGORIAN" => "@#DGREGORIAN@",
                        "JULIAN" => "@#DJULIAN@",
                        "HEBREW" => "@#DHEBREW@",
                        "FRENCH_R" => "@#DFRENCH R@",
                        _ => part,
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                if node.value.is_empty() && !node.value("PHRASE").is_empty() {
                    node.value = format!("({})", node.value("PHRASE"));
                    node.set("PHRASE", "");
                }
            }
        }
        _ => {}
    }
}

struct Rebuild<'a, 'b> {
    context: &'a WriteContext<'b>,
    import: &'a Import,
    anchored: HashMap<Vec<usize>, &'a Entity>,
    added: &'a HashMap<&'b str, Vec<&'b Entity>>,
    rewrites: HashMap<&'a str, &'a str>,
    deleted: HashSet<&'a str>,
}

impl Rebuild<'_, '_> {
    fn rebuild(&self, original: &Node, path: &mut Vec<usize>) -> Option<Node> {
        let baseline = self.anchored.get(path);
        let current = match baseline {
            Some(original) => Some(
                *self
                    .context
                    .records
                    .get(original.id.as_str())
                    .filter(|entity| entity.data.owner_id == original.data.owner_id)?,
            ),
            None => None,
        };
        if baseline.is_none()
            && self.deleted.contains(original.value.as_str())
            && matches!(
                original.tag.as_str(),
                "FAMS"
                    | "FAMC"
                    | "HUSB"
                    | "WIFE"
                    | "CHIL"
                    | "_OFT_PARTNER"
                    | "REPO"
                    | "_LOC"
                    | "_OFT_OWNER"
                    | "OBJE"
            )
        {
            return None;
        }
        let mut node = Node::new(
            &original.tag,
            self.rewrites
                .get(original.value.as_str())
                .copied()
                .unwrap_or(&original.value),
        );
        node.xref = if path.len() == 1 {
            self.context
                .xrefs
                .get(&id_for(&self.import.id, path))
                .cloned()
        } else {
            original.xref.clone()
        };
        for (index, child) in original.children.iter().enumerate() {
            path.push(index);
            if let Some(child) = self.rebuild(child, path) {
                node.children.push(child);
            }
            path.pop();
        }
        convert(
            &mut node,
            self.import.document.version,
            self.context.version,
            path.len() - 1,
        );
        if let Some(entity) = current {
            node = self.context.patch(node, entity, baseline.copied());
            append_children(&mut node, &entity.id, self.context, self.added);
        }
        Some(node)
    }
}

fn append_children(
    node: &mut Node,
    id: &str,
    context: &WriteContext<'_>,
    added: &HashMap<&str, Vec<&Entity>>,
) {
    if let Some(children) = added.get(id) {
        for entity in children {
            if entity.kind == Kind::Media {
                node.children
                    .push(Node::new("OBJE", pointer(&context.xrefs, &entity.id)));
            } else {
                let mut child = context.fresh(entity, true);
                append_children(&mut child, &entity.id, context, added);
                node.children.push(child);
            }
        }
    }
}

fn inline(entity: &Entity) -> bool {
    !entity.data.owner_id.is_empty()
        && matches!(
            entity.kind,
            Kind::Event | Kind::Citation | Kind::Media | Kind::Note | Kind::Task
        )
}

fn allocate_xref(
    xrefs: &mut HashMap<String, String>,
    used: &mut HashSet<String>,
    id: String,
    preferred: Option<&str>,
) {
    if xrefs.contains_key(&id) {
        return;
    }
    if let Some(preferred) = preferred.filter(|value| used.insert((*value).into())) {
        xrefs.insert(id, preferred.into());
    } else {
        let mut number = used.len() + 1;
        loop {
            let candidate = format!("@OFT{number}@");
            if used.insert(candidate.clone()) {
                xrefs.insert(id, candidate);
                break;
            }
            number += 1;
        }
    }
}

fn synchronize_links(
    roots: &mut [Node],
    context: &WriteContext<'_>,
    previous: &HashMap<&str, &Entity>,
) {
    let mut changed = HashSet::new();
    let mut links: HashMap<&str, Vec<(&str, &Member)>> = HashMap::new();
    for family in context
        .records
        .values()
        .filter(|entity| entity.kind == Kind::Family)
    {
        let xref = pointer(&context.xrefs, &family.id);
        if xref.is_empty() {
            continue;
        }
        if previous
            .get(family.id.as_str())
            .is_some_and(|before| before.data.members == family.data.members)
        {
            continue;
        }
        changed.insert(xref);
        for member in &family.data.members {
            links
                .entry(pointer(&context.xrefs, &member.person_id))
                .or_default()
                .push((xref, member));
        }
    }
    for person in roots.iter_mut().filter(|node| node.tag == "INDI") {
        let mut old = HashMap::new();
        person.children.retain(|child| {
            if matches!(child.tag.as_str(), "FAMC" | "FAMS")
                && changed.contains(child.value.as_str())
            {
                old.insert((child.tag.clone(), child.value.clone()), child.clone());
                false
            } else {
                true
            }
        });
        if let Some(person_links) = person.xref.as_deref().and_then(|xref| links.get(xref)) {
            let mut ordered = person_links.clone();
            ordered.sort_by_key(|(xref, _)| *xref);
            for (xref, member) in ordered {
                let tag = if member.role == Role::Child {
                    "FAMC"
                } else {
                    "FAMS"
                };
                let mut link = old
                    .remove(&(tag.into(), xref.into()))
                    .unwrap_or_else(|| Node::new(tag, xref));
                if member.role == Role::Child {
                    let value = relation_value(member.relationship);
                    let value = if value == "step" { "" } else { value };
                    let modern;
                    let value = if context.version == Version::V7 {
                        modern = value.to_ascii_uppercase();
                        &modern
                    } else {
                        value
                    };
                    link.set("PEDI", value);
                }
                person.children.push(link);
            }
        }
    }
}

pub fn export(
    entities: &[Entity],
    imports: &[Import],
    version: Version,
    product: &str,
) -> Document {
    let mut context = WriteContext {
        records: entities
            .iter()
            .map(|entity| (entity.id.as_str(), entity))
            .collect(),
        xrefs: HashMap::new(),
        version,
        changed_places: HashSet::new(),
    };
    let projections: Vec<_> = imports.iter().map(project).collect();
    let previous: HashMap<_, _> = projections
        .iter()
        .flatten()
        .map(|row| (row.entity.id.as_str(), &row.entity))
        .collect();
    context.changed_places = entities
        .iter()
        .filter(|entity| {
            entity.kind == Kind::Place
                && previous.get(entity.id.as_str()).is_some_and(|original| {
                    original.data != entity.data || original.title != entity.title
                })
        })
        .map(|entity| entity.id.clone())
        .collect();
    let referenced: HashSet<_> = entities
        .iter()
        .flat_map(|entity| {
            let data = &entity.data;
            let owner = (!inline(entity) || !data.stored_file.is_empty()).then_some(&data.owner_id);
            [
                &data.place_id,
                &data.parent_id,
                &data.source_id,
                &data.repository_id,
            ]
            .into_iter()
            .chain(owner)
            .chain(data.members.iter().map(|member| &member.person_id))
            .map(String::as_str)
        })
        .collect();
    let mut used = HashSet::from(["@VOID@".into()]);
    for (import, rows) in imports.iter().zip(&projections) {
        let anchored = rows
            .iter()
            .filter_map(|row| row.path.as_ref().map(|path| (path.as_slice(), &row.entity)))
            .collect::<HashMap<_, _>>();
        for (index, node) in import.document.roots.iter().enumerate() {
            if matches!(node.tag.as_str(), "HEAD" | "TRLR") {
                continue;
            }
            let path = [index];
            if anchored
                .get(path.as_slice())
                .is_some_and(|entity| !context.records.contains_key(entity.id.as_str()))
            {
                continue;
            }
            if node.xref.is_some()
                || anchored
                    .get(path.as_slice())
                    .is_some_and(|entity| referenced.contains(entity.id.as_str()))
            {
                allocate_xref(
                    &mut context.xrefs,
                    &mut used,
                    id_for(&import.id, &path),
                    node.xref.as_deref(),
                );
            }
        }
    }
    let mut paths = HashSet::new();
    for row in projections
        .iter()
        .flatten()
        .filter(|row| row.path.is_some())
    {
        paths.insert(row.entity.id.as_str());
    }
    let mut added = HashMap::<&str, Vec<&Entity>>::new();
    let mut new_roots = Vec::new();
    for entity in entities {
        let baseline = previous.get(entity.id.as_str());
        if paths.contains(entity.id.as_str())
            && baseline.is_some_and(|before| before.data.owner_id == entity.data.owner_id)
        {
            continue;
        }
        if entity.kind == Kind::Place && baseline == Some(&entity) {
            continue;
        } // Derived from PLAC.
        if inline(entity) && context.records.contains_key(entity.data.owner_id.as_str()) {
            added.entry(&entity.data.owner_id).or_default().push(entity);
            if entity.kind != Kind::Media {
                continue;
            }
        }
        allocate_xref(&mut context.xrefs, &mut used, entity.id.clone(), None);
        new_roots.push(entity);
    }

    let mut roots = vec![Node::new("HEAD", "")];
    let mut warnings = Vec::new();
    for (import, rows) in imports.iter().zip(&projections) {
        let mut rewrites = HashMap::new();
        let mut deleted = HashSet::new();
        for (xref, index) in pointers(&import.document) {
            let id = id_for(&import.id, &[index]);
            if let Some(value) = context.xrefs.get(&id) {
                rewrites.insert(xref, value.as_str());
            } else {
                deleted.insert(xref);
            }
        }
        let rebuild = Rebuild {
            context: &context,
            import,
            added: &added,
            rewrites,
            deleted,
            anchored: rows
                .iter()
                .filter_map(|row| row.path.clone().map(|path| (path, &row.entity)))
                .collect(),
        };
        if import.document.version != version {
            warnings.push("GEDCOM version conversion preserves extensions but may require manual review of unsupported structures.".into());
        }
        for (index, node) in import.document.roots.iter().enumerate() {
            if node.tag == "TRLR" {
                continue;
            }
            if let Some(node) = rebuild.rebuild(node, &mut vec![index]) {
                if node.tag == "HEAD" {
                    if roots[0].children.is_empty() {
                        roots[0] = node;
                    } else {
                        // Additional headers survive as an extension rather than a second HEAD.
                        let mut node = node;
                        node.tag = "_OFT_HEADER".into();
                        roots[0].children.push(node);
                    }
                } else {
                    roots.push(node);
                }
            }
        }
    }
    for entity in new_roots {
        let mut node = context.fresh(entity, false);
        append_children(&mut node, &entity.id, &context, &added);
        roots.push(node);
    }
    synchronize_links(&mut roots, &context, &previous);
    let head = &mut roots[0];
    if imports.is_empty() {
        head.set("SOUR", product);
    }
    if head.child("GEDC").is_none() {
        head.children.insert(0, Node::new("GEDC", ""));
    }
    let gedc = head
        .children
        .iter_mut()
        .find(|node| node.tag == "GEDC")
        .unwrap();
    let version_name = match version {
        Version::V551 => "5.5.1",
        Version::V7 => "7.0",
    };
    if !(version == Version::V7 && gedc.value("VERS").starts_with("7.0.")) {
        gedc.set("VERS", version_name);
    }
    gedc.set(
        "FORM",
        if version == Version::V551 {
            "LINEAGE-LINKED"
        } else {
            ""
        },
    );
    head.set(
        "CHAR",
        if version == Version::V551 {
            "UTF-8"
        } else {
            ""
        },
    );
    roots.push(Node::new("TRLR", ""));
    warnings.dedup();
    Document {
        version,
        roots,
        warnings,
    }
}

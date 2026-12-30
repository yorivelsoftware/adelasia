use crate::store::{get, records, Result};
use genealogy_core::{
    date,
    model::{Entity, Kind, Member, Relationship, Role},
};
use rusqlite::{params, Connection};

const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

#[derive(Default)]
pub struct PlaceInput {
    pub text: String,
    pub selected: Option<Entity>,
    pub changed: bool,
}
impl PlaceInput {
    pub fn load(event: &Entity, place: Option<Entity>) -> Self {
        Self {
            text: place
                .as_ref()
                .map_or_else(|| event.data.place_text.clone(), |p| p.title.clone()),
            selected: place,
            changed: false,
        }
    }
}
#[derive(Default)]
pub struct VitalDate {
    pub place: PlaceInput,
    pub value: String,
    original: String,
    event_id: Option<String>,
}

impl VitalDate {
    pub fn from_event(event: Option<Entity>) -> Self {
        event.map_or_else(Self::default, |event| Self {
            place: PlaceInput::load(&event, None),
            value: display_date(&event.data.date),
            original: event.data.date,
            event_id: Some(event.id),
        })
    }

    pub fn changed_event(
        &self,
        db: &Connection,
        person: &str,
        tag: &str,
        label: &str,
    ) -> Result<Option<Entity>> {
        let same_date = self.value.trim() == display_date(&self.original);
        if same_date && !self.place.changed {
            return Ok(None);
        }
        let date = if same_date {
            self.original.clone()
        } else {
            input_date(&self.value).map_err(|error| {
                format!(
                    "{} · {}",
                    crate::locale::tr(label),
                    crate::locale::tr(&error.to_string())
                )
            })?
        };
        let existing = match self.event_id.as_deref() {
            Some(id) => Some(
                get(db, id)?
                    .filter(|event| matches_event(event, person, tag))
                    .ok_or("L’evento è cambiato. Riapri la scheda della persona.")?,
            ),
            None => vital_event(db, person, tag)?,
        };
        if existing.is_none() && date.is_empty() && self.place.text.trim().is_empty() {
            return Ok(None);
        }
        let mut event = existing.unwrap_or_else(|| {
            let mut event = Entity::new("", Kind::Event, label);
            event.data.owner_id = person.to_owned();
            event.data.event_type = tag.to_owned();
            event
        });
        event.data.date = date;
        Ok(Some(event))
    }
}

#[derive(Default)]
pub struct VitalDates {
    pub birth: VitalDate,
    pub death: VitalDate,
}

impl VitalDates {
    pub fn load(db: &Connection, person: &str) -> Result<Self> {
        let load = |tag: &str| -> Result<VitalDate> {
            let Some(event) = vital_event(db, person, tag)? else {
                return Ok(VitalDate::default());
            };
            let place = PlaceInput::load(&event, get(db, &event.data.place_id)?);
            let mut field = VitalDate::from_event(Some(event));
            field.place = place;
            Ok(field)
        };
        Ok(Self {
            birth: load("BIRT")?,
            death: load("DEAT")?,
        })
    }
}

fn matches_event(event: &Entity, person: &str, tag: &str) -> bool {
    event.kind == Kind::Event && event.data.owner_id == person && event.data.event_type == tag
}

fn vital_event(db: &Connection, person: &str, tag: &str) -> Result<Option<Entity>> {
    Ok(records(
        db,
        "SELECT payload FROM records WHERE kind='event' AND owner_id=?1 AND event_type=?2
         ORDER BY coalesce(json_extract(payload,'$.data.date'),'')='', date_key IS NULL, date_key,id
         LIMIT 1",
        params![person, tag],
    )?
    .pop())
}

pub fn display_date(value: &str) -> String {
    if let [day, month, year] = value.split_whitespace().collect::<Vec<_>>().as_slice() {
        if let (Ok(day), Some(month), Ok(year)) = (
            day.parse::<u32>(),
            MONTHS.iter().position(|name| name == month),
            year.parse::<u32>(),
        ) {
            return format!("{day:02}/{:02}/{year:04}", month + 1);
        }
    }
    value.to_owned()
}

pub(crate) fn input_date(value: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    let parts: Vec<_> = value.split(['/', '.', '-']).map(str::trim).collect();
    if let [first, middle, last] = parts.as_slice() {
        if [first, middle, last]
            .iter()
            .all(|part| part.chars().all(|c| c.is_ascii_digit()))
        {
            let (day, year) = if first.len() == 4 {
                (last, first)
            } else {
                (first, last)
            };
            let (day, month, year) = (
                day.parse::<u32>(),
                middle.parse::<usize>(),
                year.parse::<u32>(),
            );
            if let (Ok(day), Ok(month), Ok(year)) = (day, month, year) {
                let leap = year.is_multiple_of(4)
                    && (!year.is_multiple_of(100) || year.is_multiple_of(400));
                let lengths = [
                    31,
                    if leap { 29 } else { 28 },
                    31,
                    30,
                    31,
                    30,
                    31,
                    31,
                    30,
                    31,
                    30,
                    31,
                ];
                if let Some(index) = month.checked_sub(1).filter(|&index| index < MONTHS.len()) {
                    if year > 0 && year <= 99999 && day > 0 && day <= lengths[index] {
                        return Ok(format!("{day} {} {year}", MONTHS[index]));
                    }
                }
            }
            return Err("La data non è valida.".into());
        }
    }
    if date::parse(value).is_some() {
        return Ok(value.to_owned());
    }
    Err("Usa gg/mm/aaaa, un anno o una data GEDCOM come ABT 1900.".into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Relative {
    Father,
    Mother,
    Uncle,
    Aunt,
    Child,
}

impl Relative {
    pub const ALL: [Self; 5] = [
        Self::Father,
        Self::Mother,
        Self::Uncle,
        Self::Aunt,
        Self::Child,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Father => "Aggiungi padre",
            Self::Mother => "Aggiungi madre",
            Self::Uncle => "Aggiungi zio",
            Self::Aunt => "Aggiungi zia",
            Self::Child => "Aggiungi figlio o figlia",
        }
    }

    pub fn sex(self) -> &'static str {
        match self {
            Self::Father | Self::Uncle => "M",
            Self::Mother | Self::Aunt => "F",
            Self::Child => "",
        }
    }

    pub fn collateral(self) -> bool {
        matches!(self, Self::Uncle | Self::Aunt)
    }

    fn adding_parent(self) -> bool {
        matches!(self, Self::Father | Self::Mother)
    }

    fn anchor_role(self) -> Role {
        if self == Self::Child {
            Role::Partner
        } else {
            Role::Child
        }
    }

    fn relative_role(self) -> Role {
        if self.adding_parent() {
            Role::Partner
        } else {
            Role::Child
        }
    }
}

#[derive(Clone)]
pub struct FamilyEdit {
    pub relative: Relative,
    pub subject: String,
    pub anchor: String,
    pub family: FamilyTarget,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub enum FamilyTarget {
    #[default]
    Choose,
    New,
    Existing(String),
}

fn person_families(db: &Connection, id: &str, role: Role) -> Result<Vec<Entity>> {
    let mut families = records(
        db,
        "SELECT f.payload FROM record_refs x JOIN records f ON f.id=x.record_id
         WHERE x.target_id=?1 AND f.kind='family' ORDER BY f.sort_name,f.id",
        [id],
    )?;
    families.retain(|family| {
        family
            .data
            .members
            .iter()
            .any(|m| m.person_id == id && m.role == role)
    });
    Ok(families)
}

pub fn parents(db: &Connection, person: &str) -> Result<Vec<Entity>> {
    let mut people = Vec::<Entity>::new();
    for family in person_families(db, person, Role::Child)? {
        for parent in family
            .data
            .members
            .iter()
            .filter(|member| member.role == Role::Partner)
        {
            if people.iter().any(|known| known.id == parent.person_id) {
                continue;
            }
            if let Some(entity) = get(db, &parent.person_id)?.filter(|row| row.kind == Kind::Person)
            {
                people.push(entity);
            }
        }
    }
    Ok(people)
}

pub fn family_options(
    db: &Connection,
    anchor: &str,
    relative: Relative,
) -> Result<Vec<(FamilyTarget, String)>> {
    let families = person_families(db, anchor, relative.anchor_role())?;
    let allow_new = families.is_empty() || relative == Relative::Child;
    let mut options = Vec::new();
    for family in families {
        let partners = family
            .data
            .members
            .iter()
            .filter(|member| member.role == Role::Partner);
        let partners = partners
            .map(|member| get(db, &member.person_id))
            .collect::<Result<Vec<_>>>()?;
        let partners: Vec<_> = partners.iter().flatten().collect();
        if relative.adding_parent()
            && (partners.len() >= 2
                || partners
                    .iter()
                    .any(|person| person.data.sex == relative.sex()))
        {
            continue;
        }
        let label = if !family.title.is_empty() {
            family.title.clone()
        } else {
            inferred_title(db, &family)?
        };
        options.push((
            FamilyTarget::Existing(family.id),
            if label.is_empty() {
                crate::locale::tr("Famiglia senza nome").into()
            } else {
                label
            },
        ));
    }
    if allow_new {
        options.push((FamilyTarget::New, crate::locale::tr("Nuovo nucleo").into()));
    }
    Ok(options)
}

fn inferred_title(db: &Connection, family: &Entity) -> Result<String> {
    let members = &family.data.members;
    let mut names = Vec::new();
    for member in members
        .iter()
        .filter(|member| member.role == Role::Partner)
        .chain(members.iter().filter(|member| member.role == Role::Child))
    {
        if let Some(person) = get(db, &member.person_id)? {
            if !person.title.is_empty() {
                names.push(person.title);
            }
        }
        if names.len() == 2 {
            break;
        }
    }
    Ok(names.join(" · "))
}

impl FamilyEdit {
    pub fn apply(&self, db: &Connection, person: &Entity, existing_person: bool) -> Result<Entity> {
        if self.subject == person.id || self.anchor == person.id {
            return Err("Scegli una persona diversa.".into());
        }
        let subject = get(db, &self.subject)?.filter(|row| row.kind == Kind::Person);
        if subject.is_none() {
            return Err("La persona di partenza non è più presente.".into());
        }
        if self.relative.collateral() {
            if !parents(db, &self.subject)?
                .iter()
                .any(|parent| parent.id == self.anchor)
            {
                return Err("Scegli un genitore dal ramo da collegare.".into());
            }
        } else if self.subject != self.anchor {
            return Err("La relazione scelta non corrisponde alla persona di partenza.".into());
        }
        if self.relative.adding_parent()
            && !person.data.sex.is_empty()
            && person.data.sex != self.relative.sex()
        {
            return Err(
                "Il sesso registrato non corrisponde alla voce di parentela scelta.".into(),
            );
        }
        if !family_options(db, &self.anchor, self.relative)?
            .iter()
            .any(|(target, _)| target == &self.family)
        {
            return Err("Il nucleo è cambiato. Riapri il menu della persona e scegli dove aggiungere il parente.".into());
        }
        let mut family = match &self.family {
            FamilyTarget::Existing(id) => get(db, id)?.ok_or("Il nucleo non è più presente.")?,
            FamilyTarget::New => {
                let mut family = Entity::new("", Kind::Family, "");
                family.data.members.push(Member {
                    person_id: self.anchor.clone(),
                    role: self.relative.anchor_role(),
                    relationship: Relationship::Biological,
                });
                family
            }
            FamilyTarget::Choose => return Err("Scegli un nucleo.".into()),
        };
        if family
            .data
            .members
            .iter()
            .any(|member| member.person_id == person.id)
        {
            return Err("Questa persona appartiene già al nucleo.".into());
        }
        let role = self.relative.relative_role();
        if existing_person {
            for member in family
                .data
                .members
                .iter()
                .filter(|member| member.role != role)
            {
                let (ancestor, descendant) = if role == Role::Partner {
                    (&person.id, &member.person_id)
                } else {
                    (&member.person_id, &person.id)
                };
                if reaches_descendant(db, descendant, ancestor)? {
                    return Err("Questo collegamento creerebbe un ciclo di parentela.".into());
                }
            }
            if self.relative.collateral()
                && (reaches_descendant(db, &self.anchor, &person.id)?
                    || reaches_descendant(db, &person.id, &self.anchor)?)
            {
                return Err(
                    "La persona è già un ascendente o discendente del genitore scelto.".into(),
                );
            }
        }
        let automatic_title =
            family.title.is_empty() || family.title == inferred_title(db, &family)?;
        family.data.members.push(Member {
            person_id: person.id.clone(),
            role,
            relationship: Relationship::Biological,
        });
        if automatic_title {
            family.title = inferred_title(db, &family)?;
        }
        Ok(family)
    }
}

pub(crate) fn reaches_descendant(
    db: &Connection,
    ancestor: &str,
    descendant: &str,
) -> Result<bool> {
    Ok(db.query_row(
        "WITH RECURSIVE descendants(id) AS (
           SELECT ?1
           UNION
           SELECT json_extract(child.value,'$.personId')
           FROM descendants d
           JOIN record_refs ref ON ref.target_id=d.id
           JOIN records f ON f.id=ref.record_id AND f.kind='family'
           JOIN json_each(f.payload,'$.data.members') parent
             ON json_extract(parent.value,'$.personId')=d.id
             AND json_extract(parent.value,'$.role')='partner'
           JOIN json_each(f.payload,'$.data.members') child
             ON json_extract(child.value,'$.role')='child'
         )
         SELECT EXISTS(SELECT 1 FROM descendants WHERE id=?2)",
        params![ancestor, descendant],
        |row| row.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    fn person(name: &str, sex: &str) -> Entity {
        let mut person = Entity::new("", Kind::Person, name);
        person.data.sex = sex.to_owned();
        person
    }

    #[test]
    fn quick_relatives_follow_the_right_branch_and_undo_atomically() -> Result<()> {
        let temporary = tempfile::tempdir()?;
        let mut store = Store::create(&temporary.path().join("test.oftree"))?;
        let child = store.save(person("Ada", "F"))?;
        let father = store.save_person(
            person("Paolo", "M"),
            &VitalDates::default(),
            Some(&FamilyEdit {
                relative: Relative::Father,
                subject: child.id.clone(),
                anchor: child.id.clone(),
                family: FamilyTarget::New,
            }),
        )?;
        let mother_choice = store.family_options(&child.id, Relative::Mother)?;
        assert_eq!(mother_choice.len(), 1);
        assert!(matches!(mother_choice[0].0, FamilyTarget::Existing(_)));
        let mut dates = VitalDates::default();
        dates.birth.value = "8/2/1888".into();
        dates.death.value = "1942".into();
        let mother_edit = FamilyEdit {
            relative: Relative::Mother,
            subject: child.id.clone(),
            anchor: child.id.clone(),
            family: mother_choice[0].0.clone(),
        };
        let mother = store.save_person(person("Marta", "F"), &dates, Some(&mother_edit))?;
        assert_eq!(store.parents(&child.id)?.len(), 2);
        assert!(store
            .related(&child.id)?
            .iter()
            .any(|row| row.kind == Kind::Family && row.title == "Paolo · Marta"));
        assert_eq!(store.vital_dates(&mother.id)?.birth.value, "08/02/1888");
        store.history(false)?;
        assert!(store.get(&mother.id)?.is_none());
        assert!(store.related(&mother.id)?.is_empty());
        assert_eq!(store.parents(&child.id)?, vec![father.clone()]);
        store.history(true)?;
        assert_eq!(store.parents(&child.id)?.len(), 2);
        assert_eq!(store.vital_dates(&mother.id)?.death.value, "1942");

        let uncle = store.save_person(
            person("Giovanni", "M"),
            &VitalDates::default(),
            Some(&FamilyEdit {
                relative: Relative::Uncle,
                subject: child.id.clone(),
                anchor: mother.id.clone(),
                family: FamilyTarget::New,
            }),
        )?;
        let branch = store
            .related(&uncle.id)?
            .into_iter()
            .find(|row| row.kind == Kind::Family)
            .unwrap();
        assert!(branch
            .data
            .members
            .iter()
            .any(|member| member.person_id == mother.id && member.role == Role::Child));
        assert!(!branch
            .data
            .members
            .iter()
            .any(|member| member.person_id == father.id));
        let child_edit = FamilyEdit {
            relative: Relative::Child,
            subject: child.id.clone(),
            anchor: child.id.clone(),
            family: FamilyTarget::New,
        };
        assert!(store.link_relative(&father.id, &child_edit).is_err());
        let grandchild = store.save(person("Elena", "F"))?;
        store.link_relative(&grandchild.id, &child_edit)?;
        assert_eq!(store.parents(&grandchild.id)?, vec![child]);
        Ok(())
    }

    #[test]
    fn editing_dates_keeps_event_details_and_invalid_dates_leave_no_records() -> Result<()> {
        let temporary = tempfile::tempdir()?;
        let mut store = Store::create(&temporary.path().join("test.oftree"))?;
        let saved = store.save(person("Ada", "F"))?;
        let mut birth = Entity::new("", Kind::Event, "Nascita");
        birth.data.owner_id = saved.id.clone();
        birth.data.event_type = "BIRT".into();
        birth.data.date = "ABT 1900".into();
        birth.data.place_text = "Orvieto, Italia".into();
        let birth = store.save(birth)?;
        let mut dates = store.vital_dates(&saved.id)?;
        assert_eq!(dates.birth.value, "ABT 1900");
        dates.birth.value = "29.02.1904".into();
        store.save_person(saved, &dates, None)?;
        let updated = store.get(&birth.id)?.unwrap();
        assert_eq!(updated.data.date, "29 FEB 1904");
        assert_eq!(updated.data.place_text, birth.data.place_text);
        assert_eq!(input_date("1904-02-29")?, updated.data.date);
        dates.birth.value = "31/2/1904".into();
        assert!(store
            .save_person(person("Da annullare", ""), &dates, None)
            .is_err());
        assert_eq!(store.summary()?.counts["person"], 1);
        Ok(())
    }
    #[test]
    fn place_only_birth_reuses_city_and_undo_is_atomic() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let mut store = Store::create(&directory.path().join("test.oftree"))?;
        let city = crate::explore::local_places("Milano").remove(0);
        assert_eq!(city.name, "Milano");
        assert!(city.summary.ends_with("Italia"));
        let mut place = Entity::new("", Kind::Place, format!("{}, {}", city.name, city.summary));
        place.data.latitude = Some(city.lat);
        place.data.longitude = Some(city.lon);
        let mut dates = VitalDates::default();
        dates.birth.place = PlaceInput {
            text: place.title.clone(),
            selected: Some(place),
            changed: true,
        };
        let ada = store.save_person(person("Ada", "F"), &dates, None)?;
        assert_eq!(
            store.vital_dates(&ada.id)?.birth.place.text,
            "Milano, MI, Italia"
        );
        store.save_person(person("Aldo", "M"), &dates, None)?;
        assert_eq!(store.birth_places()?[0].count, 2);
        assert_eq!(store.summary()?.counts["place"], 1);
        store.history(false)?;
        store.history(false)?;
        assert!(store.birth_places()?.is_empty());
        assert_eq!(
            store
                .summary()?
                .counts
                .get("place")
                .copied()
                .unwrap_or_default(),
            0
        );
        Ok(())
    }
}

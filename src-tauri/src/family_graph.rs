use crate::store::{get, records, Result};
use genealogy_core::{
    exchange::{self, Import},
    gedcom,
    model::{Entity, Kind},
};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet, VecDeque};

pub const SAMPLE: &[u8] = include_bytes!("../../samples/valdieri-7.ged");
#[cfg(native_mac)]
pub const NATIVE_SAMPLE: &[u8] = include_bytes!("../../samples/valdieri-extended.ged");
const MAX_PEOPLE: usize = 64;
const MAX_FAMILIES: usize = 48;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyGraph {
    pub(crate) focus_id: String,
    pub(crate) people: Vec<Entity>,
    pub(crate) families: Vec<Entity>,
    pub(crate) truncated: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) sample_events: Vec<Entity>,
    pub(crate) details: BTreeMap<String, PersonDetails>,
}

#[derive(Clone, Default, Serialize)]
pub struct PersonDetails {
    pub(crate) birth: String,
    pub(crate) death: String,
    pub(crate) portrait: Option<String>,
}

fn dates<'a>(events: impl Iterator<Item = &'a Entity>) -> PersonDetails {
    let mut details = PersonDetails::default();
    for event in events {
        let date = &event.data.date;
        match event.data.event_type.as_str() {
            "BIRT" if details.birth.is_empty() => details.birth = date.clone(),
            "DEAT" if details.death.is_empty() => details.death = date.clone(),
            _ => {}
        }
    }
    details
}

pub fn sample_import() -> Result<Import> {
    Ok(Import {
        id: "sample".into(),
        document: gedcom::parse(SAMPLE)?,
    })
}

pub fn sample(focus: &str) -> Result<Option<FamilyGraph>> {
    sample_graph(sample_import()?, focus)
}

#[cfg(native_mac)]
pub fn native_sample(focus: &str) -> Result<Option<FamilyGraph>> {
    let import = Import {
        id: "sample".into(),
        document: gedcom::parse(NATIVE_SAMPLE)?,
    };
    sample_graph(import, focus)
}

fn sample_graph(import: Import, focus: &str) -> Result<Option<FamilyGraph>> {
    let mut people = Vec::new();
    let mut families = Vec::new();
    let mut sample_events = Vec::new();
    for row in exchange::project(&import) {
        match row.entity.kind {
            Kind::Person => people.push(row.entity),
            Kind::Family => families.push(row.entity),
            Kind::Event => sample_events.push(row.entity),
            _ => {}
        }
    }
    let focus_id = people
        .iter()
        .find(|row| row.id == focus)
        .or_else(|| people.iter().find(|row| row.title == "Bianca Belli"))
        .or_else(|| people.first())
        .map(|root| root.id.clone());
    let details = people
        .iter()
        .map(|person| {
            (
                person.id.clone(),
                dates(
                    sample_events
                        .iter()
                        .filter(|event| event.data.owner_id == person.id),
                ),
            )
        })
        .collect();
    Ok(focus_id.map(|focus_id| FamilyGraph {
        focus_id,
        people,
        families,
        truncated: false,
        sample_events,
        details,
    }))
}

pub fn load(db: &Connection, focus: &str, levels: u8) -> Result<Option<FamilyGraph>> {
    load_scope(
        db,
        focus,
        levels.clamp(1, 3) as usize,
        MAX_PEOPLE,
        MAX_FAMILIES,
    )
}

#[cfg(native_mac)]
pub fn load_native(db: &Connection, focus: &str, levels: usize) -> Result<Option<FamilyGraph>> {
    load_scope(db, focus, levels, 256, 220)
}

pub fn load_all(db: &Connection, focus: &str) -> Result<Option<FamilyGraph>> {
    let tx = db.unchecked_transaction()?;
    let people = records(
        &tx,
        "SELECT payload FROM records WHERE kind='person' ORDER BY sort_name,id",
        [],
    )?;
    let Some(root) = people
        .iter()
        .find(|person| person.id == focus)
        .or_else(|| people.first())
    else {
        return Ok(None);
    };
    let focus_id = root.id.clone();
    let families = records(
        &tx,
        "SELECT payload FROM records WHERE kind='family' ORDER BY sort_name,id",
        [],
    )?;
    let vital_events = records(
        &tx,
        "SELECT payload FROM records WHERE kind='event' AND event_type IN ('BIRT','DEAT')
         ORDER BY date_key IS NULL, date_key,id",
        [],
    )?;
    let mut by_owner: BTreeMap<&str, Vec<&Entity>> = BTreeMap::new();
    for event in &vital_events {
        by_owner
            .entry(&event.data.owner_id)
            .or_default()
            .push(event);
    }
    let details = people
        .iter()
        .map(|person| {
            let events = by_owner
                .get(person.id.as_str())
                .into_iter()
                .flatten()
                .copied();
            (person.id.clone(), dates(events))
        })
        .collect();
    tx.commit()?;
    Ok(Some(FamilyGraph {
        focus_id,
        people,
        families,
        details,
        truncated: false,
        sample_events: Vec::new(),
    }))
}

fn load_scope(
    db: &Connection,
    focus: &str,
    levels: usize,
    max_people: usize,
    max_families: usize,
) -> Result<Option<FamilyGraph>> {
    let tx = db.unchecked_transaction()?;
    let requested = if focus.is_empty() {
        None
    } else {
        get(&tx, focus)?.filter(|person| person.kind == Kind::Person)
    };
    let root = match requested {
        Some(person) => Some(person),
        None => {
            let linked = records(
                &tx,
                "SELECT p.payload FROM records p WHERE p.kind='person' AND EXISTS (
                    SELECT 1 FROM record_refs x JOIN records f ON f.id=x.record_id
                    WHERE x.target_id=p.id AND f.kind='family'
                ) ORDER BY p.sort_name, p.id LIMIT 1",
                [],
            )?;
            if linked.is_empty() {
                records(
                    &tx,
                    "SELECT payload FROM records WHERE kind='person' ORDER BY sort_name,id LIMIT 1",
                    [],
                )?
                .pop()
            } else {
                linked.into_iter().next()
            }
        }
    };
    let Some(root) = root else {
        return Ok(None);
    };
    let focus_id = root.id.clone();
    let mut people = vec![root];
    let mut families = Vec::new();
    let mut seen_people = HashSet::from([focus_id.clone()]);
    let mut seen_families = HashSet::new();
    let mut frontier = VecDeque::from([(focus_id.clone(), 0)]);
    let mut truncated = false;
    while let Some((person, distance)) = frontier.pop_front() {
        if distance >= levels {
            continue;
        }
        let next_families = records(
            &tx,
            "SELECT f.payload FROM record_refs x JOIN records f ON f.id=x.record_id
             WHERE x.target_id=?1 AND f.kind='family' ORDER BY f.sort_name,f.id LIMIT ?2",
            params![person, (max_families + 1) as i64],
        )?;
        for family in next_families {
            if !seen_families.insert(family.id.clone()) {
                continue;
            }
            if families.len() >= max_families {
                truncated = true;
                break;
            }
            for member in &family.data.members {
                if seen_people.contains(&member.person_id) {
                    continue;
                }
                if people.len() >= max_people {
                    truncated = true;
                    break;
                }
                if let Some(person) =
                    get(&tx, &member.person_id)?.filter(|row| row.kind == Kind::Person)
                {
                    seen_people.insert(person.id.clone());
                    frontier.push_back((person.id.clone(), distance + 1));
                    people.push(person);
                }
            }
            families.push(family);
        }
    }
    let mut details = BTreeMap::new();
    for person in &people {
        let vital_events = records(
            &tx,
            "SELECT payload FROM records WHERE kind='event' AND owner_id=?1
                AND event_type IN ('BIRT','DEAT') ORDER BY date_key IS NULL, date_key,id",
            [&person.id],
        )?;
        details.insert(person.id.clone(), dates(vital_events.iter()));
    }
    tx.commit()?;
    Ok(Some(FamilyGraph {
        focus_id,
        people,
        families,
        truncated,
        sample_events: Vec::new(),
        details,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    #[test]
    fn loads_linked_generations_and_falls_back_after_focus_deletion() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut store = Store::create(&dir.path().join("Valdieri.oftree"))?;
        assert!(store.family_graph("", 2)?.is_none());
        store.import_bytes(SAMPLE)?;
        let chart = store.family_graph("", 1)?.unwrap();
        let root = chart
            .people
            .iter()
            .find(|person| person.id == chart.focus_id)
            .unwrap();
        assert_eq!(root.title, "Bianca Belli");
        assert_eq!(chart.families.len(), 2);
        assert_eq!(chart.people.len(), 6);
        let ada = chart
            .people
            .iter()
            .find(|person| person.title == "Ada Valdieri")
            .unwrap();
        assert_eq!(store.family_graph(&ada.id, 1)?.unwrap().people.len(), 3);
        assert_eq!(store.family_graph(&ada.id, 2)?.unwrap().people.len(), 6);
        store.delete(&ada.id)?;
        let fallback = store.family_graph(&ada.id, 2)?.unwrap();
        assert_ne!(fallback.focus_id, ada.id);
        assert!(!fallback.people.iter().any(|person| person.id == ada.id));
        Ok(())
    }
}

#[cfg(native_mac)]
pub type Folds = std::collections::BTreeSet<(String, bool)>;

#[cfg(native_mac)]
impl FamilyGraph {
    // Remove only the selected side of a family. A person reachable via another
    // branch remains visible, including in pedigrees with shared ancestors.
    pub fn fold(&mut self, folds: &Folds) {
        use genealogy_core::model::Role;
        if folds.is_empty() {
            return;
        }
        // Clip links before traversing, so a second partner cannot reopen a
        // collapsed descent. Keep the union itself and reachable spouses.
        let mut by_person = BTreeMap::<String, Vec<usize>>::new();
        for (i, family) in self.families.iter_mut().enumerate() {
            let down =
                family.data.members.iter().any(|m| {
                    m.role == Role::Partner && folds.contains(&(m.person_id.clone(), false))
                });
            family.data.members.retain(|m| {
                m.role != Role::Child || (!down && !folds.contains(&(m.person_id.clone(), true)))
            });
            for m in &family.data.members {
                by_person.entry(m.person_id.clone()).or_default().push(i);
            }
        }
        let mut people = HashSet::from([self.focus_id.clone()]);
        let mut queue = VecDeque::from([self.focus_id.clone()]);
        let mut families = HashSet::new();
        while let Some(id) = queue.pop_front() {
            for &i in by_person.get(&id).into_iter().flatten() {
                let f = &self.families[i];
                if f.data.members.len() < 2 || !families.insert(f.id.clone()) {
                    continue;
                }
                for m in &f.data.members {
                    if people.insert(m.person_id.clone()) {
                        queue.push_back(m.person_id.clone());
                    }
                }
            }
        }
        self.families.retain(|f| families.contains(&f.id));
        self.people.retain(|p| people.contains(&p.id));
    }
}
#[cfg(all(test, native_mac))]
#[test]
fn collapsing_one_side_preserves_the_other() {
    let mut g = native_sample("").unwrap().unwrap();
    let id = g
        .people
        .iter()
        .find(|p| p.title == "Leone Belli")
        .unwrap()
        .id
        .clone();
    g.fold(&Folds::from([(id, true)]));
    for name in ["Leone Belli", "Giacomo Valdieri", "Bianca Belli"] {
        assert!(g.people.iter().any(|p| p.title == name));
    }
    assert!(!g.people.iter().any(|p| p.title == "Vittorio Belli"));
}

#[cfg(all(test, native_mac))]
#[test]
fn collapsing_descendants_preserves_spouse() {
    let mut g = native_sample("").unwrap().unwrap();
    let id = g
        .people
        .iter()
        .find(|p| p.title == "Bianca Belli")
        .unwrap()
        .id
        .clone();
    g.focus_id = id.clone();
    g.fold(&Folds::from([(id, false)]));
    assert!(g.people.iter().any(|p| p.title == "Elio Mari"));
    assert!(!g.people.iter().any(|p| p.title == "Teresa Mari"));
}

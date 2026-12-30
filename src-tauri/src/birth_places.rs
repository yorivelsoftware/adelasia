use crate::{family_graph, store::Result};
use genealogy_core::{exchange, model::Kind};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BirthPlace {
    pub id: String,
    pub name: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub count: i64,
}

pub fn load(db: &Connection) -> Result<Vec<BirthPlace>> {
    let mut statement = db.prepare(
        "SELECT COALESCE(place.id, ''), COALESCE(NULLIF(json_extract(place.payload, '$.title'), ''),
            trim(json_extract(event.payload, '$.data.placeText'))) AS name,
            json_extract(place.payload, '$.data.latitude'), json_extract(place.payload, '$.data.longitude'),
            COUNT(*)
         FROM records event
         JOIN records person ON person.id=event.owner_id AND person.kind='person'
         LEFT JOIN records place ON place.id=json_extract(event.payload, '$.data.placeId') AND place.kind='place'
         WHERE event.kind='event' AND event.event_type='BIRT'
         GROUP BY 1, 2, 3, 4
         HAVING name IS NOT NULL AND name <> ''
         ORDER BY 2 COLLATE NOCASE",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(BirthPlace {
            id: row.get(0)?,
            name: row.get(1)?,
            latitude: row.get(2)?,
            longitude: row.get(3)?,
            count: row.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn sample() -> Result<Vec<BirthPlace>> {
    let import = family_graph::sample_import()?;
    let rows = exchange::project(&import);
    let places: BTreeMap<_, _> = rows
        .iter()
        .filter(|row| row.entity.kind == Kind::Place)
        .map(|row| (row.entity.id.as_str(), &row.entity))
        .collect();
    let mut births = BTreeMap::<_, BirthPlace>::new();
    for row in rows
        .iter()
        .filter(|row| row.entity.kind == Kind::Event && row.entity.data.event_type == "BIRT")
    {
        let data = &row.entity.data;
        let place = places.get(data.place_id.as_str());
        let name = place
            .map_or(data.place_text.as_str(), |entity| &entity.title)
            .trim();
        if name.is_empty() {
            continue;
        }
        let entry = births
            .entry((name, data.place_id.as_str()))
            .or_insert_with(|| BirthPlace {
                id: data.place_id.clone(),
                name: name.into(),
                latitude: place.and_then(|entity| entity.data.latitude),
                longitude: place.and_then(|entity| entity.data.longitude),
                count: 0,
            });
        entry.count += 1;
    }
    Ok(births.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    #[test]
    fn groups_births_and_joins_the_linked_coordinates() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let mut store = Store::create(&directory.path().join("Valdieri.oftree"))?;
        store.import_bytes(family_graph::SAMPLE)?;
        let places = store.birth_places()?;
        let orvieto = places
            .iter()
            .find(|place| place.name.starts_with("Orvieto"))
            .unwrap();
        assert_eq!(orvieto.count, 2);
        assert!(orvieto.latitude.is_some());
        assert_eq!(sample()?.len(), places.len());
        Ok(())
    }
}

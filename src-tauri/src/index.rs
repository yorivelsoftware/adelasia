use genealogy_core::{
    date,
    model::{Entity, Kind, Role},
};
use std::collections::HashMap;
pub struct Data {
    pub records: Vec<Entity>,
    by_id: HashMap<String, usize>,
    by_owner: HashMap<String, Vec<usize>>,
    pub parents: HashMap<String, Vec<String>>,
    pub children: HashMap<String, Vec<String>>,
    pub partners: HashMap<String, Vec<String>>,
}

impl Data {
    pub fn new(records: Vec<Entity>) -> Self {
        let mut data = Self {
            by_id: HashMap::new(),
            by_owner: HashMap::new(),
            parents: HashMap::new(),
            children: HashMap::new(),
            partners: HashMap::new(),
            records,
        };
        for (index, record) in data.records.iter().enumerate() {
            data.by_id.insert(record.id.clone(), index);
            if !record.data.owner_id.is_empty() {
                data.by_owner
                    .entry(record.data.owner_id.clone())
                    .or_default()
                    .push(index);
            }
            if record.kind != Kind::Family {
                continue;
            }
            let partners = record
                .data
                .members
                .iter()
                .filter(|member| member.role == Role::Partner);
            for partner in partners.clone() {
                for other in partners
                    .clone()
                    .filter(|other| other.person_id != partner.person_id)
                {
                    insert_link(&mut data.partners, &partner.person_id, &other.person_id);
                }
                for child in record
                    .data
                    .members
                    .iter()
                    .filter(|member| member.role == Role::Child)
                {
                    insert_link(&mut data.parents, &child.person_id, &partner.person_id);
                    insert_link(&mut data.children, &partner.person_id, &child.person_id);
                }
            }
        }
        data
    }

    pub fn get(&self, id: &str) -> Option<&Entity> {
        self.by_id.get(id).map(|&index| &self.records[index])
    }

    pub fn name(&self, id: &str) -> &str {
        self.get(id).map_or("—", |row| row.title.as_str())
    }

    pub fn rows(&self, kind: Kind) -> impl Iterator<Item = &Entity> {
        self.records.iter().filter(move |row| row.kind == kind)
    }

    pub fn owned<'a>(&'a self, owner: &str) -> impl Iterator<Item = &'a Entity> {
        self.by_owner
            .get(owner)
            .into_iter()
            .flatten()
            .map(|&index| &self.records[index])
    }

    pub fn event(&self, id: &str, tag: &str) -> Option<&Entity> {
        self.owned(id)
            .filter(|row| row.kind == Kind::Event && row.data.event_type == tag)
            .min_by_key(|row| {
                (
                    row.data.date.is_empty(),
                    date::ordering_key(&row.data.date),
                    &row.id,
                )
            })
    }

    pub fn place<'a>(&'a self, event: &'a Entity) -> &'a str {
        self.get(&event.data.place_id)
            .map_or_else(|| event.data.place_text.trim(), |place| place.title.trim())
    }
}
fn insert_link(links: &mut HashMap<String, Vec<String>>, from: &str, to: &str) {
    let group = links.entry(from.to_owned()).or_default();
    if from != to && !group.iter().any(|id| id == to) {
        group.push(to.to_owned());
    }
}

pub fn event_name(tag: &str) -> &str {
    match tag {
        "BIRT" => "Nascita",
        "DEAT" => "Morte",
        "MARR" => "Matrimonio",
        "BURI" => "Sepoltura",
        "RESI" => "Residenza",
        "IMMI" => "Immigrazione",
        "EMIG" => "Emigrazione",
        "DIV" => "Divorzio",
        "BAPM" | "CHR" => "Battesimo",
        "OCCU" => "Professione",
        _ => tag,
    }
}

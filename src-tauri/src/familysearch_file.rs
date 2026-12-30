use crate::store::Result;
use genealogy_core::gedcom::{Document, Node, Version};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

type PartnerKey = (String, String);

#[derive(Default)]
struct Family {
    children: BTreeMap<String, &'static str>,
    facts: Vec<Node>,
}

pub fn convert(bytes: &[u8]) -> Result<(Vec<u8>, usize)> {
    let source: Value = serde_json::from_slice(bytes)?;
    let people = array(&source, "persons");
    if people.is_empty() {
        return Err("Il file GEDCOM X non contiene persone.".into());
    }
    let mut ids = HashMap::new();
    let mut roots = vec![Node::new("HEAD", "")];
    roots[0].set("SOUR", "ADELASIA");
    let mut version = Node::new("GEDC", "");
    version.set("VERS", "7.0");
    roots[0].children.push(version);
    let mut skipped = 0;
    for (index, person) in people.iter().enumerate() {
        let id = string(person, "id");
        if !id.is_empty() && ids.contains_key(id) {
            return Err("Il file contiene identificativi personali duplicati.".into());
        }
        let xref = format!("@I{}@", index + 1);
        if !id.is_empty() {
            ids.insert(id, xref.clone());
        }
        let mut node = Node::new("INDI", "");
        node.xref = Some(xref);
        node.set("_FSID", &clean(id));
        if person.get("living").and_then(Value::as_bool) == Some(true) {
            node.set("_LIVING", "Y");
        }
        let sex = tag(string(&person["gender"], "type"));
        node.set(
            "SEX",
            match sex {
                "Male" => "M",
                "Female" => "F",
                "Intersex" => "X",
                _ => "",
            },
        );
        let mut names = array(person, "names").iter().collect::<Vec<_>>();
        names.sort_by_key(|name| name["preferred"].as_bool() != Some(true));
        for name in names {
            for form in array(name, "nameForms") {
                let part = |kind| {
                    array(form, "parts")
                        .iter()
                        .find(|row| tag(string(row, "type")) == kind)
                        .map_or_else(String::new, |row| clean(string(row, "value")))
                };
                let (given, surname) = (part("Given"), part("Surname"));
                let full = clean(string(form, "fullText"));
                let mut name = Node::new(
                    "NAME",
                    if !surname.is_empty() {
                        format!("{given} /{surname}/")
                    } else if !full.is_empty() {
                        full
                    } else {
                        given.clone()
                    },
                );
                name.set("GIVN", &given);
                name.set("SURN", &surname);
                name.set("NPFX", &part("Prefix"));
                name.set("NSFX", &part("Suffix"));
                if !name.value.is_empty() {
                    node.children.push(name);
                }
            }
        }
        let display = clean(string(&person["display"], "name"));
        if node.child("NAME").is_none() && !display.is_empty() {
            node.set("NAME", &display);
        }
        for fact in array(person, "facts") {
            node.children.push(event(fact));
        }
        for note in array(person, "notes") {
            let text = string(note, "text");
            if !text.trim().is_empty() {
                let mut node_note = Node::new("NOTE", "");
                node_note.set_text(text);
                node.children.push(node_note);
            }
        }
        roots.push(node);
    }

    let mut families = BTreeMap::<PartnerKey, Family>::new();
    for relation in array(&source, "relationships") {
        let one = lookup(&relation["person1"], &ids);
        let two = lookup(&relation["person2"], &ids);
        let (Some(one), Some(two)) = (one, two) else {
            skipped += 1;
            continue;
        };
        if one == two {
            skipped += 1;
            continue;
        }
        match tag(string(relation, "type")) {
            "Couple" => {
                let family = families.entry(partners(Some(one), Some(two))).or_default();
                family
                    .facts
                    .extend(array(relation, "facts").iter().map(event));
            }
            "ParentChild" => {
                let family = families.entry(partners(Some(one), None)).or_default();
                family.children.insert(two.clone(), relationship(relation));
            }
            _ => skipped += 1,
        }
    }
    for relation in array(&source, "childAndParentsRelationships") {
        let Some(child) = lookup(&relation["child"], &ids) else {
            skipped += 1;
            continue;
        };
        let first =
            lookup(&relation["parent1"], &ids).or_else(|| lookup(&relation["father"], &ids));
        let second =
            lookup(&relation["parent2"], &ids).or_else(|| lookup(&relation["mother"], &ids));
        if (first.is_none() && second.is_none())
            || first == Some(child)
            || second == Some(child)
            || (first.is_some() && first == second)
        {
            skipped += 1;
            continue;
        }
        let relation_type = relationship(relation);
        for parent in [first, second].into_iter().flatten() {
            if let Some(record) = families.get_mut(&partners(Some(parent), None)) {
                record.children.remove(child);
            }
        }
        families
            .entry(partners(first, second))
            .or_default()
            .children
            .insert(child.clone(), relation_type);
    }
    families.retain(|(a, b), family| {
        (!a.is_empty() && !b.is_empty()) || !family.children.is_empty() || !family.facts.is_empty()
    });

    let index = roots
        .iter()
        .enumerate()
        .filter_map(|(i, node)| node.xref.clone().map(|xref| (xref, i)))
        .collect::<HashMap<_, _>>();
    for (i, ((a, b), family)) in families.into_iter().enumerate() {
        let id = format!("@F{}@", i + 1);
        let mut node = Node::new("FAM", "");
        node.xref = Some(id.clone());
        for (role, parent) in [("HUSB", a), ("WIFE", b)] {
            if let Some(&i) = index.get(&parent) {
                node.set(role, &parent);
                roots[i].children.push(Node::new("FAMS", &id));
            }
        }
        for (child, relationship) in family.children {
            node.children.push(Node::new("CHIL", &child));
            if let Some(&i) = index.get(&child) {
                let mut pointer = Node::new("FAMC", &id);
                pointer.set("PEDI", relationship);
                roots[i].children.push(pointer);
            }
        }
        node.children.extend(family.facts);
        roots.push(node);
    }
    roots.push(Node::new("TRLR", ""));
    Ok((
        Document {
            version: Version::V7,
            roots,
            warnings: vec![],
        }
        .render()
        .into_bytes(),
        skipped,
    ))
}

fn array<'a>(object: &'a Value, key: &str) -> &'a [Value] {
    object[key].as_array().map_or(&[], Vec::as_slice)
}
fn string<'a>(object: &'a Value, key: &str) -> &'a str {
    object[key].as_str().unwrap_or_default()
}
fn tag(value: &str) -> &str {
    value.rsplit(['/', '#']).next().unwrap_or(value)
}
fn clean(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn lookup<'a>(reference: &Value, ids: &'a HashMap<&str, String>) -> Option<&'a String> {
    ids.get(string(reference, "resourceId"))
        .or_else(|| ids.get(tag(string(reference, "resource"))))
}
fn partners(one: Option<&String>, two: Option<&String>) -> PartnerKey {
    let mut keys = [
        one.cloned().unwrap_or_default(),
        two.cloned().unwrap_or_default(),
    ];
    keys.sort();
    let [one, two] = keys;
    if one.is_empty() {
        (two, one)
    } else {
        (one, two)
    }
}
fn relationship(relation: &Value) -> &'static str {
    let facts = [
        "facts",
        "parent1Facts",
        "parent2Facts",
        "fatherFacts",
        "motherFacts",
    ];
    for field in facts {
        for fact in array(relation, field) {
            match tag(string(fact, "type")) {
                "AdoptiveParent" => return "ADOPTED",
                "StepParent" | "FosterParent" => return "FOSTER",
                _ => {}
            }
        }
    }
    "BIRTH"
}
fn event(fact: &Value) -> Node {
    let kind = tag(string(fact, "type"));
    let tag = match kind {
        "Birth" => "BIRT",
        "Death" => "DEAT",
        "Burial" => "BURI",
        "Marriage" => "MARR",
        "Divorce" => "DIV",
        "Christening" => "CHR",
        "Baptism" => "BAPM",
        "Residence" => "RESI",
        "Occupation" => "OCCU",
        "Immigration" => "IMMI",
        "Emigration" => "EMIG",
        "Census" => "CENS",
        "Adoption" => "ADOP",
        _ => "EVEN",
    };
    let mut event = Node::new(tag, clean(string(fact, "value")));
    if tag == "EVEN" {
        event.set("TYPE", &clean(kind));
    }
    let raw = clean(string(&fact["date"], "original"));
    let formal = string(&fact["date"], "formal");
    if let Some(formal) = formal.strip_prefix('+').filter(|text| !text.contains('/')) {
        let converted = match formal.split('-').collect::<Vec<_>>().as_slice() {
            [year, month, day] => {
                crate::person_edit::input_date(&format!("{day}/{month}/{year}")).ok()
            }
            [year] => crate::person_edit::input_date(year).ok(),
            _ => None,
        };
        if let Some(converted) = converted {
            event.set("DATE", &converted);
        }
    }
    if event.child("DATE").is_none() {
        event.set("DATE", &raw);
    }
    let place = clean(string(&fact["place"], "original"));
    event.set("PLAC", &place);
    event
}

#[cfg(test)]
mod tests {
    use super::*;
    use genealogy_core::{
        exchange::{self, Import},
        gedcom,
        model::Kind,
    };

    #[test]
    fn local_gedcom_x_preserves_family_names_and_dates() -> Result<()> {
        let input = br##"{
          "persons":[
            {"id":"A001","names":[{"nameForms":[{"fullText":"Ada Belli","parts":[{"type":"http://gedcomx.org/Given","value":"Ada"},{"type":"http://gedcomx.org/Surname","value":"Belli"}]}]}],"facts":[{"type":"http://gedcomx.org/Birth","date":{"formal":"+1908-02-25"},"place":{"original":"Perugia"}}]},
            {"id":"A002","display":{"name":"Carla Belli"}},
            {"id":"A003","display":{"name":"Leone Belli"}}
          ],
          "relationships":[{"type":"http://gedcomx.org/Couple","person1":{"resource":"#A002"},"person2":{"resource":"#A003"}}],
          "childAndParentsRelationships":[{"child":{"resourceId":"A001"},"parent1":{"resourceId":"A002"},"parent2":{"resourceId":"A003"}}]
        }"##;
        let (bytes, skipped) = convert(input)?;
        assert_eq!(skipped, 0);
        let rows = exchange::project(&Import {
            id: "fixture".into(),
            document: gedcom::parse(&bytes)?,
        });
        assert!(rows.iter().any(|row| row.entity.title == "Ada Belli"));
        assert_eq!(
            rows.iter()
                .filter(|row| row.entity.kind == Kind::Family)
                .count(),
            1
        );
        assert!(rows.iter().any(|row| row.entity.data.date == "25 FEB 1908"));
        Ok(())
    }
}

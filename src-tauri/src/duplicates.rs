use crate::{explore::Data, locale::tr, native_explore::Action};
use cpui::Ui;
use genealogy_core::model::Kind;
use std::collections::BTreeMap;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

#[derive(Default)]
pub struct Review {
    pairs: Vec<(String, String)>,
    keep: String,
    remove: String,
    manual: bool,
}
impl Review {
    pub fn reset(&mut self, data: &Data) {
        *self = Self::default();
        let mut names = BTreeMap::new();
        for p in data.rows(Kind::Person) {
            let name: String = p
                .title
                .nfd()
                .filter(|c| !is_combining_mark(*c) && c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect();
            if name.is_empty() {
                continue;
            }
            let first = names.entry(name).or_insert(&p.id);
            if *first != &p.id {
                self.pairs.push((first.to_string(), p.id.clone()));
            }
        }
        if let Some((a, b)) = self.pairs.first() {
            self.keep = a.clone();
            self.remove = b.clone();
        }
    }

    pub fn show(&mut self, ui: &mut Ui<'_>, data: &Data, writable: bool) -> Option<Action> {
        ui.heading(tr("Duplicati"));
        ui.text(tr(
            "I nomi simili possono indicare omonimi. Verifica le due schede prima di unirle.",
        ))
        .w_fill()
        .muted();
        let mut action = None;
        ui.checkbox(&mut self.manual, tr("Confronto manuale"));
        let describe = |id: &str| {
            format!(
                "{} · {} · …{}",
                data.name(id),
                data.event(id, "BIRT").map_or("—", |e| &e.data.date),
                id.chars()
                    .rev()
                    .take(6)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect::<String>()
            )
        };
        if self.manual {
            let people = data
                .rows(Kind::Person)
                .map(|p| (p.id.clone(), describe(&p.id)))
                .collect::<Vec<_>>();
            ui.row().w_fill().gap(10).children(|ui| {
                ui.select(&mut self.keep, &people).w_fill();
                ui.select(&mut self.remove, &people).w_fill();
            });
        } else if self.pairs.is_empty() {
            ui.text(tr("Nessuna corrispondenza")).muted();
            return None;
        } else {
            let labels = self
                .pairs
                .iter()
                .enumerate()
                .map(|(i, (a, b))| (i, format!("{}   /   {}", describe(a), describe(b))))
                .collect::<Vec<_>>();
            let mut index = self
                .pairs
                .iter()
                .position(|(a, b)| {
                    a == &self.keep && b == &self.remove || a == &self.remove && b == &self.keep
                })
                .unwrap_or(0);
            let changed = ui.select(&mut index, &labels).w_fill().changed();
            let pair = &self.pairs[index];
            if changed
                || !(pair.0 == self.keep && pair.1 == self.remove
                    || pair.0 == self.remove && pair.1 == self.keep)
            {
                (self.keep, self.remove) = pair.clone();
            }
        }
        if self.keep.is_empty() || self.remove.is_empty() || self.keep == self.remove {
            return None;
        }
        ui.row().fill().items_start().gap(12).children(|ui| {
            for (id, caption) in [
                (&self.keep, "Scheda principale"),
                (&self.remove, "Scheda da unire"),
            ] {
                ui.key(id, |ui| {
                    ui.scroll().fill().p(14).gap(8).bordered().children(|ui| {
                        ui.text(tr(caption)).muted();
                        ui.heading(data.name(id));
                        if let Some(p) = data.get(id) {
                            ui.text(format!(
                                "{} · {} · {}",
                                tr("Sesso"),
                                p.data.sex,
                                if p.data.living { tr("Vivente") } else { "—" }
                            ));
                            for name in p.data.names.iter().skip(1) {
                                ui.text(name.display());
                            }
                            ui.text(&p.data.wiki_body).w_fill();
                        }
                        for (label, relatives) in [
                            ("Genitori", &data.parents),
                            ("Partner", &data.partners),
                            ("Figli", &data.children),
                        ] {
                            if let Some(ids) = relatives.get(id) {
                                ui.text(tr(label)).font_bold();
                                for relative in ids {
                                    ui.text(data.name(relative));
                                }
                            }
                        }
                        ui.separator();
                        for record in data.owned(id) {
                            ui.text(format!(
                                "{}  {}  {}",
                                record.title,
                                record.data.date,
                                data.place(record)
                            ))
                            .w_fill();
                        }
                    })
                });
            }
        });
        ui.row().w_fill().gap(8).children(|ui| {
            if ui.button(tr("Scambia")).clicked() {
                std::mem::swap(&mut self.keep, &mut self.remove);
            }
            ui.spacer();
            if ui
                .button(tr("Unisci persone"))
                .primary()
                .disabled(!writable)
                .clicked()
            {
                ui.open_dialog("merge")
            }
        });
        ui.dialog("merge").title(tr("Unisci persone")).children(|ui|{
            ui.heading(format!("{} → {}",describe(&self.remove),describe(&self.keep)));
            ui.text(tr("Si conservano gli eventi di entrambe le persone. Verifica le date in conflitto. Puoi annullare la fusione.")).w_fill();
            ui.row().gap(8).children(|ui|{
                if ui.button(tr("Annulla")).clicked(){ui.close_dialog("merge")}
                if ui.button(tr("Conferma")).primary().clicked(){
                    action=Some(Action::Merge(self.keep.clone(),self.remove.clone()));
                    ui.close_dialog("merge");
                }
            });
        });
        action
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Result, Store};
    use genealogy_core::model::{Entity, Member, Relationship, Role};
    #[test]
    fn merge_preserves_relatives_events_and_undo() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut db = Store::create(&dir.path().join("a.oftree"))?;
        let first = db.save(Entity::new("", Kind::Person, "Rosa Belli"))?;
        let other = db.save(Entity::new("", Kind::Person, "Rósa Belli"))?;
        let child = db.save(Entity::new("", Kind::Person, "Elio"))?;
        let mut event = Entity::new("", Kind::Event, "Nascita");
        event.data.owner_id = other.id.clone();
        event.data.event_type = "BIRT".into();
        event.data.date = "1901".into();
        let event = db.save(event)?;
        let mut f = Entity::new("", Kind::Family, "Test");
        for (person, role) in [(&other, Role::Partner), (&child, Role::Child)] {
            f.data.members.push(Member {
                person_id: person.id.clone(),
                role,
                relationship: Relationship::Biological,
            });
        }
        db.save(f)?;
        let mut note = Entity::new("", Kind::Note, "Document");
        note.data.owner_id = other.id.clone();
        let note = db.save(note)?;
        db.save_explore_preferences(&crate::explore::SavedSearches {
            groups: vec![crate::explore::Group {
                name: "Group".into(),
                ids: vec![other.id.clone()],
            }],
            ..Default::default()
        })?;
        let mut review = Review::default();
        review.reset(&Data::new(db.explore_records()?));
        assert_eq!(review.pairs.len(), 1);
        assert!(db.merge_people(&other.id, &child.id).is_err());
        db.merge_people(&first.id, &other.id)?;
        assert_eq!(db.parents(&child.id)?[0].id, first.id);
        assert_eq!(db.get(&event.id)?.unwrap().data.owner_id, first.id);
        assert_eq!(db.get(&note.id)?.unwrap().data.owner_id, first.id);
        assert_eq!(db.explore_preferences()?.groups[0].ids[0], first.id);
        db.history(false)?;
        assert_eq!(db.get(&note.id)?.unwrap(), note);
        assert_eq!(db.explore_preferences()?.groups[0].ids[0], other.id);
        assert_eq!(db.parents(&child.id)?[0].id, other.id);
        assert_eq!(db.get(&event.id)?.unwrap(), event);
        db.history(true)?;
        assert!(db.get(&other.id)?.is_none());
        Ok(())
    }
}

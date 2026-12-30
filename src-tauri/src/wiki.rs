use crate::articles::{article_body, article_date, join, lead, profession, vital, wikitext};
use crate::locale::tr;
use crate::{
    explore::Data,
    native_explore::{Action, Output},
    store::Store,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use cpui::{Bitmap, FontKind, Ui};
use genealogy_core::model::{Entity, Kind};

fn parent_intro(given: &str, sex: &str) -> String {
    let key = match sex {
        "F" => "{} è figlia di",
        "M" => "{} è figlio di",
        _ => "Per {} risultano come genitori",
    };
    tr(key).replace("{}", given) + " "
}

fn narrative(ui: &mut Ui<'_>, data: &Data, p: &Entity) -> Option<String> {
    let parents = data.parents.get(&p.id);
    let residents = data.owned(&p.id).filter(|e| {
        e.kind == Kind::Event && e.data.event_type == "RESI" && !data.place(e).is_empty()
    });
    let mut residents = residents.collect::<Vec<_>>();
    residents.sort_by_key(|e| genealogy_core::date::ordering_key(&e.data.date));
    if parents.is_none() && residents.is_empty() {
        return None;
    }
    let given = p
        .data
        .names
        .first()
        .map(|n| n.given.as_str())
        .filter(|g| !g.is_empty())
        .unwrap_or(&p.title);
    ui.rich_text(|t| {
        if let Some(parents) = parents {
            t.text(parent_intro(given, &p.data.sex));
            for (i, id) in parents.iter().enumerate() {
                if i > 0 {
                    if i + 1 == parents.len() {
                        t.text(format!(" {} ", tr("e")));
                    } else {
                        t.text(", ");
                    }
                }
                t.link(data.name(id), id.clone());
            }
            t.text(". ");
        }
        for e in residents {
            let when = article_date(&e.data.date);
            let when = if when.is_empty() {
                String::new()
            } else {
                format!(" ({when})")
            };
            let city = data.place(e).split(',').next().unwrap_or_default();
            t.text(format!(
                "{}{when}. ",
                tr("La residenza è documentata a {}").replace("{}", city)
            ));
        }
    })
    .text_size(16.)
    .line_height(24.)
    .w_fill()
    .selectable()
    .clicked_key()
}

fn heading(ui: &mut Ui<'_>, text: &str) {
    ui.text(text)
        .font(FontKind::Custom(0))
        .text_size(23.)
        .w_fill();
    ui.separator();
}

// Only unique local person names are links. No remote lookup or HTML execution.
fn paragraph(ui: &mut Ui<'_>, data: &Data, line: &str) -> Option<String> {
    ui.rich_text(|t| {
        let mut tail = line;
        while !tail.is_empty() {
            let Some((pos, marker)) = ["[[", "'''''", "'''", "''"]
                .into_iter()
                .filter_map(|m| tail.find(m).map(|pos| (pos, m)))
                .min_by_key(|(i, _)| *i)
            else {
                t.text(tail);
                break;
            };
            t.text(&tail[..pos]);
            let close = if marker == "[[" { "]]" } else { marker };
            let Some((part, rest)) = tail[pos + marker.len()..].split_once(close) else {
                t.text(&tail[pos..]);
                break;
            };
            match marker {
                "[[" => {
                    let (name, label) = part.split_once('|').unwrap_or((part, part));
                    let mut matches = data
                        .rows(Kind::Person)
                        .filter(|p| p.title.eq_ignore_ascii_case(name.trim()));
                    if let (Some(p), None) = (matches.next(), matches.next()) {
                        t.link(label, p.id.clone());
                    } else {
                        t.text(label);
                    }
                }
                "'''''" => {
                    t.bold(part).italic();
                }
                "''" => {
                    t.italic(part);
                }
                _ => {
                    t.bold(part);
                }
            }
            tail = rest;
        }
    })
    .text_size(16.)
    .line_height(24.)
    .w_fill()
    .selectable()
    .clicked_key()
}

#[derive(Default)]
pub struct Wiki {
    assistant: crate::assistant::Assistant,
    raw: bool,
    book: crate::book::Book,
    draft: Option<Entity>,
    portrait: Option<Bitmap>,
    loaded: String,
}
impl Wiki {
    pub fn invalidate(&mut self) {
        self.loaded.clear();
        self.book.reset();
    }
    pub fn show(
        &mut self,
        ui: &mut Ui<'_>,
        data: &Data,
        root: &mut String,
        store: Option<&Store>,
        book: bool,
    ) -> Option<Action> {
        let mut action = None;
        let mut follow = None;
        if book {
            let (page, output) = self.book.controls(ui, data, root, store);
            if !page {
                return output;
            }
            action = output;
        } else {
            let people = data
                .rows(Kind::Person)
                .map(|p| (p.id.clone(), p.title.as_str()))
                .collect::<Vec<_>>();
            if people.is_empty() {
                ui.heading(tr("Aggiungi una persona per iniziare la Wiki"));
                return None;
            }
            ui.row().w_fill().gap(8).children(|ui| {
                ui.heading("AdelasiaWiki");
                ui.select(root, &people).w(222);
                ui.spacer();
                if let Some(person) = data.get(root) {
                    if ui.button(tr("Mostra nell’albero")).small().clicked() {
                        action = Some(Action::Open(root.clone()));
                    }
                    if ui.button(tr("Esporta Bio")).small().clicked() {
                        action = Some(Action::Save(Output {
                            stem: "Biografia",
                            extension: "txt",
                            bytes: wikitext(data, person).into_bytes(),
                        }));
                    }
                    if ui
                        .button(tr("Modifica voce"))
                        .primary()
                        .small()
                        .disabled(store.is_none())
                        .clicked()
                    {
                        self.assistant.reset(data, person);
                        self.raw = false;
                        self.draft = Some(person.clone());
                        ui.open_dialog("wiki-editor");
                    }
                }
            });
        }
        let p = data.get(root)?;
        if self.loaded != *root {
            self.loaded.clone_from(root);
            self.portrait = store
                .and_then(|s| s.person_portrait(root).ok().flatten())
                .and_then(|url| {
                    STANDARD
                        .decode(url.strip_prefix("data:image/png;base64,")?)
                        .ok()
                })
                .and_then(|bytes| Bitmap::from_png(&bytes).ok());
        }
        let card = ui.theme().background;
        ui.key(&p.id, |ui| {
            ui.scroll().fill().gap(10).p(20).children(|ui| {
                ui.text(&p.title)
                    .font(FontKind::Custom(0))
                    .text_size(37.)
                    .w_fill();
                ui.separator();
                ui.text(tr("Da Adelasia, l’enciclopedia di famiglia."))
                    .muted();
                ui.row().w_fill().items_start().gap(28).children(|ui| {
                    ui.column().w_fill().gap(13).children(|ui| {
                        ui.rich_text::<String>(|t| {
                            t.bold(&p.title);
                            t.text(lead(data, p));
                        })
                        .text_size(17.)
                        .line_height(26.)
                        .w_fill()
                        .selectable();
                        let body = article_body(data, p, &p.data.wiki_body);
                        if !body.starts_with("==") {
                            heading(ui, tr("Biografia"));
                        }
                        if body.is_empty() {
                            follow = narrative(ui, data, p);
                        }
                        for line in body.lines().filter(|l| !l.is_empty()) {
                            if line.starts_with("==") && line.ends_with("==") {
                                heading(ui, line.trim_matches('=').trim());
                            } else if let Some(id) = paragraph(ui, data, line) {
                                follow = Some(id);
                            }
                        }
                        let mut facts = data
                            .owned(&p.id)
                            .filter(|event| {
                                event.kind == Kind::Event
                                    && !crate::articles::in_lead(data, p, event)
                                    && (event.data.event_type != "RESI"
                                        || data.place(event).is_empty())
                            })
                            .collect::<Vec<_>>();
                        facts.sort_by_key(|e| genealogy_core::date::ordering_key(&e.data.date));
                        if facts.is_empty()
                            && body.is_empty()
                            && !data.parents.contains_key(&p.id)
                            && data.event(&p.id, "RESI").is_none()
                        {
                            ui.text(if store.is_some() {
                                tr("Usa «Modifica voce» per scrivere la storia di questa persona.")
                            } else {
                                tr("Salva l’esempio per aggiungere la tua biografia.")
                            })
                            .muted()
                            .w_fill();
                        }
                        if !facts.is_empty() {
                            if !body.is_empty() {
                                heading(ui, tr("Cronologia"));
                            }
                            for e in facts {
                                ui.text(join(
                                    &[
                                        &article_date(&e.data.date),
                                        &crate::articles::event_label(e),
                                        data.place(e),
                                    ],
                                    " · ",
                                ))
                                .text_size(15.)
                                .w_fill();
                            }
                        }
                        let mut family = false;
                        for (label, relatives) in [
                            ("Genitori", &data.parents),
                            ("Partner", &data.partners),
                            ("Figli", &data.children),
                        ] {
                            if let Some(ids) = relatives.get(&p.id) {
                                if !family {
                                    heading(ui, tr("Famiglia"));
                                    family = true;
                                }
                                let selected = ui
                                    .rich_text(|t| {
                                        t.bold(format!("{}  ", tr(label)));
                                        for (i, id) in ids.iter().enumerate() {
                                            if i > 0 {
                                                t.text(", ");
                                            }
                                            t.link(data.name(id), id.clone());
                                        }
                                    })
                                    .text_size(16.)
                                    .line_height(23.)
                                    .w_fill()
                                    .clicked_key();
                                follow = selected.or(follow.take());
                            }
                        }
                        for (i, d) in crate::articles::documents(data, p).iter().enumerate() {
                            if i == 0 {
                                heading(ui, tr("Fonti e documenti"))
                            }
                            let label = crate::articles::document_name(data, d);
                            if ui
                                .key(&d.id, |ui| {
                                    ui.rich_text(|t| {
                                        t.link(format!("[{}] {label}", i + 1), true);
                                    })
                                    .w_fill()
                                    .text_size(15.)
                                    .clicked_key()
                                })
                                .is_some()
                            {
                                action = Some(Action::Open(d.id.clone()));
                            }
                        }
                    });
                    ui.column()
                        .w(218)
                        .gap(8)
                        .p(12)
                        .bg(card)
                        .bordered()
                        .children(|ui| {
                            if let Some(image) = &self.portrait {
                                let (w, h) = image.size();
                                ui.image(image).size(192., 192. * h as f32 / w as f32);
                            }
                            ui.text(&p.title).font_bold().w_fill();
                            let birth = vital(data, data.event(root, "BIRT"));
                            let death = vital(data, data.event(root, "DEAT"));
                            for (label, value) in [
                                ("Nascita", birth.as_str()),
                                ("Morte", death.as_str()),
                                ("Professione", profession(data, p)),
                                ("Nazionalità", &p.data.wiki_nationality),
                            ] {
                                if !value.is_empty() {
                                    ui.separator();
                                    ui.text(tr(label)).text_sm().muted();
                                    ui.text(value).w_fill();
                                }
                            }
                        });
                });
            })
        });
        if let Some(id) = follow {
            *root = id;
        }
        if let Some(draft) = &mut self.draft {
            self.assistant.poll(data, draft);
            let sheet = ui.sheet("wiki-editor").title(tr("Modifica voce")).size(545);
            sheet.children(|ui| {
                if self.assistant.open {self.assistant.show(ui,data,draft); return;}
                ui.heading(&draft.title);
                let help = "L’incipit segue la scheda anagrafica. Scrivi attività e nazionalità nella forma da leggere nella voce.";
                ui.text(tr(help)).muted().w_fill();
                ui.row().w_fill().gap(8).children(|ui|{
                    ui.text_input(&mut draft.data.wiki_activity).placeholder(tr("Attività · es. pittrice")).w_fill();
                    ui.text_input(&mut draft.data.wiki_nationality).placeholder(tr("Nazionalità · es. italiana")).w_fill();
                });
                ui.text(format!("{}{}",draft.title,lead(data,draft))).w_fill();
                ui.separator();
                let busy=self.assistant.busy();
                ui.row().gap(8).w_fill().children(|ui|{
                    if ui.button(tr("Editor visuale")).primary().disabled(busy).clicked(){self.assistant.edit(ui,draft);}
                    if ui.button(tr("Assistente")).disabled(busy).clicked(){self.assistant.prepare(data,draft);self.assistant.open=true;}
                    ui.spacer();
                    ui.checkbox(&mut self.raw,tr("Wikitesto"));
                });
                if !self.assistant.message().is_empty(){ui.text(self.assistant.message()).w_fill();}
                if self.raw{
                    ui.text(format!("== {} ==    [[{}]]    '''B'''    ''I''", tr("Titolo"),tr("Nome completo"))).text_sm().muted().w_fill();
                    ui.textarea(&mut draft.data.wiki_body).w_fill().h_fill();
                }else{
                    ui.scroll().fill().gap(8).children(|ui|{
                        let body = article_body(data,draft,&draft.data.wiki_body);
                        if !body.starts_with("=="){heading(ui,tr("Biografia"));}
                        for line in body.lines().filter(|l| !l.is_empty()){
                            if line.starts_with("==")&&line.ends_with("=="){heading(ui,line.trim_matches('=').trim());}
                            else{paragraph(ui,data,line);}
                        }
                    });
                }
                ui.row().w_fill().gap(8).children(|ui|{
                    ui.spacer();
                    if ui.button(tr("Annulla")).clicked(){ui.close_dialog("wiki-editor");}
                    if ui.button(tr("Salva voce")).disabled(busy).primary().clicked(){ action=Some(Action::SaveWiki(Box::new(draft.clone()))); }
                });
            });
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Result;
    use genealogy_core::{gedcom::Version, model::Name};
    #[test]
    fn article_switches_languages_without_rewriting_personal_text() {
        let dates = [
            "18 aprile 2003",
            "18 April 2003",
            "18 avril 2003",
            "18 kwietnia 2003",
            "18 апреля 2003",
            "18. April 2003",
            "18 de abril de 2003",
            "18 de abril de 2003",
        ];
        for (language, date) in dates.iter().enumerate() {
            crate::locale::set(language);
            assert_eq!(article_date("18 APR 2003"), *date);
            if language != 0 {
                for sex in ["F", "M", ""] {
                    assert!(!parent_intro("Martina", sex).contains("figli"));
                }
            }
        }
        crate::locale::set(1);
        assert_eq!(
            format!("{}Umberto {} Lucia.", parent_intro("Martina", "F"), tr("e")),
            "Martina is the daughter of Umberto and Lucia."
        );
        assert_eq!(article_date("BET 1900 AND 1902"), "between 1900 and 1902");
        assert_eq!(article_date("ABT APR 2003"), "about April 2003");
        crate::locale::set(0);
    }

    #[test]
    fn article_tracks_person_and_roundtrips_with_gedcom() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut db = Store::create(&dir.path().join("a.oftree"))?;
        let mut p = Entity::new("", Kind::Person, "");
        p.data.names.push(Name {
            given: "Ada".into(),
            surname: "Verdi".into(),
            ..Default::default()
        });
        p.data.sex = "F".into();
        p.data.wiki_body = "Testo personale.\n== Studi ==\nA Milano.".into();
        p.data.wiki_activity = "artista".into();
        p.data.wiki_nationality = "italiana".into();
        let mut p = db.save(p)?;
        let mut dates = db.vital_dates(&p.id)?;
        dates.birth.value = "14/3/1879".into();
        dates.death.value = "1955".into();
        p = db.save_person(p, &dates, None)?;
        let data = Data::new(db.explore_records()?);
        assert_eq!(
            lead(&data, &p),
            " (14 marzo 1879 – 1955) è stata un’artista italiana."
        );
        crate::locale::set(1);
        assert!(lead(&data, &p).contains("14 March 1879"));
        assert!(crate::articles::local(&data, &p).is_empty());
        assert!(wikitext(&data, &p).contains("Testo personale."));
        assert!(wikitext(&data, &p).contains("|GiornoMeseNascita = 14 marzo"));
        crate::locale::set(0);
        let path = dir.path().join("out.ged");
        db.export(&path, Version::V7, "Adelasia")?;
        let mut db = Store::create(&dir.path().join("b.oftree"))?;
        db.import_bytes(&std::fs::read(path)?)?;
        let data = Data::new(db.explore_records()?);
        let other = data.rows(Kind::Person).next().unwrap();
        assert_eq!(other.data.wiki_body, p.data.wiki_body);
        assert_eq!(other.data.wiki_activity, p.data.wiki_activity);
        assert_eq!(other.data.wiki_nationality, p.data.wiki_nationality);
        Ok(())
    }
}

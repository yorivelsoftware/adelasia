use crate::{
    explore::Data,
    locale::tr,
    native_explore::{Action, Output},
    store::Store,
};
use cpui::{Bitmap, Color, Ui};
use genealogy_core::model::Kind;

#[derive(Default)]
pub struct Book {
    crest: Option<Bitmap>,
    default_title: String,
    title: String,
    ids: Vec<String>,
    index: bool,
    query: String,
}
impl Book {
    pub fn reset(&mut self) {
        self.ids.clear();
        self.query.clear();
        self.index = true;
    }
    pub fn controls(
        &mut self,
        ui: &mut Ui<'_>,
        data: &Data,
        root: &mut String,
        store: Option<&Store>,
    ) -> (bool, Option<Action>) {
        let mut action = None;
        let default_title = tr("Enciclopedia di famiglia");
        if self.default_title != default_title {
            if self.title == self.default_title {
                self.title = default_title.into();
            }
            self.default_title = default_title.into();
        }
        if self.ids.is_empty() {
            let mut generate = false;
            let count = data.rows(Kind::Person).count();
            ui.row().fill().items_center().p(38).gap(40).children(|ui|{
                ui.row().w(267).h(355).bg(Color::hex(0x143959)).rounded(10).children(|ui|{
                    ui.column().w(15).h_fill().rounded(6).bg(Color::hex(0x0d2b47)).children(|_|{});
                    let gold=Color::hex(0xfde5ac);
                    ui.column().fill().items_center().p(20).gap(18).children(|ui|{
                        ui.text("A D E L A S I A").text_color(gold).text_sm();
                        ui.spacer();
                        if self.crest.is_none(){self.crest=Bitmap::from_png(include_bytes!("../icons/icon.png")).ok();}
                        if let Some(crest)=&self.crest{ui.image(crest).size(73,73);}
                        ui.text(&self.title).text_color(gold).font(cpui::FontKind::Custom(0)).text_size(23.).w_fill();
                        ui.spacer();
                        ui.text("Yorivel Software").text_color(gold).text_sm();
                    });
                });
                ui.column().w_fill().gap(13).children(|ui|{
                    ui.heading(tr("Libro di famiglia"));
                    ui.text(format!("{} · {count}",tr("Persone"))).muted();
                    ui.text_input(&mut self.title).placeholder(tr("Titolo")).w_fill();
                    ui.text(tr("Il libro include tutte le persone, anche viventi, le biografie e le fonti.")).w_fill();
                    generate=ui.button(tr("Genera libro")).primary().disabled(count==0||self.title.trim().is_empty()).clicked();
                });
            });
            if generate {
                self.ids = crate::articles::order(data);
                self.index = true;
            }
            return (false, None);
        }
        let pos = self.ids.iter().position(|id| id == root).unwrap_or(0);
        ui.row().w_fill().gap(8).children(|ui| {
            if ui.button(tr("Indice")).small().clicked() {
                self.index = true;
            }
            if ui.button("‹").disabled(self.index || pos == 0).clicked() {
                *root = self.ids[pos - 1].clone();
            }
            ui.text(format!(
                "{} / {}",
                if self.index { 0 } else { pos + 1 },
                self.ids.len()
            ));
            if ui
                .button("›")
                .disabled(!self.index && pos + 1 == self.ids.len())
                .clicked()
            {
                *root = self.ids[if self.index { 0 } else { pos + 1 }].clone();
                self.index = false;
            }
            ui.spacer();
            if ui.button(tr("Esporta HTML")).small().clicked() {
                action = Some(Action::Save(Output {
                    stem: "AdelasiaWiki",
                    extension: "html",
                    bytes: crate::articles::html(&self.title, &self.ids, data, store).into_bytes(),
                }));
            }
            if ui.button(tr("Nuovo libro")).small().clicked() {
                self.reset();
            }
        });
        if self.index {
            ui.text(&self.title)
                .font(cpui::FontKind::Custom(0))
                .text_size(33.)
                .w_fill();
            ui.text("AdelasiaWiki   ·   Yorivel Software").muted();
            ui.separator();
            ui.text_input(&mut self.query)
                .placeholder(tr("Cerca persona"))
                .w_fill();
            let q = self.query.to_lowercase();
            let rows = self
                .ids
                .iter()
                .enumerate()
                .filter(|(_, id)| data.name(id).to_lowercase().contains(&q))
                .collect::<Vec<_>>();
            ui.list(rows.len()).row_height(38).fill().show(|ui, index| {
                let (n, id) = rows[index];
                ui.row().gap(12).w_fill().children(|ui| {
                    ui.text(format!("{:03}", n + 1)).muted().w(48);
                    if ui.button(data.name(id)).ghost().w_fill().clicked() {
                        root.clone_from(id);
                        self.index = false;
                    }
                    if let Some(event) = data.event(id, "BIRT") {
                        ui.text(&event.data.date).muted();
                    }
                });
            });
            return (false, action);
        }
        (true, action)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::articles::{documents, inline_html};
    #[test]
    fn book_links_sources_and_escapes_text() {
        let data = Data::new(crate::explore::sample().unwrap());
        let ada = data
            .rows(Kind::Person)
            .find(|p| p.title == "Ada Valdieri")
            .unwrap();
        assert!(documents(&data, ada).iter().any(|d| d.kind == Kind::Source));
        let book = Book {
            ids: vec![ada.id.clone()],
            title: "<script>".into(),
            ..Default::default()
        };
        let html = crate::articles::html(&book.title, &book.ids, &data, None);
        let names = std::collections::HashMap::from([
            ("ada valdieri".into(), Some(0)),
            ("elio".into(), None),
        ]);
        assert_eq!(
            inline_html("'''Da''' [[Ada Valdieri|<Ada>]] e [[Elio]]", &names),
            "<b>Da</b> <a href=\"#p0\">&lt;Ada&gt;</a> e Elio"
        );
        assert!(
            html.contains("Quaderno Valdieri")
                && html.contains("&lt;script&gt;")
                && html.contains("#p0")
        );
    }
}

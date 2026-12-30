use super::*;
use crate::locale::{self, tr, LANGS};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Library {
    language: usize,
    recent: Vec<Recent>,
    #[serde(skip)]
    file: Option<PathBuf>,
    #[serde(skip)]
    pub source: Option<PathBuf>,
    #[serde(skip)]
    alphabetical: bool,
    #[serde(skip)]
    pub(super) beside_tree: bool,
    #[serde(skip)]
    path_input: String,
}
#[derive(Serialize, Deserialize)]
struct Recent {
    path: PathBuf,
    name: String,
    people: i64,
    families: i64,
}

impl Library {
    pub fn load() -> Self {
        let Some(home) = std::env::var_os("HOME") else {
            return Self::default();
        };
        let path = PathBuf::from(home).join("Library/Application Support/Adelasia/library.json");
        let mut library: Self = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        library.file = Some(path);
        library.language = library.language.min(7);
        locale::set(library.language);
        library
    }
    fn save(&self) -> Result<()> {
        if let Some(path) = &self.file {
            std::fs::create_dir_all(path.parent().unwrap())?;
            crate::store::write_atomic(path, &serde_json::to_vec(self)?)?;
        }
        Ok(())
    }
    pub fn remember(&mut self, summary: &Summary) -> Result<()> {
        self.recent.retain(|r| r.path != summary.path);
        self.recent.insert(
            0,
            Recent {
                path: summary.path.clone(),
                name: summary.name.clone(),
                people: summary.counts.get("person").copied().unwrap_or_default(),
                families: summary.counts.get("family").copied().unwrap_or_default(),
            },
        );
        self.recent.truncate(20);
        self.save()
    }
}
impl Desktop {
    pub(super) fn remember(&mut self) {
        if let Some(summary) = &self.summary {
            if let Err(e) = self.library.remember(summary) {
                self.notice = e.to_string();
            }
        }
    }
    pub(super) fn library_ui(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        let base = theme.background;
        let accent = theme.accent;
        let panel = base.mix(accent, if self.dark { 0.14 } else { 0.085 });
        let mut open = None;
        let mut forget = None;
        let mut show_sample = false;
        ui.row().fill().gap(1).children(|ui| {
            ui.column()
                .w(310)
                .h_fill()
                .p(26)
                .gap(11)
                .items_center()
                .bg(panel)
                .children(|ui| {
                    ui.image(&self.logo).size(128, 128);
                    ui.text("Adelasia")
                        .font(cpui::FontKind::Custom(0))
                        .text_size(37.);
                    ui.text(format!(
                        "Yorivel Software  ·  {}",
                        env!("CARGO_PKG_VERSION")
                    ))
                    .text_sm()
                    .muted();
                    ui.spacer();
                    for (title, action, icon) in [
                        ("Nuovo albero", FileAction::Create, IconName::FolderPlus),
                        ("Apri albero", FileAction::Open, IconName::Folder),
                        ("Importa GEDCOM", FileAction::Convert, IconName::Files),
                    ] {
                        let button = ui.button(tr(title)).icon(icon).w_fill();
                        if if matches!(action, FileAction::Create) {
                            button.primary().clicked()
                        } else {
                            button.clicked()
                        } {
                            self.file_dialog(ui, action);
                        }
                    }
                    if ui.button(tr("Apri da percorso…")).w_fill().clicked() {
                        self.library.path_input.clear();
                        ui.open_dialog("path");
                    }
                    if self.store.is_some() && ui.button(tr("Esporta GEDCOM")).w_fill().clicked() {
                        ui.open_dialog("export");
                    }
                    if ui
                        .button(tr("Informazioni"))
                        .icon(IconName::Info)
                        .w_fill()
                        .clicked()
                    {
                        ui.open_dialog("about");
                    }
                    ui.spacer();
                    ui.text(tr("Lingua")).text_sm().muted();
                    if ui
                        .select(&mut self.library.language, LANGS)
                        .w_fill()
                        .changed()
                    {
                        locale::set(self.library.language);
                        self.visual.language_changed();
                        let result = self.library.save();
                        self.result(result);
                    }
                    if ui.button(tr("Esci")).ghost().w_fill().clicked() {
                        ui.quit();
                    }
                });
            ui.column().fill().p(36).gap(17).bg(base).children(|ui| {
                ui.row().w_fill().gap(10).children(|ui| {
                    ui.text(tr("I miei alberi")).text_size(26.).font_semibold();
                    ui.spacer();
                    ui.select(
                        &mut self.library.alphabetical,
                        &[(false, tr("Recenti")), (true, "A–Z")],
                    )
                    .w(145);
                });
                ui.separator();
                if !self.error.is_empty() {
                    ui.text(&self.error).w_fill();
                }
                if !self.notice.is_empty() {
                    ui.row().w_fill().gap(8).children(|ui| {
                        ui.text(&self.notice).w_fill().muted();
                        if ui.button(tr("Chiudi")).small().clicked() {
                            self.notice.clear();
                        }
                    });
                }
                if self.store.is_some() && ui.button(tr("Torna all’albero")).primary().clicked() {
                    self.home = false;
                }
                let empty = self.library.recent.is_empty();
                let cards = ui.scroll().gap(12);
                (if empty {
                    cards.w_fill().h(108)
                } else {
                    cards.fill()
                })
                .children(|ui| {
                    let mut recent = self.library.recent.iter().collect::<Vec<_>>();
                    if self.library.alphabetical {
                        recent.sort_by_key(|r| r.name.to_lowercase());
                    }
                    for entry in recent {
                        ui.key(&entry.path, |ui| {
                            ui.row()
                                .w_fill()
                                .gap(16)
                                .p(14)
                                .rounded(13)
                                .bg(panel)
                                .bordered()
                                .children(|ui| {
                                    ui.icon(IconName::ListTree).size(34).text_color(accent);
                                    ui.column().w_fill().gap(6).children(|ui| {
                                        if ui.button(&entry.name).w_fill().clicked() {
                                            open = Some(entry.path.clone());
                                        }
                                        ui.text(format!(
                                            "{} {}   ·   {} {}",
                                            entry.people,
                                            tr("Persone"),
                                            entry.families,
                                            tr("Famiglie")
                                        ))
                                        .text_sm();
                                        ui.text(entry.path.display())
                                            .text_sm()
                                            .muted()
                                            .truncate()
                                            .w_fill();
                                    });
                                    if ui
                                        .button("×")
                                        .ghost()
                                        .tooltip(tr("Rimuovi dai recenti"))
                                        .clicked()
                                    {
                                        forget = Some(entry.path.clone())
                                    }
                                });
                        });
                    }
                    ui.row()
                        .w_fill()
                        .gap(16)
                        .p(16)
                        .rounded(14)
                        .bordered()
                        .children(|ui| {
                            ui.image(&self.logo).size(68, 68);
                            ui.column().w_fill().gap(6).children(|ui| {
                                ui.text(tr("Famiglia Valdieri"))
                                    .text_size(18.)
                                    .font_semibold();
                                ui.text(format!("19 {}  ·  7 {}", tr("Persone"), tr("Famiglie")))
                                    .muted();
                            });
                            show_sample = ui.button(tr("Apri esempio")).clicked();
                        });
                });
                if empty {
                    ui.custom_area(WATERMARK, cpui::Sizing::FILL, cpui::Sizing::FILL);
                }
                ui.text(tr("Gli alberi e gli allegati restano sul Mac."))
                    .text_sm()
                    .muted();
            });
        });
        ui.dialog("path")
            .title(tr("Apri da percorso…"))
            .children(|ui| {
                ui.text(tr(
                    "Apri un albero o converti un GEDCOM nella stessa cartella.",
                ))
                .w_fill();
                ui.text_input(&mut self.library.path_input)
                    .placeholder("/…/Adelasia.oftree  ·  /…/Adelasia.ged")
                    .w_fill();
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.spacer();
                    if ui.button(tr("Annulla")).clicked() {
                        ui.close_dialog("path");
                    }
                    if ui
                        .button(tr("Apri"))
                        .primary()
                        .disabled(self.library.path_input.trim().is_empty())
                        .clicked()
                    {
                        let path = PathBuf::from(self.library.path_input.trim().trim_matches('"'));
                        ui.close_dialog("path");
                        let result = self.open_by_path(&path);
                        self.result(result);
                    }
                });
            });
        if let Some(path) = forget {
            self.library.recent.retain(|r| r.path != path);
            let result = self.library.save();
            self.result(result);
        }
        if let Some(path) = open {
            if self.summary.as_ref().is_some_and(|s| s.path == path) {
                self.home = false;
            } else {
                let result = self.handle_file(FileAction::Open, &path);
                self.result(result);
            }
        }
        if show_sample {
            let result = self.replace(None);
            self.result(result);
            self.home = false;
        }
    }
    pub(super) fn open_by_path(&mut self, path: &Path) -> Result<()> {
        let path = path.canonicalize()?;
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("oftree"))
        {
            return self.handle_file(FileAction::Open, &path);
        }
        self.handle_file(FileAction::Convert, &path)?;
        let mut dest = path.with_extension("oftree");
        let mut n = 2;
        while dest.try_exists()? {
            let mut stem = path.file_stem().unwrap_or_default().to_owned();
            stem.push(format!(" ({n}).oftree"));
            dest = path.with_file_name(stem);
            n += 1;
        }
        self.convert(&dest)
    }

    pub(super) fn export_beside_tree(&mut self, version: Version) -> Result<PathBuf> {
        let path = &self.summary.as_ref().ok_or("Apri prima un albero")?.path;
        // A private, new directory also isolates the GEDCOM media sidecar.
        let folder = tempfile::Builder::new()
            .prefix("Adelasia-GEDCOM-")
            .tempdir_in(path.parent().ok_or("Cartella non disponibile")?)?;
        let file = folder
            .path()
            .join(path.with_extension("ged").file_name().ok_or("GEDCOM")?);
        self.handle_file(FileAction::Export(version), &file)?;
        let _ = folder.keep();
        self.notice = format!("{} · {}", self.notice, file.display());
        Ok(file)
    }

    pub(super) fn convert(&mut self, path: &Path) -> Result<()> {
        let source = self.library.source.take().ok_or("GEDCOM")?;
        let (tree, report) = Store::convert(&source, path)?;
        self.replace(Some(tree))?;
        self.notice = format!(
            "GEDCOM · {} {} · {} {}  {}",
            report.people,
            tr("Persone"),
            report.families,
            tr("Famiglie"),
            report.warnings.join(" · ")
        );
        Ok(())
    }
}

pub(super) const WATERMARK: u32 = 27;

// Draw the library watermark at the window's native resolution.
pub(super) fn watermark(frame: &mut Frame<'_>, rect: Rect, dark: bool) {
    use cpui::{FillRule, Path};
    let size = rect.h.min(rect.w * 0.86);
    if size < 100. {
        return;
    }
    let x = rect.right() - size * 0.46;
    let y = rect.bottom() - size * 0.49;
    let ink = if dark {
        Color::hex(0xe4f0ff).alpha(0.055)
    } else {
        Color::hex(0x48677f).alpha(0.058)
    };
    let mut tree = Path::new();
    tree.move_to(x - size * 0.081, rect.bottom());
    tree.cubic_to(
        x - size * 0.026,
        y + size * 0.39,
        x - size * 0.041,
        y + size * 0.12,
        x - size * 0.22,
        y + size * 0.04,
    );
    tree.quad_to(
        x - size * 0.092,
        y + size * 0.069,
        x - size * 0.021,
        y + size * 0.18,
    );
    tree.quad_to(x - size * 0.015, y + size * 0.09, x, y - size * 0.14);
    tree.quad_to(
        x + size * 0.024,
        y + size * 0.065,
        x + size * 0.021,
        y + size * 0.18,
    );
    tree.quad_to(
        x + size * 0.09,
        y + size * 0.07,
        x + size * 0.22,
        y + size * 0.04,
    );
    tree.cubic_to(
        x + size * 0.041,
        y + size * 0.12,
        x + size * 0.026,
        y + size * 0.39,
        x + size * 0.081,
        rect.bottom(),
    );
    tree.close();
    for (radius, count, spread) in [(0.14, 7, 1.67), (0.255, 13, 1.95), (0.387, 19, 2.13)] {
        for i in 0..count {
            let a = (2. * i as f32 / (count - 1) as f32 - 1.) * spread;
            if i == count / 2 && radius < 0.2 {
                continue;
            }
            let dx = a.sin();
            let dy = -a.cos();
            let cx = x + size * radius * dx;
            let cy = y + size * radius * dy;
            let h = size * (0.039 + radius * 0.061);
            let w = h * 0.87;
            tree.move_to(cx - h * dx, cy - h * dy);
            tree.quad_to(cx - w * dy, cy + w * dx, cx + h * dx, cy + h * dy);
            tree.quad_to(cx + w * dy, cy - w * dx, cx - h * dx, cy - h * dy);
            tree.close();
        }
    }
    frame.fill_path(&tree, FillRule::NonZero, ink, rect);
}

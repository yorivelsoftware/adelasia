use crate::locale::tr;
#[path = "library.rs"]
mod library;
use crate::{
    explore,
    family_graph::{self, NATIVE_SAMPLE},
    native_editor::{title, Draft, RelativeDraft},
    native_explore::{self, Action as ExploreAction, Output, Section, Workspace},
    native_tree::{Angle, TreeScene},
    person_edit::{display_date, Relative},
    store::{List, Query, Result, Store, Summary},
};
use cpui::{
    App, Bitmap, Color, FileDialog, FileDialogOutcome, Frame, IconName, Options, Rect, Theme, Ui,
};
use genealogy_core::{
    gedcom::Version,
    model::{Entity, Kind, Member, Relationship, Role},
};
use std::path::Path;

const ENTIRE_TREE: usize = usize::MAX - 1;
const PAGE: u32 = 80;
const LIGHT_ACCENT: u32 = 0x3c6399;
const SECTIONS: &[(Kind, &str)] = &[
    (Kind::Person, "Persone"),
    (Kind::Family, "Famiglie"),
    (Kind::Place, "Luoghi"),
    (Kind::Event, "Eventi"),
    (Kind::Source, "Fonti"),
    (Kind::Citation, "Citazioni"),
    (Kind::Repository, "Archivi"),
    (Kind::Media, "Media"),
    (Kind::Note, "Note"),
    (Kind::Task, "Attività"),
];
const NAME_SORT: &[(&str, &str)] = &[("asc", "A–Z"), ("desc", "Z–A")];
const EVENT_SORT: &[(&str, &str)] = &[("asc", "A–Z"), ("desc", "Z–A"), ("date", "Data")];
const FILTERS: &[(&str, &str)] = &[
    ("all", "Tutti"),
    ("linked", "Con collegamenti"),
    ("unlinked", "Senza collegamenti"),
];
const PERSON_FILTERS: &[(&str, &str)] = &[
    ("all", "Tutti"),
    ("living", "Viventi"),
    ("other", "Altre persone"),
    ("linked", "Con collegamenti"),
    ("unlinked", "Senza collegamenti"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Tree,
    Records(Kind),
    Visual(Section),
}

#[derive(Clone, Copy)]
enum FileAction {
    Convert,
    ConvertTo,
    Create,
    SaveSample,
    Open,
    Import,
    ImportFamilySearch,
    Export(Version),
    Attach,
    Portrait,
    OpenPhoto,
    OpenModel(bool),
    SaveVisual,
    SaveAttachment,
}

enum Editor {
    Record(Box<Draft>),
    Relative(Box<RelativeDraft>),
}

#[derive(Clone, Copy)]
enum PersonAction {
    Fold(bool),
    Wiki,
    Edit,
    Center,
    Portrait,
    Add(Relative),
    SaveSample,
}

fn native_fonts() -> cpui::FontSet {
    let mut fonts = cpui::FontSet::default();
    fonts.add(cpui::FontStack::proportional(vec![cpui::FontSpec::Name(
        "Georgia".into(),
    )]));
    fonts
}

pub fn run() -> Result<()> {
    let light = Theme {
        accent: Color::hex(LIGHT_ACCENT),
        ..Theme::light()
    };
    let dark = Theme {
        accent: Color::hex(0x80b9c9),
        ..Theme::dark()
    };
    let mut app = Desktop::new()?;
    app.home = true;
    app.library = library::Library::load();
    let options = Options::new("Adelasia")
        .fonts(native_fonts())
        .size(1440, 900)
        .min_size(960, 610)
        .icon(app.logo.clone())
        .themes(light, dark);
    if let Some(path) = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("oftree"))
        })
    {
        if let Err(error) = app.handle_file(FileAction::Open, &path) {
            app.error = error.to_string();
        }
    }
    cpui::run(options, app)?;
    Ok(())
}

pub struct Desktop {
    home: bool,
    library: library::Library,
    store: Option<Store>,
    summary: Option<Summary>,
    view: View,
    tree: Option<TreeScene>,
    folds: family_graph::Folds,
    focus: String,
    angle: Angle,
    generations: usize,
    selected: Option<Entity>,
    related: Vec<Entity>,
    selected_parents: Vec<Entity>,
    record_page: List,
    query: String,
    sort: &'static str,
    filter: &'static str,
    offset: u32,
    visual: Workspace,
    visual_output: Option<Output>,
    map_suspended: bool,
    editor: Option<Editor>,
    context_person: Option<Entity>,
    show_inspector: bool,
    pending: Option<FileAction>,
    notice: String,
    error: String,
    logo: Bitmap,
    dark: bool,
}

impl Desktop {
    pub fn new() -> Result<Self> {
        let tree = family_graph::native_sample("")?.map(TreeScene::new);
        let selected = tree
            .as_ref()
            .and_then(|tree| {
                tree.graph
                    .people
                    .iter()
                    .find(|p| p.id == tree.graph.focus_id)
            })
            .cloned();
        let mut app = Self {
            home: false,
            library: Default::default(),
            store: None,
            summary: None,
            view: View::Tree,
            tree,
            selected,
            related: vec![],
            selected_parents: vec![],
            folds: Default::default(),
            focus: String::new(),
            angle: Angle::Raised,
            generations: usize::MAX,
            record_page: List {
                rows: vec![],
                total: 0,
            },
            query: String::new(),
            sort: "asc",
            filter: "all",
            offset: 0,
            visual: Workspace::default(),
            visual_output: None,
            map_suspended: false,
            editor: None,
            context_person: None,
            show_inspector: true,
            pending: None,
            notice: String::new(),
            error: String::new(),
            logo: Bitmap::from_png(include_bytes!("../icons/icon.png"))?,
            dark: false,
        };
        app.refresh_related()?;
        Ok(app)
    }

    fn result(&mut self, result: Result<()>) {
        self.error = result
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
    }

    fn select(&mut self, entity: Entity) -> Result<()> {
        self.selected = Some(entity);
        self.refresh_related()
    }

    fn refresh_related(&mut self) -> Result<()> {
        self.related = match (&self.selected, &self.store) {
            (Some(entity), Some(store)) => store.related(&entity.id)?,
            (Some(entity), None) => self
                .tree
                .as_ref()
                .map(|scene| {
                    scene
                        .graph
                        .sample_events
                        .iter()
                        .filter(|event| event.data.owner_id == entity.id)
                        .chain(scene.graph.families.iter().filter(|family| {
                            family
                                .data
                                .members
                                .iter()
                                .any(|member| member.person_id == entity.id)
                        }))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        self.selected_parents = match (&self.selected, &self.store) {
            (Some(person), Some(store)) if person.kind == Kind::Person => {
                store.parents(&person.id)?
            }
            (Some(person), None) if person.kind == Kind::Person => self
                .tree
                .as_ref()
                .map(|scene| {
                    let ids = self
                        .related
                        .iter()
                        .filter(|family| {
                            family.kind == Kind::Family
                                && family.data.members.iter().any(|member| {
                                    member.person_id == person.id && member.role == Role::Child
                                })
                        })
                        .flat_map(|family| &family.data.members)
                        .filter(|member| member.role == Role::Partner)
                        .map(|member| member.person_id.as_str())
                        .collect::<std::collections::BTreeSet<_>>();
                    scene
                        .graph
                        .people
                        .iter()
                        .filter(|parent| ids.contains(parent.id.as_str()))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        Ok(())
    }

    fn rebuild_tree(&mut self) -> Result<()> {
        let graph = if let Some(store) = &self.store {
            if self.generations == ENTIRE_TREE {
                store.entire_tree(&self.focus, 512)?
            } else {
                store.native_graph(&self.focus, self.generations)?
            }
        } else {
            family_graph::native_sample(&self.focus)?
        };
        self.tree = graph.map(|graph| {
            let mut graph = graph;
            graph.fold(&self.folds);
            let mut scene = TreeScene::new(graph);
            scene.folds = self.folds.clone();
            scene.angle = self.angle;
            if let Some(previous) = &self.tree {
                scene.keep_view_from(previous);
            }
            scene
        });
        if self.selected.is_none() {
            self.selected = self
                .tree
                .as_ref()
                .and_then(|scene| {
                    scene
                        .graph
                        .people
                        .iter()
                        .find(|person| person.id == scene.graph.focus_id)
                })
                .cloned();
        }
        self.refresh_related()
    }

    fn refresh_records(&mut self, kind: Kind) -> Result<()> {
        self.record_page = self.store.as_ref().ok_or("Apri prima un albero")?.list(
            kind,
            Query {
                search: self.query.clone(),
                limit: PAGE,
                offset: self.offset,
                sort: self.sort.to_owned(),
                filter: self.filter.to_owned(),
            },
        )?;
        if self.record_page.rows.is_empty() && self.offset > 0 {
            self.offset = 0;
            self.refresh_records(kind)?;
        }
        Ok(())
    }

    fn refresh_visual(&mut self) -> Result<()> {
        let data = if let Some(store) = &self.store {
            store.explore_records()?
        } else {
            explore::sample()?
        };
        let focus = self
            .selected
            .as_ref()
            .filter(|row| row.kind == Kind::Person)
            .map(|row| row.id.as_str())
            .or_else(|| self.tree.as_ref().map(|tree| tree.graph.focus_id.as_str()))
            .unwrap_or("");
        self.visual.replace_data(data, focus);
        Ok(())
    }

    fn visual_view(&mut self, ui: &mut Ui<'_>, section: Section) {
        let Some(action) = self.visual.show(ui, section, self.store.as_ref()) else {
            return;
        };
        let result = match action {
            ExploreAction::Merge(keep, remove) => self
                .writable()
                .and_then(|store| store.merge_people(&keep, &remove))
                .and_then(|main| {
                    if self.focus == remove {
                        self.focus = keep;
                    }
                    self.selected = Some(main);
                    self.visual.searches = self.store.as_ref().unwrap().explore_preferences()?;
                    self.refresh()
                }),
            ExploreAction::SaveWiki(person) => self
                .writable()
                .and_then(|store| store.save(*person))
                .and_then(|saved| {
                    ui.close_dialog("wiki-editor");
                    self.selected = Some(saved);
                    self.refresh()
                }),
            ExploreAction::Open(id) => self.open_explore_record(&id),
            ExploreAction::EditPlace(id) => {
                match self.store.as_ref().map(|store| store.get(&id)).transpose() {
                    Ok(Some(Some(place))) => {
                        self.start_edit(ui, place);
                        Ok(())
                    }
                    Ok(_) => Err("Luogo non disponibile.".into()),
                    Err(error) => Err(error),
                }
            }
            ExploreAction::Preferences => self
                .store
                .as_ref()
                .ok_or_else(|| "Apri prima un albero.".into())
                .and_then(|store| store.save_explore_preferences(&self.visual.searches)),
            ExploreAction::OpenModel(folder) => {
                self.file_dialog(ui, FileAction::OpenModel(folder));
                Ok(())
            }
            ExploreAction::OpenPhoto => {
                self.file_dialog(ui, FileAction::OpenPhoto);
                Ok(())
            }
            ExploreAction::Save(output) => {
                self.visual_output = Some(output);
                self.file_dialog(ui, FileAction::SaveVisual);
                Ok(())
            }
        };
        self.result(result);
    }

    fn open_explore_record(&mut self, id: &str) -> Result<()> {
        let record = if let Some(store) = &self.store {
            store.get(id)?
        } else {
            explore::sample()?.into_iter().find(|row| row.id == id)
        };
        let Some(record) = record else {
            return Ok(());
        };
        self.visual.hide_map();
        if record.kind == Kind::Person {
            self.select(record)?;
            self.center(id)
        } else if self.store.is_some() {
            self.switch(View::Records(record.kind))?;
            self.select(record)
        } else {
            self.switch(View::Tree)?;
            self.select(record)
        }
    }

    fn show_side_panel(&self) -> bool {
        self.show_inspector && !matches!(self.view, View::Visual(_))
    }

    fn switch(&mut self, view: View) -> Result<()> {
        if self.view == view {
            return Ok(());
        }
        if self.view == View::Visual(Section::Map) {
            self.visual.hide_map();
        }
        self.view = view;
        self.offset = 0;
        self.query.clear();
        self.sort = "asc";
        self.filter = "all";
        match view {
            View::Tree => self.rebuild_tree(),
            View::Visual(_) => {
                if let Some(store) = &self.store {
                    self.visual.searches = store.explore_preferences()?;
                }
                self.refresh_visual()
            }
            View::Records(kind) => {
                self.selected = None;
                self.refresh_related()?;
                self.refresh_records(kind)
            }
        }
    }

    fn refresh(&mut self) -> Result<()> {
        self.summary = self.store.as_ref().map(Store::summary).transpose()?;
        if let (Some(store), Some(selected)) = (&self.store, &self.selected) {
            self.selected = store.get(&selected.id)?;
        }
        match self.view {
            View::Tree => self.rebuild_tree(),
            View::Visual(_) => {
                if let Some(store) = &self.store {
                    self.visual.searches = store.explore_preferences()?;
                }
                self.refresh_visual()
            }
            View::Records(kind) => {
                self.refresh_records(kind)?;
                self.refresh_related()
            }
        }
    }

    fn center(&mut self, person: &str) -> Result<()> {
        self.folds.clear();
        self.focus = person.into();
        self.view = View::Tree;
        self.rebuild_tree()?;
        if let Some(scene) = self.tree.as_mut() {
            scene.reset();
        }
        Ok(())
    }

    fn replace(&mut self, next: Option<Store>) -> Result<()> {
        if let Some(mut previous) = self.store.take() {
            previous.flush_backup();
        }
        self.visual.hide_map();
        self.visual = Workspace::default();
        if let Some(store) = &next {
            self.visual.searches = store.explore_preferences()?;
        }
        self.home = next.is_none();
        self.store = next;
        self.notice.clear();
        self.view = View::Tree;
        self.folds.clear();
        self.focus.clear();
        self.selected = None;
        self.context_person = None;
        self.tree = None;
        self.refresh()?;
        self.remember();
        Ok(())
    }

    fn writable(&mut self) -> Result<&mut Store> {
        self.store
            .as_mut()
            .ok_or_else(|| "Apri prima un albero.".into())
    }

    fn handle_file(&mut self, action: FileAction, path: &Path) -> Result<()> {
        // NSSavePanel can append an extra extension for unregistered UTTypes.
        // Set the tree suffix here. All three destinations use exclusive creation.
        let destination;
        let path = if matches!(
            action,
            FileAction::Create | FileAction::SaveSample | FileAction::ConvertTo
        ) && !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("oftree"))
        {
            let mut name = path.as_os_str().to_owned();
            name.push(".oftree");
            destination = std::path::PathBuf::from(name);
            destination.as_path()
        } else {
            path
        };
        match action {
            FileAction::Convert => {
                if !path.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("ged") || ext.eq_ignore_ascii_case("gedcom")
                }) {
                    return Err(format!("{} · .ged / .gedcom", tr("Importa GEDCOM")).into());
                }
                self.library.source = Some(path.to_owned());
                Ok(())
            }
            FileAction::ConvertTo => self.convert(path),
            FileAction::Create | FileAction::SaveSample => {
                let mut next = Store::create(path)?;
                let mut selected = None;
                if matches!(action, FileAction::SaveSample) {
                    next.import_bytes(NATIVE_SAMPLE)?;
                    if let Some(person) = self
                        .selected
                        .as_ref()
                        .filter(|row| row.kind == Kind::Person)
                    {
                        selected = next
                            .list(
                                Kind::Person,
                                Query {
                                    search: person.title.clone(),
                                    ..Query::default()
                                },
                            )?
                            .rows
                            .into_iter()
                            .find(|row| row.title == person.title);
                    }
                }
                self.replace(Some(next))?;
                if let Some(person) = selected {
                    let id = person.id.clone();
                    self.select(person)?;
                    self.center(&id)?;
                }
                Ok(())
            }
            FileAction::Open => self.replace(Some(Store::open(path)?)),
            FileAction::ImportFamilySearch => {
                use std::io::Read;
                let file = crate::store::protected_file(path)?;
                let limit = 64 * 1024 * 1024;
                let mut bytes = Vec::new();
                file.take(limit + 1).read_to_end(&mut bytes)?;
                if bytes.len() as u64 > limit {
                    return Err("Il file GEDCOM X supera 64 MiB.".into());
                }
                let (document, skipped) = crate::familysearch_file::convert(&bytes)?;
                let report = self.writable()?.import_bytes(&document)?;
                self.notice = format!(
                    "GEDCOM X · {} {} · {} {} · {} {skipped}",
                    tr("Persone"),
                    report.people,
                    tr("Famiglie"),
                    report.families,
                    tr("Relazioni non convertite")
                );
                self.refresh()
            }
            FileAction::Import => {
                let report = self.writable()?.import_path(path)?;
                self.notice = format!(
                    "{} {} · {} {} · {} {}",
                    tr("Persone"),
                    report.people,
                    tr("Famiglie"),
                    report.families,
                    tr("Avvisi"),
                    report.warnings.len()
                );
                if !report.warnings.is_empty() {
                    self.notice
                        .push_str(&format!(" · {}", report.warnings.join(" · ")));
                }
                self.refresh()
            }
            FileAction::Export(version) => {
                if !path.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("ged") || ext.eq_ignore_ascii_case("gedcom")
                }) {
                    return Err(format!("{} · .ged / .gedcom", tr("Esporta GEDCOM")).into());
                }
                let warnings = self.writable()?.export(path, version, "Adelasia")?;
                self.notice = if warnings.is_empty() {
                    tr("GEDCOM esportato").into()
                } else {
                    warnings.join(" · ")
                };
                Ok(())
            }
            FileAction::Attach => {
                let owner = self
                    .selected
                    .as_ref()
                    .filter(|row| row.kind != Kind::Media)
                    .map(|entity| entity.id.clone())
                    .unwrap_or_default();
                self.writable()?.attach(path, owner)?;
                self.refresh()
            }
            FileAction::Portrait => {
                let owner = self
                    .selected
                    .as_ref()
                    .filter(|person| person.kind == Kind::Person)
                    .ok_or("Seleziona una persona.")?
                    .id
                    .clone();
                self.writable()?.attach_portrait(path, owner)?;
                self.refresh()
            }
            FileAction::OpenPhoto => self.visual.read_photo(path),
            FileAction::OpenModel(_) => self.visual.photos.run_model(path),
            FileAction::SaveVisual => {
                let output = self
                    .visual_output
                    .as_ref()
                    .ok_or("Nessun documento da salvare.")?;
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(output.extension))
                {
                    return Err(tr("Il file deve avere estensione .{}.")
                        .replace("{}", output.extension)
                        .into());
                }
                crate::store::write_atomic(path, &output.bytes)?;
                self.visual_output = None;
                self.notice = tr("Documento salvato").into();
                Ok(())
            }
            FileAction::SaveAttachment => {
                let id = self
                    .selected
                    .as_ref()
                    .ok_or("Seleziona un allegato")?
                    .id
                    .clone();
                self.writable()?.save_attachment(&id, path)
            }
        }
    }

    fn file_dialog(&mut self, ui: &mut Ui<'_>, action: FileAction) {
        let dialog = match action {
            FileAction::Create => FileDialog::save_file()
                .title(tr("Nuovo albero"))
                .file_name(format!("{}.oftree", tr("Nuovo albero"))),
            FileAction::SaveSample => FileDialog::save_file()
                .title(tr("Salva esempio"))
                .file_name("Valdieri.oftree"),
            // Unknown UTTypes may disable Open even for valid files. Store checks
            // the database application ID, and the GEDCOM importer parses the data.
            FileAction::Open => {
                FileDialog::open_file().title(format!("{} (.oftree)", tr("Apri albero")))
            }
            FileAction::ImportFamilySearch => FileDialog::open_file()
                .title(tr("Importa FamilySearch (GEDCOM X)"))
                .filter("GEDCOM X", &["json"]),
            FileAction::ConvertTo => FileDialog::save_file()
                .title(tr("Salva albero convertito"))
                .file_name(
                    self.library
                        .source
                        .as_ref()
                        .and_then(|path| {
                            path.with_extension("oftree")
                                .file_name()
                                .map(|name| name.to_string_lossy().to_string())
                        })
                        .unwrap_or_else(|| "Albero.oftree".into()),
                ),
            FileAction::Convert | FileAction::Import => {
                FileDialog::open_file().title(format!("{} (.ged, .gedcom)", tr("Importa GEDCOM")))
            }
            FileAction::Export(_) => FileDialog::save_file()
                .title(tr("Esporta GEDCOM"))
                .file_name("Adelasia.ged"),
            FileAction::Attach => FileDialog::open_file().title(tr("Allega file")),
            FileAction::Portrait | FileAction::OpenPhoto => FileDialog::open_file()
                .title(if matches!(action, FileAction::Portrait) {
                    tr("Scegli foto profilo")
                } else {
                    tr("Apri immagine")
                })
                .filter(tr("Immagini"), &["png", "jpg", "jpeg", "gif", "webp"]),
            FileAction::OpenModel(false) => FileDialog::open_file()
                .title(tr("Apri modello Core ML"))
                .filter("Core ML", &["mlmodel", "mlpackage", "mlmodelc"]),
            FileAction::OpenModel(true) => {
                FileDialog::open_folder().title(tr("Apri cartella del modello Core ML"))
            }
            FileAction::SaveVisual => {
                let Some(output) = self.visual_output.as_ref() else {
                    return;
                };
                FileDialog::save_file()
                    .title(tr("Salva documento"))
                    .file_name(format!("{}.{}", output.stem, output.extension))
            }
            FileAction::SaveAttachment => FileDialog::save_file()
                .title(tr("Salva allegato"))
                .file_name(
                    self.selected
                        .as_ref()
                        .map(|entity| entity.data.file_name.clone())
                        .unwrap_or_default(),
                ),
        };
        self.pending = Some(action);
        ui.show_file_dialog("file", dialog);
    }

    fn toolbar(&mut self, ui: &mut Ui<'_>) {
        let background = ui.theme().background.mix(ui.theme().accent, 0.045);
        ui.row()
            .w_fill()
            .px(10)
            .py(7)
            .gap(8)
            .bg(background)
            .children(|ui| {
                if ui
                    .button(tr("I miei alberi"))
                    .small()
                    .icon(IconName::Folder)
                    .clicked()
                {
                    self.remember();
                    self.visual.hide_map();
                    self.home = true;
                }
                ui.image(&self.logo).size(28, 28);
                ui.text("Adelasia").text_size(15.).font_bold();
                ui.spacer();
                let project = self
                    .summary
                    .as_ref()
                    .map(|summary| summary.name.as_str())
                    .unwrap_or(tr("Famiglia Valdieri"));
                ui.icon(IconName::Folder).size(15);
                ui.text(project).font_semibold();
                ui.spacer();
                if let Some(summary) = &self.summary {
                    let (undo, redo) = (summary.can_undo, summary.can_redo);
                    for (title, icon, forward, enabled) in [
                        ("Annulla modifica", IconName::Undo, false, undo),
                        ("Ripeti", IconName::Redo, true, redo),
                    ] {
                        if ui
                            .button(tr(title))
                            .ghost()
                            .small()
                            .icon(icon)
                            .icon_only()
                            .tooltip(tr(title))
                            .disabled(!enabled)
                            .clicked()
                        {
                            let result = self
                                .writable()
                                .and_then(|store| store.history(forward))
                                .and_then(|_| self.refresh());
                            self.result(result);
                        }
                    }
                }
                if !matches!(self.view, View::Visual(_))
                    && ui
                        .button(tr("Mostra o nascondi la scheda"))
                        .ghost()
                        .small()
                        .icon(IconName::PanelRight)
                        .icon_only()
                        .tooltip(tr("Mostra o nascondi la scheda"))
                        .clicked()
                {
                    self.show_inspector = !self.show_inspector;
                }
                if ui
                    .button(tr("Informazioni"))
                    .ghost()
                    .small()
                    .icon(IconName::Info)
                    .icon_only()
                    .tooltip(tr("Informazioni"))
                    .clicked()
                {
                    ui.open_dialog("about");
                }
            });
    }

    fn sidebar(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        ui.scroll()
            .w(189)
            .h_fill()
            .p(10)
            .gap(4)
            .bg(theme
                .background
                .mix(theme.accent, if self.dark { 0.12 } else { 0.105 }))
            .children(|ui| {
                ui.sidebar_label(tr("Progetto"));
                ui.row().w_fill().gap(5).children(|ui| {
                    for (label, icon, action) in [
                        ("Nuovo", IconName::FilePlus, FileAction::Create),
                        ("Apri", IconName::FolderOpen, FileAction::Open),
                    ] {
                        if ui.button(tr(label)).small().icon(icon).w_fill().clicked() {
                            self.file_dialog(ui, action);
                        }
                    }
                });
                if self.store.is_none() {
                    if ui
                        .button(tr("Salva esempio"))
                        .small()
                        .ghost()
                        .icon(IconName::FolderPlus)
                        .w_fill()
                        .clicked()
                    {
                        self.file_dialog(ui, FileAction::SaveSample);
                    }
                } else {
                    let files = ui
                        .button(tr("File GEDCOM"))
                        .small()
                        .ghost()
                        .icon(IconName::Files)
                        .icon_end(IconName::ChevronDown)
                        .w_fill()
                        .response();
                    let action = ui
                        .dropdown_menu(&files)
                        .children(|ui| {
                            if ui.menu_item(tr("Importa GEDCOM")).clicked() {
                                return Some("import");
                            }
                            if ui
                                .menu_item(tr("Importa FamilySearch (GEDCOM X)"))
                                .clicked()
                            {
                                return Some("familysearch");
                            }
                            if ui.menu_item(tr("Esporta GEDCOM")).clicked() {
                                return Some("export");
                            }
                            ui.menu_separator();
                            ui.menu_item(tr("Chiudi albero"))
                                .clicked()
                                .then_some("close")
                        })
                        .flatten();
                    match action {
                        Some("import") => self.file_dialog(ui, FileAction::Import),
                        Some("familysearch") => {
                            self.file_dialog(ui, FileAction::ImportFamilySearch)
                        }
                        Some("export") => ui.open_dialog("export"),
                        Some("close") => {
                            let result = self.replace(None);
                            self.result(result);
                        }
                        _ => {}
                    }
                }
                ui.sidebar_label(tr("Esplora"));
                self.nav_button(ui, View::Tree, "Albero interattivo", IconName::ListTree);
                for &(section, label, icon) in native_explore::VIEWS {
                    self.nav_button(ui, View::Visual(section), label, icon);
                }
                if self.store.is_some() {
                    ui.sidebar_label(tr("Registri"));
                    for &(kind, label) in SECTIONS {
                        self.nav_button(ui, View::Records(kind), label, record_icon(kind));
                    }
                }
            });
    }

    fn nav_button(&mut self, ui: &mut Ui<'_>, view: View, label: &str, icon: IconName) {
        let count = if let View::Records(kind) = view {
            self.summary
                .as_ref()
                .and_then(|summary| summary.counts.get(kind.as_str()))
                .copied()
                .unwrap_or_default()
        } else {
            0
        };
        let mut current = self.view;
        let item = ui.sidebar_item(&mut current, view, tr(label)).icon(icon);
        if count > 0 {
            item.badge(count).response();
        } else {
            item.response();
        }
        if current != self.view {
            let result = self.switch(current);
            self.result(result);
        }
    }

    fn graph_view(&mut self, ui: &mut Ui<'_>) {
        ui.row().w_fill().px(13).py(7).gap(8).children(|ui| {
            ui.icon(IconName::ListTree).size(18);
            ui.text(tr("Albero delle famiglie"))
                .text_size(16.)
                .font_semibold();
            if let Some(person) = self.tree.as_ref().and_then(|scene| {
                scene
                    .graph
                    .people
                    .iter()
                    .find(|person| person.id == scene.graph.focus_id)
            }) {
                ui.text(format!("· {}", title(person))).muted().truncate();
            }
            ui.spacer();
            if self.store.is_some()
                && self.tree.is_some()
                && ui
                    .button(tr("Persona"))
                    .small()
                    .icon(IconName::Plus)
                    .clicked()
            {
                self.start_edit(ui, new_record(Kind::Person));
            }
        });
        if !self.folds.is_empty() && ui.button(tr("Espandi tutti i rami")).small().clicked() {
            self.folds.clear();
            let result = self.rebuild_tree();
            self.result(result);
        }
        let Some(scene) = self.tree.as_mut() else {
            ui.column().fill().p(35).gap(10).children(|ui| {
                ui.heading(tr("L’albero è ancora vuoto"));
                if ui
                    .button(tr("Aggiungi la prima persona"))
                    .primary()
                    .clicked()
                {
                    self.start_edit(ui, Entity::new("", Kind::Person, ""));
                }
            });
            return;
        };
        let response = scene.show(ui);
        let picked = response
            .clicked
            .map(|(hit, double)| (scene.entity(hit).clone(), double));
        let contextual = response.area.secondary_clicked().then(|| {
            response
                .under_pointer
                .map(|hit| scene.entity(hit))
                .filter(|entity| entity.kind == Kind::Person)
                .cloned()
        });
        if let Some(target) = contextual {
            if let Some(person) = &target {
                let person = person.clone();
                let result = self.select(person);
                self.result(result);
            }
            self.context_person = target;
        }
        if let Some(person) = self.context_person.clone() {
            let writable = self.store.is_some();
            let action = ui
                .context_menu(&response.area)
                .children(|ui| {
                    if ui
                        .menu_item(tr("Apri Wiki"))
                        .icon(IconName::FileText)
                        .clicked()
                    {
                        return Some(PersonAction::Wiki);
                    }
                    if writable && ui.menu_item(tr("Modifica")).icon(IconName::Edit).clicked() {
                        return Some(PersonAction::Edit);
                    }
                    if writable
                        && ui
                            .menu_item(tr("Scegli foto profilo"))
                            .icon(IconName::Image)
                            .clicked()
                    {
                        return Some(PersonAction::Portrait);
                    }
                    if ui
                        .menu_item(tr("Centra il ramo"))
                        .icon(IconName::Locate)
                        .clicked()
                    {
                        return Some(PersonAction::Center);
                    }
                    if self.generations != ENTIRE_TREE {
                        for (up, hide, show) in [
                            (true, "Comprimi antenati", "Espandi antenati"),
                            (false, "Comprimi discendenti", "Espandi discendenti"),
                        ] {
                            let folded = self.folds.contains(&(person.id.clone(), up));
                            if ui
                                .menu_item(crate::locale::tr(if folded { show } else { hide }))
                                .clicked()
                            {
                                return Some(PersonAction::Fold(up));
                            }
                        }
                    }
                    ui.menu_separator();
                    if writable {
                        return relative_items(ui);
                    }
                    ui.menu_item(tr("Salva esempio per modificare"))
                        .icon(IconName::FolderPlus)
                        .clicked()
                        .then_some(PersonAction::SaveSample)
                })
                .flatten();
            if let Some(action) = action {
                self.person_action(ui, person, action);
            }
        }
        self.tree_tools(ui);
        if let Some((entity, double)) = picked {
            let focus = entity.id.clone();
            let recenter = double && entity.kind == Kind::Person;
            let result = self.select(entity).and_then(|_| {
                if recenter {
                    self.center(&focus)
                } else {
                    Ok(())
                }
            });
            self.result(result);
        }
    }

    fn tree_tools(&mut self, ui: &mut Ui<'_>) {
        let options = [
            (3, tr("3 livelli")),
            (6, tr("6 livelli")),
            (8, tr("8 livelli")),
            (usize::MAX, tr("Tutti i rami")),
            (ENTIRE_TREE, tr("Intero albero")),
        ];
        let mut levels_changed = false;
        let mut show_map = false;
        let Some(scene) = self.tree.as_mut() else {
            return;
        };
        let background = ui.theme().background.mix(ui.theme().accent, 0.035);
        ui.row()
            .w_fill()
            .px(10)
            .py(7)
            .gap(6)
            .bg(background)
            .children(|ui| {
                for (label, icon, ratio) in [
                    ("Riduci zoom", IconName::Minus, 1. / 1.28),
                    ("Aumenta zoom", IconName::Plus, 1.28),
                ] {
                    if ui
                        .button(tr(label))
                        .ghost()
                        .small()
                        .icon(icon)
                        .icon_only()
                        .tooltip(tr(label))
                        .clicked()
                    {
                        scene.zoom(ratio, crate::tree_layout::Point::default());
                    }
                }
                let mut factor = scene.zoom_level().ln();
                if ui
                    .slider(&mut factor, 0.35_f32.ln()..=110_f32.ln())
                    .w(76)
                    .changed()
                {
                    scene.zoom(
                        factor.exp() / scene.zoom_level(),
                        crate::tree_layout::Point::default(),
                    );
                }
                if ui
                    .button(tr("Inquadra"))
                    .ghost()
                    .small()
                    .icon(IconName::Locate)
                    .clicked()
                {
                    scene.reset();
                }
                if scene.graph.truncated {
                    ui.text(tr("Vista parziale")).text_sm().muted();
                }
                ui.spacer();
                show_map = ui
                    .button(tr("Luoghi di nascita"))
                    .ghost()
                    .small()
                    .icon(IconName::MapPin)
                    .icon_only()
                    .tooltip(tr("Luoghi di nascita"))
                    .clicked();
                if self.store.is_some() {
                    levels_changed = ui.select(&mut self.generations, &options).w(141).changed();
                }
                if ui
                    .select(
                        &mut self.angle,
                        &[
                            (Angle::Flat, tr("Frontale")),
                            (Angle::Raised, tr("Rilievo")),
                            (Angle::Oblique, tr("Obliqua")),
                        ],
                    )
                    .w(103)
                    .changed()
                {
                    scene.angle = self.angle;
                }
            });
        if levels_changed {
            if self.generations == ENTIRE_TREE {
                self.folds.clear();
            }
            let result = self.rebuild_tree();
            if let Some(scene) = self.tree.as_mut() {
                scene.reset();
            }
            self.result(result);
        }
        if show_map {
            let result = self.switch(View::Visual(Section::Map));
            self.result(result);
        }
    }

    fn records(&mut self, ui: &mut Ui<'_>, kind: Kind) {
        let label = SECTIONS
            .iter()
            .find(|(value, _)| *value == kind)
            .map_or("Registri", |(_, label)| *label);
        ui.row().w_fill().p(11).gap(8).children(|ui| {
            ui.heading(tr(label));
            ui.spacer();
            if ui
                .button(if kind == Kind::Media {
                    tr("Allega file")
                } else {
                    tr("Aggiungi")
                })
                .primary()
                .clicked()
            {
                if kind == Kind::Media {
                    self.file_dialog(ui, FileAction::Attach);
                } else {
                    self.start_edit(ui, new_record(kind));
                }
            }
        });
        ui.column().fill().px(11).gap(8).children(|ui| {
            let mut query_changed = false;
            ui.row().w_fill().gap(7).children(|ui| {
                query_changed |= ui
                    .text_input(&mut self.query)
                    .placeholder(tr("Cerca nel registro"))
                    .w_fill()
                    .changed();
                let sort = if kind == Kind::Event {
                    EVENT_SORT
                } else {
                    NAME_SORT
                };
                let filter = if kind == Kind::Person {
                    PERSON_FILTERS
                } else {
                    FILTERS
                };
                query_changed |= ui
                    .select(&mut self.sort, &crate::locale::options(sort))
                    .w(72)
                    .changed();
                query_changed |= ui
                    .select(&mut self.filter, &crate::locale::options(filter))
                    .w(138)
                    .changed();
            });
            if query_changed {
                self.offset = 0;
                let result = self.refresh_records(kind);
                self.result(result);
            }
            let mut picked = None;
            ui.list(self.record_page.rows.len())
                .row_height(36)
                .fill()
                .show(|ui, index| {
                    let entity = &self.record_page.rows[index];
                    let button = ui.button(title(entity)).w_fill();
                    let button = if self
                        .selected
                        .as_ref()
                        .is_some_and(|selected| selected.id == entity.id)
                    {
                        button.primary()
                    } else {
                        button
                    };
                    if button.clicked() {
                        picked = Some(index);
                    }
                });
            if let Some(index) = picked {
                let entity = self.record_page.rows[index].clone();
                let result = self.select(entity);
                self.result(result);
            }
            ui.row().gap(8).py(7).children(|ui| {
                if ui.button("‹").small().disabled(self.offset == 0).clicked() {
                    self.offset = self.offset.saturating_sub(PAGE);
                    let result = self.refresh_records(kind);
                    self.result(result);
                }
                let end = i64::from(self.offset) + self.record_page.rows.len() as i64;
                ui.text(format_args!("{end} / {}", self.record_page.total))
                    .muted();
                if ui
                    .button("›")
                    .small()
                    .disabled(end >= self.record_page.total)
                    .clicked()
                {
                    self.offset += PAGE;
                    let result = self.refresh_records(kind);
                    self.result(result);
                }
            });
        });
    }

    fn person_cards(&mut self, ui: &mut Ui<'_>, person: &Entity) {
        let theme = ui.theme();
        let portrait = self
            .tree
            .as_ref()
            .and_then(|scene| scene.portrait_bitmap(&person.id));
        let children =
            self.related
                .iter()
                .filter(|family| {
                    family.kind == Kind::Family
                        && family.data.members.iter().any(|member| {
                            member.role == Role::Partner && member.person_id == person.id
                        })
                })
                .flat_map(|family| &family.data.members)
                .filter(|member| member.role == Role::Child)
                .map(|member| member.person_id.as_str())
                .collect::<std::collections::BTreeSet<_>>()
                .len();
        ui.row().w_fill().gap(9).py(7).children(|ui| {
            if let Some(portrait) = portrait {
                ui.image(&portrait).size(51, 51);
            } else {
                ui.icon(IconName::User).size(30).text_color(theme.accent);
            }
            ui.column().w_fill().gap(3).children(|ui| {
                ui.text(title(person)).text_size(17.).font_bold().w_fill();
                ui.text(format!("{} · {children}", tr("Figli")))
                    .text_sm()
                    .muted();
            });
        });
        let mut action = None;
        ui.column()
            .w_fill()
            .gap(6)
            .p(9)
            .bg(theme.background)
            .rounded(10)
            .bordered()
            .children(|ui| {
                ui.row().w_fill().gap(6).children(|ui| {
                    if ui
                        .button(tr("Centra"))
                        .small()
                        .w_fill()
                        .icon(IconName::Locate)
                        .clicked()
                    {
                        action = Some(PersonAction::Center);
                    }
                    if self.store.is_some()
                        && ui
                            .button(tr("Modifica"))
                            .small()
                            .w_fill()
                            .icon(IconName::Edit)
                            .clicked()
                    {
                        action = Some(PersonAction::Edit);
                    }
                });
                if ui
                    .button(tr("Apri Wiki"))
                    .small()
                    .w_fill()
                    .icon(IconName::FileText)
                    .clicked()
                {
                    action = Some(PersonAction::Wiki);
                }
                if self.store.is_some() {
                    let trigger = ui
                        .button(tr("Aggiungi parente"))
                        .primary()
                        .small()
                        .w_fill()
                        .icon(IconName::UserPlus)
                        .icon_end(IconName::ChevronDown)
                        .response();
                    action = ui
                        .dropdown_menu(&trigger)
                        .children(relative_items)
                        .flatten()
                        .or(action);
                } else if ui
                    .button(tr("Salva esempio"))
                    .small()
                    .w_fill()
                    .icon(IconName::FolderPlus)
                    .clicked()
                {
                    action = Some(PersonAction::SaveSample);
                }
            });
        ui.column()
            .w_fill()
            .gap(6)
            .p(9)
            .bg(theme.background)
            .rounded(10)
            .bordered()
            .children(|ui| {
                ui.row().w_fill().gap(6).children(|ui| {
                    ui.icon(IconName::Calendar)
                        .size(16)
                        .text_color(theme.accent);
                    ui.text(tr("Nascita e morte")).font_semibold();
                });
                for (tag, label) in [("BIRT", "Nascita"), ("DEAT", "Morte")] {
                    let event = self
                        .related
                        .iter()
                        .filter(|row| row.kind == Kind::Event && row.data.event_type == tag)
                        .min_by_key(|event| event.data.date.is_empty());
                    let date = event
                        .map(|e| display_date(&e.data.date))
                        .filter(|d| !d.is_empty());
                    ui.row().w_fill().gap(6).children(|ui| {
                        ui.text(tr(label)).text_sm().muted();
                        ui.spacer();
                        ui.text(date.as_deref().unwrap_or("—"))
                            .text_sm()
                            .font_semibold();
                    });
                    if let Some(e) = event.filter(|event| !event.data.place_text.is_empty()) {
                        ui.text(&e.data.place_text).text_sm().w_fill();
                    }
                }
            });
        if self.store.is_some()
            && ui
                .button(tr("Scegli foto profilo"))
                .small()
                .ghost()
                .icon(IconName::Image)
                .clicked()
        {
            action = Some(PersonAction::Portrait);
        }
        if !self.selected_parents.is_empty() {
            let mut parent = None;
            ui.column()
                .w_fill()
                .gap(5)
                .p(9)
                .bg(theme.background)
                .rounded(10)
                .bordered()
                .children(|ui| {
                    ui.row().gap(6).children(|ui| {
                        ui.icon(IconName::Users).size(16).text_color(theme.accent);
                        ui.text(tr("Genitori")).font_semibold();
                    });
                    for person in &self.selected_parents {
                        if ui.key(&person.id, |ui| {
                            ui.button(title(person))
                                .icon(IconName::User)
                                .ghost()
                                .small()
                                .w_fill()
                                .clicked()
                        }) {
                            parent = Some(person.clone());
                        }
                    }
                });
            if let Some(parent) = parent {
                let result = self.select(parent);
                self.result(result);
                return;
            }
        }
        if let Some(action) = action {
            self.person_action(ui, person.clone(), action);
        }
    }

    fn inspector(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        ui.scroll()
            .w(263)
            .h_fill()
            .p(11)
            .gap(8)
            .bg(theme
                .background
                .mix(theme.accent, if self.dark { 0.075 } else { 0.052 }))
            .children(|ui| {
                ui.row().w_fill().gap(5).children(|ui| {
                    ui.icon(IconName::PanelRight)
                        .size(15)
                        .text_color(theme.accent);
                    ui.text(tr("Scheda")).font_semibold();
                    ui.spacer();
                    if self.store.is_some()
                        && self.view != View::Records(Kind::Person)
                        && ui
                            .button(tr("Persone"))
                            .small()
                            .ghost()
                            .icon(IconName::List)
                            .clicked()
                    {
                        let result = self.switch(View::Records(Kind::Person));
                        self.result(result);
                    }
                });
                let Some(entity) = self.selected.clone() else {
                    ui.text(tr("Seleziona una persona o un nucleo.")).muted();
                    return;
                };
                if entity.kind == Kind::Person {
                    self.person_cards(ui, &entity);
                } else {
                    ui.heading(title(&entity));
                }
                if self.store.is_some() {
                    if entity.kind != Kind::Person
                        && ui
                            .button(tr("Modifica"))
                            .small()
                            .icon(IconName::Edit)
                            .clicked()
                    {
                        self.start_edit(ui, entity.clone());
                    }
                    if matches!(entity.kind, Kind::Person | Kind::Family) {
                        ui.row().w_fill().gap(5).children(|ui| {
                            if ui
                                .button(tr("Evento"))
                                .ghost()
                                .small()
                                .icon(IconName::Calendar)
                                .clicked()
                            {
                                let mut event = new_record(Kind::Event);
                                event.data.owner_id = entity.id.clone();
                                self.start_edit(ui, event);
                            }
                            if entity.kind == Kind::Person
                                && ui
                                    .button(tr("Allega"))
                                    .ghost()
                                    .small()
                                    .icon(IconName::Image)
                                    .clicked()
                            {
                                self.file_dialog(ui, FileAction::Attach);
                            }
                        });
                    }
                    if entity.kind == Kind::Media
                        && !entity.data.stored_file.is_empty()
                        && ui.button(tr("Salva una copia")).small().clicked()
                    {
                        self.file_dialog(ui, FileAction::SaveAttachment);
                    }
                }
                for value in [
                    &entity.data.place_text,
                    &entity.data.author,
                    &entity.data.page,
                    &entity.data.text,
                    &entity.data.file_name,
                ] {
                    if !value.trim().is_empty() {
                        ui.text(value).w_fill();
                    }
                }
                if entity.kind == Kind::Family {
                    ui.separator();
                    for member in &entity.data.members {
                        let person = if let Some(store) = &self.store {
                            store.get(&member.person_id).ok().flatten()
                        } else {
                            self.tree
                                .as_ref()
                                .and_then(|scene| {
                                    scene
                                        .graph
                                        .people
                                        .iter()
                                        .find(|row| row.id == member.person_id)
                                })
                                .cloned()
                        };
                        if let Some(person) = person {
                            let role = if member.role == Role::Partner {
                                "Partner"
                            } else {
                                "Figlio/a"
                            };
                            if ui.key(&person.id, |ui| {
                                ui.button(format!("{} · {}", tr(role), title(&person)))
                                    .small()
                                    .w_fill()
                                    .clicked()
                            }) {
                                let id = person.id.clone();
                                let result = self.select(person).and_then(|_| self.center(&id));
                                self.result(result);
                            }
                        }
                    }
                }
                let mut follow = None;
                for (contains_events, section, icon) in [
                    (true, "Eventi", IconName::Calendar),
                    (false, "Collegamenti", IconName::Link),
                ] {
                    let rows = self
                        .related
                        .iter()
                        .filter(|row| (row.kind == Kind::Event) == contains_events);
                    if rows.clone().next().is_none() {
                        continue;
                    }
                    ui.key(section, |ui| {
                        ui.column()
                            .w_fill()
                            .gap(5)
                            .p(9)
                            .bg(theme.background)
                            .rounded(10)
                            .bordered()
                            .children(|ui| {
                                ui.row().gap(6).children(|ui| {
                                    ui.icon(icon).size(16).text_color(theme.accent);
                                    ui.text(tr(section)).font_semibold();
                                });
                                for linked in rows {
                                    let label = if contains_events && !linked.data.date.is_empty() {
                                        format!(
                                            "{} · {}",
                                            title(linked),
                                            display_date(&linked.data.date)
                                        )
                                    } else {
                                        title(linked).to_owned()
                                    };
                                    if ui.key(&linked.id, |ui| {
                                        ui.button(label)
                                            .ghost()
                                            .small()
                                            .icon(record_icon(linked.kind))
                                            .w_fill()
                                            .clicked()
                                    }) {
                                        follow = Some(linked.clone());
                                    }
                                }
                            });
                    });
                }
                if let Some(linked) = follow {
                    let result = self.select(linked);
                    self.result(result);
                }
                if self.store.is_some() {
                    if entity.kind == Kind::Person
                        && ui
                            .button(tr("Collega un nucleo"))
                            .small()
                            .ghost()
                            .icon(IconName::Link)
                            .clicked()
                    {
                        let mut family = Entity::new("", Kind::Family, "");
                        family.data.members.push(Member {
                            person_id: entity.id.clone(),
                            role: Role::Partner,
                            relationship: Relationship::Unknown,
                        });
                        self.start_edit(ui, family);
                    }
                    if ui.button(tr("Elimina scheda")).small().ghost().clicked() {
                        ui.open_dialog("delete");
                    }
                }
            });
    }

    fn start_edit(&mut self, ui: &mut Ui<'_>, entity: Entity) {
        let result = self
            .store
            .as_ref()
            .ok_or_else(|| "Apri prima un albero.".into())
            .and_then(|store| Draft::edit(entity, store));
        match result {
            Ok(draft) => self.open_editor(ui, Editor::Record(Box::new(draft))),
            Err(error) => self.result(Err(error)),
        }
    }

    fn open_editor(&mut self, ui: &mut Ui<'_>, editor: Editor) {
        self.error.clear();
        self.editor = Some(editor);
        ui.open_dialog("editor");
    }

    fn person_action(&mut self, ui: &mut Ui<'_>, person: Entity, action: PersonAction) {
        match action {
            PersonAction::Fold(up) => {
                let key = (person.id.clone(), up);
                if !self.folds.remove(&key) {
                    self.folds.insert(key);
                }
                // A fold towards the former root would otherwise hide the
                // very portrait that owns the expand command.
                let result =
                    self.rebuild_tree().and_then(|_| {
                        if self.tree.as_ref().is_some_and(|scene| {
                            !scene.graph.people.iter().any(|p| p.id == person.id)
                        }) {
                            self.focus = person.id.clone();
                            self.rebuild_tree()?;
                            if let Some(scene) = self.tree.as_mut() {
                                scene.reset();
                            }
                        }
                        Ok(())
                    });
                self.result(result);
            }
            PersonAction::Wiki => {
                let result = self
                    .select(person)
                    .and_then(|_| self.switch(View::Visual(Section::Wiki)));
                self.result(result);
            }
            PersonAction::Edit => self.start_edit(ui, person),
            PersonAction::Portrait => {
                let selected = self.select(person);
                self.result(selected);
                self.file_dialog(ui, FileAction::Portrait);
            }
            PersonAction::Center => {
                let id = person.id.clone();
                let result = self.select(person).and_then(|_| self.center(&id));
                self.result(result);
            }
            PersonAction::Add(relative) => {
                let result = self
                    .store
                    .as_ref()
                    .ok_or_else(|| "Apri prima un albero.".into())
                    .and_then(|store| RelativeDraft::new(store, &person, relative));
                match result {
                    Ok(draft) => self.open_editor(ui, Editor::Relative(Box::new(draft))),
                    Err(error) => self.result(Err(error)),
                }
            }
            PersonAction::SaveSample => self.file_dialog(ui, FileAction::SaveSample),
        }
    }

    fn dialogs(&mut self, ui: &mut Ui<'_>) {
        if ui.dialog_dismissed("editor") {
            self.editor = None;
        }
        if let (Some(editor), Some(store)) = (&mut self.editor, &mut self.store) {
            let mut save = false;
            let mut cancel = false;
            let mut add_after_save = None;
            let can_add =
                matches!(editor, Editor::Record(draft) if draft.entity.kind == Kind::Person);
            let heading = match editor {
                Editor::Record(draft)
                    if draft.entity.id.is_empty() && draft.entity.kind == Kind::Person =>
                {
                    "Nuova persona"
                }
                Editor::Record(_) => "Modifica scheda",
                Editor::Relative(draft) => draft.heading(),
            };
            ui.sheet("editor")
                .title(tr(heading))
                .size(455)
                .children(|ui| {
                    ui.scroll().fill().gap(10).children(|ui| match editor {
                        Editor::Record(draft) => draft.show(ui, store),
                        Editor::Relative(draft) => {
                            ui.text(format!("{} · {}", tr("Parente di"), draft.subject_name))
                                .font_semibold()
                                .w_fill();
                            draft.show(ui, store);
                        }
                    });
                    if !self.error.is_empty() {
                        ui.text(tr(&self.error)).w_fill();
                    }
                    let ready = match editor {
                        Editor::Record(_) => true,
                        Editor::Relative(draft) => draft.ready(),
                    };
                    ui.row().w_fill().gap(8).children(|ui| {
                        if can_add {
                            let button = ui
                                .button(tr("Salva e aggiungi"))
                                .small()
                                .icon_end(IconName::ChevronDown)
                                .response();
                            add_after_save =
                                ui.dropdown_menu(&button).children(relative_items).flatten();
                        }
                        ui.spacer();
                        cancel = ui.button(tr("Annulla")).clicked();
                        save = ui.button(tr("Salva")).primary().disabled(!ready).clicked();
                    });
                });
            if cancel {
                self.editor = None;
                self.error.clear();
                ui.close_dialog("editor");
            } else if save || add_after_save.is_some() {
                let keep_subject = matches!(editor, Editor::Relative(_));
                let (result, independent_person) = match editor {
                    Editor::Record(draft) => (
                        draft.save(store, None),
                        draft.entity.kind == Kind::Person && draft.entity.id.is_empty(),
                    ),
                    Editor::Relative(draft) => (draft.save(store), false),
                };
                match result {
                    Ok(saved) => {
                        self.editor = None;
                        if self.view == View::Tree && independent_person {
                            self.focus.clone_from(&saved.id);
                        }
                        if !keep_subject {
                            self.selected = Some(saved.clone());
                        }
                        let refreshed = self.refresh();
                        self.result(refreshed);
                        if let Some(action) = add_after_save {
                            self.person_action(ui, saved, action);
                        }
                        if self.editor.is_none() {
                            ui.close_dialog("editor");
                        }
                    }
                    Err(error) => self.result(Err(error)),
                }
            }
        }
        ui.dialog("about")
            .title(tr("Informazioni su Adelasia"))
            .children(|ui| {
                ui.image(&self.logo).size(78, 78);
                ui.heading("Adelasia");
                ui.text("Yorivel Software").font_semibold();
                ui.text(tr("Genealogia per macOS · Interfaccia nativa CPUI"));
                ui.text("GeoNames.org (CC BY 4.0) · Natural Earth")
                    .text_sm()
                    .muted();
                ui.text(format!("v{} · AGPL-3.0", env!("CARGO_PKG_VERSION")))
                    .muted();
                if ui.button(tr("Chiudi")).primary().clicked() {
                    ui.close_dialog("about");
                }
            });
        ui.dialog("export")
            .title(tr("Esporta GEDCOM"))
            .children(|ui| {
                ui.checkbox(
                    &mut self.library.beside_tree,
                    tr("Nuova cartella accanto all’albero"),
                );
                for (label, version) in
                    [("GEDCOM 7.0", Version::V7), ("GEDCOM 5.5.1", Version::V551)]
                {
                    if ui.button(tr(label)).w_fill().clicked() {
                        ui.close_dialog("export");
                        if self.library.beside_tree {
                            let result = self.export_beside_tree(version).map(|_| ());
                            self.result(result);
                        } else {
                            self.file_dialog(ui, FileAction::Export(version));
                        }
                    }
                }
            });
        ui.dialog("delete")
            .title(tr("Elimina la scheda selezionata?"))
            .children(|ui| {
                ui.text(tr("Puoi ripristinarla con Annulla."));
                ui.row().gap(8).children(|ui| {
                    if ui.button(tr("Annulla")).clicked() {
                        ui.close_dialog("delete");
                    }
                    if ui.button(tr("Elimina")).clicked() {
                        if let Some(entity) = self.selected.clone() {
                            let result = self
                                .writable()
                                .and_then(|store| store.delete(&entity.id))
                                .and_then(|_| self.refresh());
                            self.result(result);
                        }
                        ui.close_dialog("delete");
                    }
                });
            });
    }
}

impl App for Desktop {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.dark = ui.theme().is_dark();
        if let Some(action) = self.pending {
            match ui.file_dialog_outcome("file") {
                Some(FileDialogOutcome::Chosen(paths)) => {
                    self.pending = None;
                    if let Some(path) = paths.first() {
                        let result = self.handle_file(action, path);
                        let convert = result.is_ok() && matches!(action, FileAction::Convert);
                        self.result(result);
                        if convert {
                            self.file_dialog(ui, FileAction::ConvertTo);
                        }
                    }
                }
                Some(FileDialogOutcome::Cancelled) => {
                    self.pending = None;
                    self.library.source = None;
                }
                Some(_) => {
                    self.pending = None;
                    self.error = "Il selettore file di macOS non è disponibile.".into();
                }
                None => {}
            }
        }
        if self.home {
            self.visual.hide_map();
            self.library_ui(ui);
            self.dialogs(ui);
            return;
        }
        ui.column().fill().gap(1).children(|ui| {
            self.toolbar(ui);
            if !self.error.is_empty() {
                ui.text(tr(&self.error)).w_fill().mx(10);
            }
            if let Some(warning) = self
                .summary
                .as_ref()
                .and_then(|summary| summary.backup_warning.as_ref())
            {
                ui.text(format!("Backup · {warning}")).w_fill().mx(10);
            }
            if !self.notice.is_empty() {
                ui.row().px(10).gap(7).children(|ui| {
                    ui.text(&self.notice).w_fill().muted();
                    if ui.button(tr("Chiudi")).small().clicked() {
                        self.notice.clear();
                    }
                });
            }
            ui.row().fill().gap(1).children(|ui| {
                self.sidebar(ui);
                ui.column().fill().children(|ui| match self.view {
                    View::Tree => self.graph_view(ui),
                    View::Records(kind) => self.records(ui, kind),
                    View::Visual(section) => self.visual_view(ui, section),
                });
                if self.show_side_panel() {
                    self.inspector(ui);
                }
            });
        });
        self.dialogs(ui);
        self.map_suspended = self.pending.is_some()
            || ["editor", "about", "export", "delete"]
                .iter()
                .any(|key| ui.is_dialog_open(*key));
        if self.view != View::Visual(Section::Map) || self.map_suspended {
            self.visual.hide_map();
        }
    }

    fn paint(&mut self, tag: u32, frame: &mut Frame<'_>, rect: Rect) {
        if tag == library::WATERMARK {
            library::watermark(frame, rect, self.dark);
            return;
        }
        if matches!(self.view, View::Visual(_)) {
            if tag != native_explore::MAP_TAG || !self.map_suspended {
                self.visual.paint(tag, frame, rect, self.dark);
            }
            return;
        }
        if let Some(scene) = self.tree.as_ref() {
            scene.draw(
                frame,
                rect,
                self.dark,
                self.selected.as_ref().map_or("", |entity| &entity.id),
            );
        }
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.remember();
        if let Some(store) = self.store.as_mut() {
            store.flush_backup();
        }
    }
}

fn new_record(kind: Kind) -> Entity {
    let mut entity = Entity::new("", kind, "");
    if kind == Kind::Event {
        entity.data.event_type = "BIRT".into();
    }
    entity
}

fn relative_items(ui: &mut Ui<'_>) -> Option<PersonAction> {
    Relative::ALL
        .into_iter()
        .find(|relative| {
            ui.menu_item(tr(relative.label()))
                .icon(IconName::UserPlus)
                .clicked()
        })
        .map(PersonAction::Add)
}

fn record_icon(kind: Kind) -> IconName {
    match kind {
        Kind::Person => IconName::User,
        Kind::Family => IconName::Users,
        Kind::Place => IconName::MapPin,
        Kind::Event => IconName::Calendar,
        Kind::Source => IconName::FileText,
        Kind::Citation => IconName::Link,
        Kind::Repository => IconName::Folder,
        Kind::Media => IconName::Image,
        Kind::Note => IconName::File,
        Kind::Task => IconName::SquareCheck,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui::{Context, Offscreen};

    #[test]
    #[ignore = "run manually to time GEDCOM conversion and native loading"]
    fn benchmark_rinaldi_gedcom() -> Result<()> {
        use std::{fs, time::Instant};

        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../benchmarks/famiglia-rinaldi/Rinaldi-1552.ged");
        let temp = tempfile::tempdir()?;
        for run in 1..=5 {
            let path = temp.path().join(format!("Rinaldi-{run}.oftree"));
            let mut app = Desktop::new()?;
            app.library = Default::default();
            app.generations = ENTIRE_TREE;
            let fonts = native_fonts();
            let mut surface = Offscreen::with_fonts(1320., 850., 1., &fonts)?;
            let mut context = Context::new(Theme::light());

            let start = Instant::now();
            let (store, report) = Store::convert(&fixture, &path)?;
            let converted = start.elapsed();
            assert_eq!((report.people, report.families), (992, 244));
            assert!(report.warnings.is_empty(), "{:?}", report.warnings);
            app.replace(Some(store))?;
            let layout = start.elapsed();
            context.frame(&mut surface, &mut app);
            let first_frame = start.elapsed();

            let graph = &app.tree.as_ref().unwrap().graph;
            let (visible, truncated) = (graph.people.len(), graph.truncated);
            assert_eq!(visible, report.people);
            assert_eq!(graph.families.len(), report.families);
            assert!(!truncated);
            assert_eq!(
                crate::tree_layout::arrange(graph).people.len(),
                report.people
            );
            app.replace(None)?;
            assert!(app.store.is_none());

            let mut reopen_surface = Offscreen::with_fonts(1320., 850., 1., &fonts)?;
            let mut reopen_context = Context::new(Theme::light());
            let reopen_start = Instant::now();
            app.handle_file(FileAction::Open, &path)?;
            let reopened = reopen_start.elapsed();
            reopen_context.frame(&mut reopen_surface, &mut app);
            let reopen_frame = reopen_start.elapsed();
            assert_eq!(app.summary.as_ref().unwrap().counts["person"], 992);
            assert_eq!(app.tree.as_ref().unwrap().graph.people.len(), 992);

            println!(
                "run={run} records={} visible={visible} truncated={truncated} convert_ms={:.2} \
                 layout_ms={:.2} first_frame_ms={:.2} reopen_ms={:.2} reopen_frame_ms={:.2}",
                report.records,
                converted.as_secs_f64() * 1000.,
                layout.as_secs_f64() * 1000.,
                first_frame.as_secs_f64() * 1000.,
                reopened.as_secs_f64() * 1000.,
                reopen_frame.as_secs_f64() * 1000.,
            );
            app.replace(None)?;
            if run == 1 {
                if let Some(output) = std::env::var_os("ADELASIA_BENCHMARK_TREE") {
                    let mut destination = fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(output)?;
                    std::io::copy(&mut fs::File::open(&path)?, &mut destination)?;
                }
            }
        }
        Ok(())
    }

    #[test]
    fn entire_tree_includes_people_outside_the_focus_branch() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let mut store = Store::create(&temp.path().join("Disconnected.oftree"))?;
        let report = store.import_bytes(NATIVE_SAMPLE)?;
        let unlinked = store.save(Entity::new("", Kind::Person, "Unlinked Person"))?;

        let mut app = Desktop::new()?;
        app.library = Default::default();
        app.replace(Some(store))?;
        let focused = app.tree.as_ref().unwrap();
        assert!(!focused
            .graph
            .people
            .iter()
            .any(|person| person.id == unlinked.id));

        app.generations = ENTIRE_TREE;
        app.rebuild_tree()?;
        let entire = &app.tree.as_ref().unwrap().graph;
        assert_eq!(entire.people.len(), report.people + 1);
        assert!(entire.people.iter().any(|person| person.id == unlinked.id));
        assert_eq!(
            crate::tree_layout::arrange(entire).people.len(),
            entire.people.len()
        );
        Ok(())
    }

    #[test]
    fn paths_preserve_previous_conversions_and_exports() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let ged = dir.path().join("Demo.GED");
        std::fs::write(&ged, NATIVE_SAMPLE)?;
        let mut app = Desktop::new()?;
        app.open_by_path(&ged)?;
        let first = app.summary.as_ref().unwrap().path.clone();
        app.open_by_path(&ged)?;
        assert_ne!(app.summary.as_ref().unwrap().path, first);
        app.open_by_path(&first)?;
        let v7 = app.export_beside_tree(Version::V7)?;
        let old = app.export_beside_tree(Version::V551)?;
        assert_ne!(v7.parent(), old.parent());
        assert!(v7.is_file() && old.is_file());
        app.open_by_path(&v7)?;
        assert_eq!(app.summary.as_ref().unwrap().counts["person"], 19);
        Ok(())
    }

    #[test]
    fn library_converts_without_overwriting() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("import.ged");
        let out = dir.path().join("converted.oftree");
        std::fs::write(&source, NATIVE_SAMPLE)?;
        let mut app = Desktop::new()?;
        app.home = true;
        let mut surface = Offscreen::with_fonts(1150., 730., 1., &native_fonts())?;
        let mut context = Context::new(Theme::light());
        context.frame(&mut surface, &mut app);
        if let Some(path) = std::env::var_os("ADELASIA_VIEW_PREVIEWS") {
            let shot = surface.snapshot();
            let rgba = shot
                .pixels
                .iter()
                .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8])
                .collect::<Vec<_>>();
            image::save_buffer(
                Path::new(&path).join("library.png"),
                &rgba,
                shot.width,
                shot.height,
                image::ColorType::Rgba8,
            )?;
        }
        for &(lang, _) in crate::locale::LANGS {
            crate::locale::set(lang);
            context.frame(&mut surface, &mut app);
        }
        crate::locale::set(0);
        app.handle_file(FileAction::Convert, &source)?;
        app.handle_file(FileAction::ConvertTo, &dir.path().join("converted"))?;
        assert!(out.is_file());
        assert!(!app.home);
        assert_eq!(app.summary.as_ref().unwrap().counts["person"], 19);
        app.handle_file(FileAction::Convert, &source)?;
        assert!(app.handle_file(FileAction::ConvertTo, &out).is_err());
        assert_eq!(std::fs::read(source)?, NATIVE_SAMPLE);
        assert!(app
            .handle_file(FileAction::Export(Version::V7), &out)
            .is_err());
        for version in [Version::V551, Version::V7] {
            let ged = dir.path().join("export.ged");
            app.handle_file(FileAction::Export(version), &ged)?;
            let tmp = tempfile::tempdir()?;
            let mut fresh = Store::create(&tmp.path().join("roundtrip.oftree"))?;
            let report = fresh.import_path(&ged)?;
            assert_eq!((report.people, report.families), (19, 7));
        }
        if let Some(path) = std::env::var_os("ADELASIA_VIEW_PREVIEWS") {
            let sample = Path::new(&path).join("WikiDemo.oftree");
            if !sample.exists() {
                app.handle_file(FileAction::SaveSample, &sample)?;
            }
        }
        Ok(())
    }
    #[test]
    fn native_chart_renders_and_writes_optional_preview() -> Result<()> {
        let mut app = Desktop::new()?;
        let directory = tempfile::tempdir()?;
        app.handle_file(
            FileAction::SaveSample,
            &directory.path().join("Valdieri.oftree"),
        )?;
        let id = app
            .tree
            .as_ref()
            .and_then(|scene| {
                scene
                    .graph
                    .people
                    .iter()
                    .find(|person| person.title == "Bianca Belli")
            })
            .unwrap()
            .id
            .clone();
        let person = app.store.as_ref().unwrap().get(&id)?.unwrap();
        app.select(person)?;
        app.center(&id)?;
        let mut surface = Offscreen::new(1440., 900., 1.)?;
        let mut context = Context::new(Theme {
            accent: Color::hex(LIGHT_ACCENT),
            ..Theme::light()
        });
        context.frame(&mut surface, &mut app);
        let snapshot = surface.snapshot();
        assert_eq!((snapshot.width, snapshot.height), (1440, 900));
        let ink = snapshot
            .pixels
            .iter()
            .filter(|&&pixel| pixel & 0x00ff_ffff == 0x4c8791)
            .count();
        if let Some(path) = std::env::var_os("ADELASIA_NATIVE_PREVIEW") {
            let pixels = snapshot
                .pixels
                .iter()
                .flat_map(|&pixel| {
                    [
                        (pixel >> 16) as u8,
                        (pixel >> 8) as u8,
                        pixel as u8,
                        (pixel >> 24) as u8,
                    ]
                })
                .collect::<Vec<_>>();
            image::save_buffer(
                path,
                &pixels,
                snapshot.width,
                snapshot.height,
                image::ColorType::Rgba8,
            )?;
        }
        assert!(
            ink > 40,
            "the native chart should draw distinct family connections"
        );
        Ok(())
    }

    #[test]
    fn native_register_and_tree_share_the_saved_portrait() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let tree_path = directory.path().join("Valdieri.oftree");
        let photo_path = directory.path().join("Ritratto.png");
        let replacement_path = directory.path().join("Nuovo ritratto.png");
        image::RgbaImage::from_pixel(120, 120, image::Rgba([32, 90, 130, 255]))
            .save(&photo_path)?;
        image::RgbaImage::from_pixel(120, 120, image::Rgba([181, 90, 45, 255]))
            .save(&replacement_path)?;
        let mut app = Desktop::new()?;
        app.handle_file(FileAction::SaveSample, &tree_path)?;
        app.switch(View::Records(Kind::Person))?;
        assert_eq!(app.record_page.total, 19);
        app.query = "Lidia Valdieri".to_owned();
        app.refresh_records(Kind::Person)?;
        let person = app.record_page.rows[0].clone();
        app.select(person.clone())?;
        app.handle_file(FileAction::Attach, &photo_path)?;
        app.center(&person.id)?;
        let old_portrait = app.tree.as_ref().unwrap().graph.details[&person.id]
            .portrait
            .clone();
        app.handle_file(FileAction::Portrait, &replacement_path)?;
        let graph = &app.tree.as_ref().unwrap().graph;
        assert_eq!(graph.focus_id, person.id);
        assert!(graph.details[&person.id].portrait.is_some());
        assert_ne!(graph.details[&person.id].portrait, old_portrait);
        assert_eq!(graph.people.len(), 19);
        app.writable()?.history(false)?;
        app.refresh()?;
        assert_eq!(
            app.tree.as_ref().unwrap().graph.details[&person.id].portrait,
            old_portrait
        );
        Ok(())
    }

    #[test]
    fn exploration_views_open_and_generate_a_localized_pdf() -> Result<()> {
        let mut app = Desktop::new()?;
        let mut surface = Offscreen::with_fonts(1150., 730., 1., &native_fonts())?;
        let mut context = Context::new(Theme::light());
        for &(section, _, _) in native_explore::VIEWS {
            app.switch(View::Visual(section))?;
            context.frame(&mut surface, &mut app);
            assert!(app.error.is_empty(), "{}: {}", section as u8, app.error);
            if let Some(path) = std::env::var_os("ADELASIA_VIEW_PREVIEWS") {
                let shot = surface.snapshot();
                let rgba = shot
                    .pixels
                    .iter()
                    .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8])
                    .collect::<Vec<_>>();
                image::save_buffer(
                    Path::new(&path).join(format!("view-{}.png", section as u8)),
                    &rgba,
                    shot.width,
                    shot.height,
                    image::ColorType::Rgba8,
                )?;
            }
        }
        let report = crate::macos_platform::report_pdf(&serde_json::json!({
            "title": "Łódź, Þórshöfn, Göteborg", "rows": [["Persone", "Élodie · Jiří"]],
            "photos": [], "chart": "", "accent": 0x5279a9,
        }));
        assert!(report.starts_with(b"%PDF-"));
        assert!(report.len() > 900);
        Ok(())
    }

    #[test]
    #[ignore = "set ADELASIA_MODEL_TEST to a local DDColor Core ML package"]
    fn local_model_runner() -> Result<()> {
        let path = std::env::var_os("ADELASIA_MODEL_TEST").ok_or("Missing ADELASIA_MODEL_TEST")?;
        let root = tempfile::tempdir()?;
        let input = root.path().join("original.png");
        let output = root.path().join("color.png");
        image::GrayImage::from_fn(160, 96, |x, y| {
            let luma = if x < 82 { x + y } else { (x + 2 * y) / 2 };
            image::Luma([(luma % 256) as u8])
        })
        .save(&input)?;
        crate::macos_platform::apply_photo_model(Path::new(&path), &input, &output)?;
        let image = image::open(output)?.into_rgb8();
        assert_eq!(image.dimensions(), (160, 96));
        assert!(image
            .pixels()
            .any(|pixel| pixel.0[0].abs_diff(pixel.0[2]) > 5));
        Ok(())
    }
}

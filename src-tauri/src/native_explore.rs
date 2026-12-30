use crate::locale::tr;
use crate::{
    explore::{self, Data, Group, MapPoint, Report, Rule, SavedSearches, SmartFilter, REPORTS},
    globe::{Globe, GLOBE_TAG},
    macos_platform::{self, MapHost},
    paper,
    photo_tools::Photos,
    report_language,
    store::{Result, Store},
    visual_chart::{Chart, ChartKind, ChartStyle, Point, CHARTS},
};
use cpui::{Color, Font, Frame, IconName, Rect, Sizing, Ui};
use genealogy_core::model::{Entity, Kind};

pub const CHART_TAG: u32 = 21;
pub const MAP_TAG: u32 = 22;
pub const TIMELINE_TAG: u32 = 24;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Charts,
    Timeline,
    Reports,
    Statistics,
    Filters,
    Map,
    Globe,
    Photo,
    Wiki,
    Duplicates,
    Book,
}

pub const VIEWS: &[(Section, &str, IconName)] = &[
    (Section::Duplicates, "Duplicati", IconName::Users),
    (Section::Book, "Libro di famiglia", IconName::Files),
    (Section::Wiki, "Wiki", IconName::FileText),
    (Section::Charts, "Grafici", IconName::GitBranch),
    (Section::Timeline, "Cronologia", IconName::Calendar),
    (Section::Map, "Mappe", IconName::MapPin),
    (Section::Globe, "Globo", IconName::Globe),
    (Section::Statistics, "Statistiche", IconName::ListOrdered),
    (Section::Reports, "Rapporti", IconName::FileText),
    (Section::Filters, "Filtri e gruppi", IconName::Search),
    (Section::Photo, "Laboratorio foto", IconName::Image),
];

const EVENTS: &[(&str, &str)] = &[
    ("", "Tutti gli eventi"),
    ("BIRT", "Nascite"),
    ("MARR", "Matrimoni"),
    ("DEAT", "Decessi"),
    ("BURI", "Sepolture"),
    ("RESI", "Residenze"),
    ("EMIG", "Emigrazioni"),
    ("IMMI", "Immigrazioni"),
];
const METRICS: &[(&str, &str)] = &[
    ("count", "Numero di eventi"),
    ("age", "Età media all’evento"),
];
const MAP_STYLES: &[(i32, &str)] = &[(0, "Segnaposto"), (1, "Densità"), (2, "Satellite")];
const LEVELS: &[(usize, &str)] = &[
    (2, "2 generazioni"),
    (4, "4 generazioni"),
    (6, "6 generazioni"),
    (8, "8 generazioni"),
];
const COLORS: &[(u32, &str)] = &[
    (0x5279a9, "Blu ardesia"),
    (0x8c597c, "Malva"),
    (0x3f896f, "Verde"),
    (0x915e37, "Rame"),
];

pub enum Action {
    Merge(String, String),
    SaveWiki(Box<Entity>),
    Open(String),
    EditPlace(String),
    OpenPhoto,
    OpenModel(bool),
    Save(Output),
    Preferences,
}

pub struct Output {
    pub stem: &'static str,
    pub extension: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
struct Timeline {
    events: Vec<String>,
    counts: Vec<(i32, usize)>,
    event: &'static str,
    from: String,
    to: String,
}
pub struct Workspace {
    data: Data,
    wiki: crate::wiki::Wiki,
    duplicates: crate::duplicates::Review,
    root: String,
    other: String,
    family: String,
    chart_kind: ChartKind,
    chart: Chart,
    style: ChartStyle,
    levels: usize,
    chart_edit: bool,
    drag: Option<(Point, Option<usize>)>,
    chart_moved: bool,
    renamed: String,
    columns: usize,
    rows: usize,
    report: Report,
    stats: Option<Report>,
    distribution: crate::statistics::Distribution,
    report_rows: Vec<(String, String)>,
    stats_rows: Vec<(String, String)>,
    coat: bool,
    include_chart: bool,
    include_photo: bool,
    report_heading: String,
    report_tone: u32,
    report_language: Option<usize>,
    today: String,
    pub searches: SavedSearches,
    filter: SmartFilter,
    hits: Vec<String>,
    group: Option<usize>,
    timeline: Timeline,
    map_host: MapHost,
    pub online: bool,
    map_mode: i32,
    map_event: &'static str,
    map_measure: &'static str,
    map_from: String,
    map_to: String,
    points: Vec<MapPoint>,
    map_json: Vec<u8>,
    map_selection: String,
    migration: bool,
    globe: Globe,
    pub photos: Photos,
    attachment: String,
    message: String,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            data: Data::new(vec![]),
            wiki: Default::default(),
            duplicates: Default::default(),
            root: String::new(),
            other: String::new(),
            family: String::new(),
            chart_kind: ChartKind::Hourglass,
            chart: Chart::default(),
            style: ChartStyle::default(),
            levels: 4,
            chart_edit: false,
            drag: None,
            chart_moved: false,
            renamed: String::new(),
            columns: 1,
            rows: 1,
            report: Report::Person,
            stats: None,
            distribution: Default::default(),
            report_rows: Vec::new(),
            stats_rows: Vec::new(),
            coat: true,
            include_chart: false,
            include_photo: true,
            report_heading: String::new(),
            report_tone: COLORS[0].0,
            report_language: None,
            today: month_day(),
            searches: SavedSearches::default(),
            filter: SmartFilter {
                name: String::new(),
                kind: Kind::Person,
                any: false,
                rules: vec![Rule {
                    field: "text".into(),
                    terms: String::new(),
                }],
            },
            hits: Vec::new(),
            group: None,
            timeline: Timeline::default(),
            map_host: MapHost::default(),
            online: false,
            map_mode: 0,
            map_event: "BIRT",
            map_measure: "count",
            map_from: String::new(),
            map_to: String::new(),
            points: Vec::new(),
            map_json: vec![b'[', b']'],
            map_selection: String::new(),
            migration: false,
            globe: Globe::default(),
            photos: Photos::default(),
            attachment: String::new(),
            message: String::new(),
        }
    }
}

impl Workspace {
    pub fn replace_data(&mut self, data: Vec<Entity>, focus: &str) {
        self.data = Data::new(data);
        self.wiki.invalidate();
        self.duplicates.reset(&self.data);
        if self
            .data
            .get(focus)
            .is_some_and(|row| row.kind == Kind::Person)
        {
            self.root = focus.into();
        } else if self.data.get(&self.root).is_none() {
            self.root = self
                .data
                .rows(Kind::Person)
                .next()
                .map(|row| row.id.clone())
                .unwrap_or_default();
        }
        if self.data.get(&self.other).is_none() {
            self.other = self
                .data
                .rows(Kind::Person)
                .find(|row| row.id != self.root)
                .map(|row| row.id.clone())
                .unwrap_or_default();
        }
        if self.data.get(&self.family).is_none() {
            self.family.clear();
        }
        self.rebuild_chart();
        self.rebuild_report();
        self.rebuild_statistics();
        self.rebuild_timeline();
        self.rebuild_points();
        self.rebuild_hits();
    }

    pub fn language_changed(&mut self) {
        self.rebuild_report();
        self.rebuild_statistics();
        self.rebuild_points();
    }

    fn rebuild_chart(&mut self) {
        self.chart = Chart::make(
            &self.data,
            self.chart_kind,
            &self.root,
            &self.other,
            self.levels,
        );
        self.style.pan = Point::default();
        self.style.zoom = 1.;
    }

    fn rebuild_report(&mut self) {
        let other = if self.report == Report::Family {
            &self.family
        } else {
            &self.other
        };
        self.report_rows = explore::report_rows(
            &self.data,
            self.report,
            &self.root,
            other,
            &self.today,
            self.report_language
                .unwrap_or_else(report_language::interface_language),
        );
    }

    fn rebuild_hits(&mut self) {
        self.hits = if let Some(group) = self
            .group
            .and_then(|number| self.searches.groups.get(number))
        {
            group
                .ids
                .iter()
                .filter(|id| self.data.get(id).is_some())
                .cloned()
                .collect()
        } else {
            explore::search(&self.data, &self.filter)
                .into_iter()
                .map(|row| row.id.clone())
                .collect()
        };
    }

    fn rebuild_points(&mut self) {
        self.globe.route = if self.migration {
            explore::migration(&self.data, &self.root, &self.map_from, &self.map_to)
        } else {
            Vec::new()
        };
        self.points = explore::map_points(
            &self.data,
            self.map_event,
            self.map_measure,
            &self.map_from,
            &self.map_to,
        );
        self.map_json =
            serde_json::to_vec(&self.points).expect("map points contain valid coordinates");
        if !self
            .points
            .iter()
            .any(|point| point.id == self.map_selection)
        {
            self.map_selection.clear();
        }
    }

    fn rebuild_timeline(&mut self) {
        let event_kind = self.timeline.event;
        let low = self.timeline.from.parse::<i32>().unwrap_or(i32::MIN);
        let high = self.timeline.to.parse::<i32>().unwrap_or(i32::MAX);
        let mut events = self
            .data
            .rows(Kind::Event)
            .filter(|event| event_kind.is_empty() || event.data.event_type == event_kind)
            .filter_map(|event| {
                let year = explore::year(&event.data.date)?;
                (low..=high).contains(&year).then_some((year, event))
            })
            .collect::<Vec<_>>();
        events.sort_by_key(|(year, event)| {
            (*year, genealogy_core::date::ordering_key(&event.data.date))
        });
        let mut counts = std::collections::BTreeMap::new();
        for (year, _) in &events {
            *counts.entry(*year).or_insert(0) += 1;
        }
        self.timeline.counts = counts.into_iter().collect();
        self.timeline.events = events.into_iter().map(|(_, row)| row.id.clone()).collect();
    }

    pub fn hide_map(&self) {
        self.map_host.hide();
    }

    pub fn paint(&mut self, tag: u32, frame: &mut Frame<'_>, rect: Rect, dark: bool) {
        match tag {
            CHART_TAG => self
                .chart
                .draw(frame, rect, &self.style, self.chart_kind, dark),
            GLOBE_TAG => self
                .globe
                .draw(frame, rect, &self.points, dark, self.migration),
            MAP_TAG => {
                frame.rect(rect, Color::hex(if dark { 0x18202d } else { 0xf0f4fa }));
                if self.online {
                    self.map_host
                        .show(rect, &self.map_json, self.map_mode, &self.map_selection);
                }
            }
            crate::statistics::TAG => self.distribution.draw(frame, rect, dark),
            TIMELINE_TAG => self.draw_timeline(frame, rect, dark),
            _ => {}
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui<'_>,
        section: Section,
        store: Option<&Store>,
    ) -> Option<Action> {
        ui.column()
            .fill()
            .p(14)
            .gap(10)
            .children(|ui| match section {
                Section::Charts => self.charts(ui),
                Section::Duplicates => self.duplicates.show(ui, &self.data, store.is_some()),
                Section::Book | Section::Wiki => self.wiki.show(
                    ui,
                    &self.data,
                    &mut self.root,
                    store,
                    section == Section::Book,
                ),
                Section::Timeline => self.timeline(ui),
                Section::Reports => self.reports(ui, store),
                Section::Statistics => self.statistics(ui),
                Section::Filters => self.filters(ui, store.is_some()),
                Section::Map | Section::Globe => {
                    self.maps(ui, section == Section::Globe, store.is_some())
                }
                Section::Photo => self.photo_workshop(ui, store),
            })
    }

    fn person_controls(&mut self, ui: &mut Ui<'_>, second: bool) -> bool {
        let people = self
            .data
            .rows(Kind::Person)
            .map(|person| (person.id.clone(), person.title.as_str()))
            .collect::<Vec<_>>();
        let mut changed = ui
            .select(&mut self.root, &people)
            .w(173)
            .disabled(people.is_empty())
            .changed();
        if second {
            changed |= ui
                .select(&mut self.other, &people)
                .w(173)
                .disabled(people.is_empty())
                .changed();
        }
        changed
    }

    fn charts(&mut self, ui: &mut Ui<'_>) -> Option<Action> {
        ui.heading(tr("Grafici genealogici"));
        let mut rebuild = false;
        ui.row().w_fill().gap(6).children(|ui| {
            rebuild |= ui
                .select(&mut self.chart_kind, &crate::locale::options(CHARTS))
                .w(148)
                .changed();
            rebuild |= self.person_controls(
                ui,
                matches!(self.chart_kind, ChartKind::Double | ChartKind::Kinship),
            );
            rebuild |= ui
                .select(&mut self.levels, &crate::locale::options(LEVELS))
                .w(116)
                .changed();
        });
        if rebuild {
            self.rebuild_chart();
        }
        let mut output = None;
        ui.row().w_fill().gap(6).children(|ui| {
            ui.checkbox(&mut self.chart_edit, tr("Modifica grafico"));
            ui.checkbox(&mut self.style.show_dates, tr("Date"));
            if ui
                .button(tr("Inquadra"))
                .small()
                .icon(IconName::Locate)
                .clicked()
            {
                self.style.pan = Point::default();
                self.style.zoom = 1.;
            }
            ui.spacer();
            let trigger = ui
                .button(tr("Esporta e stampa"))
                .small()
                .icon(IconName::Download)
                .response();
            let action = ui
                .dropdown_menu(&trigger)
                .children(|ui| {
                    if ui.menu_item(tr("Esporta SVG")).clicked() {
                        return Some("svg");
                    }
                    if ui.menu_item(tr("Salva PDF")).clicked() {
                        return Some("pdf");
                    }
                    ui.menu_item(tr("Stampa PDF")).clicked().then_some("print")
                })
                .flatten();
            let title = CHARTS
                .iter()
                .find(|(kind, _)| *kind == self.chart_kind)
                .map_or("Adelasia", |(_, label)| *label);
            match action {
                Some("svg") => {
                    output = Some(Action::Save(Output {
                        stem: "Grafico",
                        extension: "svg",
                        bytes: self
                            .chart
                            .svg(&self.style, title, self.chart_kind)
                            .into_bytes(),
                    }))
                }
                Some("pdf") => {
                    output = Some(Action::Save(Output {
                        stem: "Grafico",
                        extension: "pdf",
                        bytes: self.chart.pdf(&self.style, title, self.columns, self.rows),
                    }))
                }
                Some("print")
                    if !macos_platform::print_pdf(&self.chart.pdf(
                        &self.style,
                        title,
                        self.columns,
                        self.rows,
                    )) =>
                {
                    self.message = "Stampa annullata o non disponibile.".into()
                }
                _ => {}
            }
        });
        if self.chart_edit {
            ui.row().w_fill().gap(7).children(|ui| {
                ui.text(tr("Carattere")).text_sm().muted();
                ui.slider(&mut self.style.font, 8. ..=20.).w(70);
                ui.select(&mut self.style.color, &crate::locale::options(COLORS))
                    .w(110);
                ui.text(tr("Pagine")).text_sm().muted();
                ui.select(
                    &mut self.columns,
                    &[(1, "1 col."), (2, "2 col."), (3, "3 col."), (4, "4 col.")],
                )
                .w(75);
                ui.select(
                    &mut self.rows,
                    &[
                        (1, "1 riga"),
                        (2, "2 righe"),
                        (3, "3 righe"),
                        (4, "4 righe"),
                    ],
                )
                .w(75);
            });
            if !self.style.selected.is_empty() {
                ui.row().w_fill().gap(7).children(|ui| {
                    if ui
                        .text_input(&mut self.renamed)
                        .placeholder(tr("Testo del nodo selezionato"))
                        .w_fill()
                        .changed()
                    {
                        self.style
                            .labels
                            .insert(self.style.selected.clone(), self.renamed.clone());
                    }
                    if ui.button(tr("Nascondi nodo")).small().clicked() {
                        self.style
                            .hidden
                            .insert(std::mem::take(&mut self.style.selected));
                    }
                    if ui
                        .button(tr("Mostra tutti"))
                        .small()
                        .disabled(self.style.hidden.is_empty())
                        .clicked()
                    {
                        self.style.hidden.clear();
                    }
                });
            }
        }
        if !self.message.is_empty() {
            ui.text(tr(&self.message)).muted();
        }
        if self.chart.nodes.is_empty() {
            ui.text(tr(
                "Nessuna parentela da visualizzare per le persone selezionate.",
            ))
            .muted();
            return output;
        }
        let response = ui
            .custom_area(CHART_TAG, Sizing::FILL, Sizing::FILL)
            .opaque()
            .track_pointer()
            .aria_label(tr("Grafico genealogico interattivo"))
            .response();
        ui.grab(&response);
        let rect = response.rect();
        let pointer = ui.input().pointer.map(|(x, y)| Point { x, y });
        if let Some(pinch) = ui.pinch_on(&response) {
            self.style.zoom = (self.style.zoom * pinch.factor).clamp(0.3, 10.);
        }
        if response.pressed() && ui.input().down {
            if let Some(pointer) = pointer {
                if let Some((previous, node)) = self.drag {
                    if (pointer.x - previous.x).hypot(pointer.y - previous.y) > 0.3 {
                        self.chart_moved = true;
                    }
                    self.chart
                        .drag(rect, previous, pointer, &mut self.style, node);
                    self.drag = Some((pointer, node));
                } else {
                    self.chart_moved = false;
                    let hit = self.chart.hit(rect, pointer, &self.style);
                    self.drag = Some((pointer, if self.chart_edit { hit } else { None }));
                }
            }
        } else {
            self.drag = None;
        }
        if response.clicked() && !self.chart_moved {
            if let Some(index) = pointer.and_then(|point| self.chart.hit(rect, point, &self.style))
            {
                let node = &self.chart.nodes[index];
                self.style.selected.clone_from(&node.id);
                self.renamed = self
                    .style
                    .labels
                    .get(&node.id)
                    .unwrap_or(&node.name)
                    .clone();
                if response.double_clicked() && !self.chart_edit {
                    return Some(Action::Open(node.id.clone()));
                }
            }
        }
        output
    }

    fn timeline(&mut self, ui: &mut Ui<'_>) -> Option<Action> {
        ui.heading(tr("Cronologia degli eventi"));
        let changed = ui.row().w_fill().gap(8).children(|ui| {
            let mut changed = ui
                .select(&mut self.timeline.event, &crate::locale::options(EVENTS))
                .w(145)
                .changed();
            changed |= ui
                .text_input(&mut self.timeline.from)
                .placeholder(tr("Dal (anno)"))
                .w(95)
                .changed();
            changed |= ui
                .text_input(&mut self.timeline.to)
                .placeholder(tr("Al (anno)"))
                .w(95)
                .changed();
            changed
        });
        if changed {
            self.rebuild_timeline();
        }
        if self.timeline.events.is_empty() {
            ui.text(tr("Nessun evento datato per questo intervallo."))
                .muted();
        }
        ui.custom_area(TIMELINE_TAG, Sizing::FILL, 140)
            .opaque()
            .aria_label(tr("Distribuzione degli eventi per anno"));
        let mut action = None;
        ui.list(self.timeline.events.len())
            .row_height(34)
            .fill()
            .show(|ui, index| {
                let id = &self.timeline.events[index];
                if let Some(event) = self.data.get(id) {
                    let description = format!(
                        "{} · {} · {}",
                        crate::person_edit::display_date(&event.data.date),
                        tr(explore::event_name(&event.data.event_type)),
                        self.data.name(&event.data.owner_id)
                    );
                    if ui.button(description).w_fill().ghost().clicked() {
                        action = Some(Action::Open(id.clone()));
                    }
                }
            });
        action
    }

    fn draw_timeline(&self, frame: &mut Frame<'_>, rect: Rect, dark: bool) {
        let background = Color::hex(if dark { 0x192331 } else { 0xf0f5fb });
        let color = Color::hex(if dark { 0x96bee9 } else { 0x335d91 });
        frame.rect(rect, background);
        let counts = &self.timeline.counts;
        if let (Some(&(first, _)), Some(&(last, _))) = (counts.first(), counts.last()) {
            let span = (last - first).max(1) as f32;
            let peak = counts.iter().map(|(_, count)| *count).max().unwrap_or(1) as f32;
            for &(year, count) in counts {
                let x = rect.x + 19. + (year - first) as f32 / span * (rect.w - 39.);
                let h = count as f32 / peak * (rect.h - 52.);
                frame.rounded(Rect::new(x - 2., rect.bottom() - 31. - h, 5., h), 2., color);
            }
            frame.text(
                Font::ui(12.),
                (rect.x + 13., rect.bottom() - 9.),
                &first.to_string(),
                color,
                rect,
            );
            frame.text(
                Font::ui(12.),
                (rect.right() - 45., rect.bottom() - 9.),
                &last.to_string(),
                color,
                rect,
            );
        }
    }

    fn reports(&mut self, ui: &mut Ui<'_>, store: Option<&Store>) -> Option<Action> {
        ui.heading(tr("Rapporti"));
        let options = REPORTS
            .iter()
            .map(|&(kind, label, _)| (kind, tr(label)))
            .collect::<Vec<_>>();
        let mut refresh = false;
        ui.row().w_fill().gap(7).children(|ui| {
            refresh |= ui.select(&mut self.report, &options).w(180).changed();
            if matches!(
                self.report,
                Report::Person
                    | Report::Analysis
                    | Report::Narrative
                    | Report::Kinship
                    | Report::Family
                    | Report::Descendants
            ) {
                refresh |= self.person_controls(ui, self.report == Report::Kinship);
            }
        });
        if self.report == Report::Family {
            let mut families = vec![(String::new(), tr("Nuclei della persona"))];
            families.extend(
                self.data
                    .rows(Kind::Family)
                    .map(|family| (family.id.clone(), family.title.as_str())),
            );
            refresh |= ui.select(&mut self.family, &families).w(228).changed();
        }
        if refresh {
            self.rebuild_report();
        }
        let mut action = None;
        ui.row().w_fill().gap(7).children(|ui| {
            ui.text_input(&mut self.report_heading)
                .placeholder(tr("Titolo personalizzato"))
                .w_fill();
            let mut language = self
                .report_language
                .unwrap_or_else(report_language::interface_language);
            if ui
                .select(&mut language, report_language::LANGUAGES)
                .w(125)
                .changed()
            {
                self.report_language = Some(language);
                self.rebuild_report();
            }
            ui.select(&mut self.report_tone, &crate::locale::options(COLORS))
                .w(110);
        });
        let locale = self
            .report_language
            .unwrap_or_else(report_language::interface_language);
        let rows = &self.report_rows;
        ui.row().w_fill().gap(8).children(|ui| {
            ui.checkbox(&mut self.coat, tr("Stemma"));
            ui.checkbox(&mut self.include_photo, tr("Foto"));
            ui.checkbox(&mut self.include_chart, tr("Grafico"));
            ui.spacer();
            let trigger = ui.button(tr("Esporta e stampa")).icon(IconName::Download).small().response();
            let chosen = ui.dropdown_menu(&trigger).children(|ui| {
                ["HTML", "CSV", "PDF", "Stampa"].into_iter().find(|&label| ui.menu_item(tr(label)).clicked())
            }).flatten();
            let Some(chosen) = chosen else { return; };
            let name = REPORTS.iter().find(|(kind, _, _)| *kind == self.report).map_or("Rapporto", |(_, it, _)| *it);
            let title = if self.report_heading.trim().is_empty() { report_language::label(name, locale) } else { self.report_heading.trim() };
            if chosen == "CSV" {
                action = Some(Action::Save(Output { stem: "Rapporto", extension: "csv", bytes: paper::csv(rows).into_bytes() }));
                return;
            }
            use base64::{engine::general_purpose::STANDARD, Engine};
            let mut photos = Vec::new();
            if self.coat { photos.push(STANDARD.encode(include_bytes!("../icons/icon.png"))); }
            if self.include_photo && matches!(self.report, Report::Person | Report::Analysis | Report::Narrative) {
                if let Some(photo) = store.and_then(|store| store.person_portrait(&self.root).ok()).flatten() {
                    if let Some(base64) = photo.strip_prefix("data:image/png;base64,") { photos.push(base64.to_owned()); }
                }
            }
            let chart = self.include_chart.then(|| Chart::make(&self.data, ChartKind::Hourglass, &self.root, "", 3));
            let (extension, bytes) = if chosen == "HTML" {
                let mut decoration = String::new();
                for photo in &photos {
                    decoration.push_str(&format!(r#"<img alt="" src="data:image/png;base64,{photo}">"#));
                }
                if let Some(chart) = chart { decoration.push_str(&chart.svg(&ChartStyle::default(), title, ChartKind::Hourglass)); }
                ("html", paper::html(report_language::code(locale), title, "Adelasia", rows, &decoration, self.report_tone).into_bytes())
            } else {
                let chart = chart.map(|chart| STANDARD.encode(chart.pdf(&ChartStyle::default(), title, 1, 1))).unwrap_or_default();
                let bytes = macos_platform::report_pdf(&serde_json::json!({
                    "title": title, "rows": rows, "photos": photos, "chart": chart, "accent": self.report_tone,
                }));
                if bytes.is_empty() {
                    self.message = "Impossibile creare il PDF.".into();
                    return;
                }
                ("pdf", bytes)
            };
            if chosen == "Stampa" {
                if !macos_platform::print_pdf(&bytes) { self.message = "Stampa annullata o non disponibile.".into(); }
            } else {
                action = Some(Action::Save(Output { stem: "Rapporto", extension, bytes }));
            }
        });
        if !self.message.is_empty() {
            ui.text(tr(&self.message)).muted();
        }
        table(ui, rows, false);
        action
    }

    fn rebuild_statistics(&mut self) {
        if let Some(report) = self.stats {
            self.stats_rows = explore::report_rows(
                &self.data,
                report,
                "",
                "",
                "",
                report_language::interface_language(),
            );
        } else {
            self.distribution.update(&self.data)
        }
    }
    fn statistics(&mut self, ui: &mut Ui<'_>) -> Option<Action> {
        let options = [
            (None, "Per anno"),
            (Some(Report::Statistics), "Statistiche vitali"),
            (Some(Report::GivenNames), "Distribuzione nomi"),
            (Some(Report::Surnames), "Distribuzione cognomi"),
            (Some(Report::Status), "Stato ricerca"),
        ];
        let mut output = None;
        ui.row().w_fill().gap(6).children(|ui| {
            if ui
                .select(&mut self.stats, &crate::locale::options(&options))
                .w(176)
                .changed()
            {
                self.rebuild_statistics();
            }
            if self.stats.is_none() {
                self.distribution.controls(ui, &self.data);
            }
            ui.spacer();
            if self.stats.is_none() && ui.button(tr("Salva SVG")).small().clicked() {
                output = Some(("svg", self.distribution.svg()));
            }
            if ui.button(tr("Esporta CSV")).small().clicked() {
                output = Some((
                    "csv",
                    if self.stats.is_some() {
                        paper::csv(&self.stats_rows)
                    } else {
                        self.distribution.csv()
                    },
                ));
            }
        });
        if let Some(report) = self.stats {
            table(ui, &self.stats_rows, report != Report::Statistics);
        } else {
            self.distribution.show(ui);
        }
        output.map(|(extension, text)| {
            Action::Save(Output {
                stem: "Statistiche",
                extension,
                bytes: text.into_bytes(),
            })
        })
    }

    fn filters(&mut self, ui: &mut Ui<'_>, writable: bool) -> Option<Action> {
        ui.heading(tr("Filtri e gruppi"));
        let mut changed = false;
        let mut save = false;
        ui.row().w_fill().gap(7).children(|ui| {
            let kinds = [
                (Kind::Person, "Persone"),
                (Kind::Family, "Famiglie"),
                (Kind::Place, "Luoghi"),
                (Kind::Source, "Fonti"),
                (Kind::Task, "Attività"),
            ];
            if ui
                .select(&mut self.filter.kind, &crate::locale::options(&kinds))
                .w(99)
                .changed()
            {
                self.filter.rules = vec![Rule {
                    field: "text".into(),
                    terms: String::new(),
                }];
                changed = true;
            }
            changed |= ui
                .select(
                    &mut self.filter.any,
                    &[(false, tr("Tutte le regole")), (true, tr("Almeno una"))],
                )
                .w(124)
                .changed();
            if ui.button(tr("Nuova regola")).small().clicked() && self.filter.rules.len() < 8 {
                self.filter.rules.push(Rule {
                    field: "text".into(),
                    terms: String::new(),
                });
                changed = true;
            }
            let trigger = ui.button(tr("Salvati")).small().response();
            let selected = ui
                .dropdown_menu(&trigger)
                .children(|ui| {
                    for (i, filter) in self.searches.filters.iter().enumerate() {
                        if ui.key(("filter", i), |ui| ui.menu_item(&filter.name).clicked()) {
                            return Some((false, i));
                        }
                    }
                    for (i, group) in self.searches.groups.iter().enumerate() {
                        if ui.key(("group", i), |ui| {
                            ui.menu_item(format!("{} · {}", tr("Gruppo"), group.name))
                                .clicked()
                        }) {
                            return Some((true, i));
                        }
                    }
                    None
                })
                .flatten();
            if let Some((group, index)) = selected {
                if group {
                    self.group = Some(index);
                    self.rebuild_hits();
                } else {
                    self.filter = self.searches.filters[index].clone();
                    changed = true;
                }
            }
        });
        if let Some(group) = self.group.and_then(|index| self.searches.groups.get(index)) {
            ui.row().gap(7).children(|ui| {
                ui.text(format!("{} · {}", tr("Gruppo"), group.name))
                    .font_semibold();
                if ui.button(tr("Torna al filtro")).small().clicked() {
                    changed = true;
                }
            });
        }
        let mut remove = None;
        for (i, rule) in self.filter.rules.iter_mut().enumerate() {
            ui.key(i, |ui| {
                ui.row().w_fill().gap(7).children(|ui| {
                    let mut field = rule.field.as_str();
                    if ui
                        .select(
                            &mut field,
                            &crate::locale::options(explore::fields(self.filter.kind)),
                        )
                        .w(170)
                        .changed()
                    {
                        rule.field = field.into();
                        changed = true;
                    }
                    changed |= ui
                        .text_input(&mut rule.terms)
                        .placeholder(format!("{} · A | B", tr("Valore")))
                        .w_fill()
                        .changed();
                    if ui.button(tr("Rimuovi")).small().clicked() {
                        remove = Some(i);
                    }
                });
            });
        }
        if let Some(i) = remove {
            self.filter.rules.remove(i);
            changed = true;
        }
        if changed {
            self.group = None;
            self.rebuild_hits();
        }
        if writable {
            ui.row().w_fill().gap(7).children(|ui| {
                ui.text_input(&mut self.filter.name)
                    .placeholder(tr("Nome del filtro o gruppo"))
                    .w_fill();
                let named = !self.filter.name.trim().is_empty();
                if ui
                    .button(tr("Salva filtro"))
                    .small()
                    .disabled(!named)
                    .clicked()
                {
                    self.searches
                        .filters
                        .retain(|filter| filter.name != self.filter.name);
                    self.searches.filters.push(self.filter.clone());
                    save = true;
                }
                if ui
                    .button(tr("Crea gruppo"))
                    .small()
                    .disabled(!named || self.filter.kind != Kind::Person || self.hits.is_empty())
                    .clicked()
                {
                    self.searches
                        .groups
                        .retain(|group| group.name != self.filter.name);
                    self.searches.groups.push(Group {
                        name: self.filter.name.clone(),
                        ids: self.hits.clone(),
                    });
                    self.group = Some(self.searches.groups.len() - 1);
                    save = true;
                }
            });
        }
        ui.text(format!("{} · {}", tr("Risultati"), self.hits.len()))
            .muted();
        let mut open = None;
        ui.list(self.hits.len())
            .row_height(32)
            .fill()
            .show(|ui, index| {
                let id = &self.hits[index];
                if ui.button(self.data.name(id)).w_fill().ghost().clicked() {
                    open = Some(Action::Open(id.clone()));
                }
            });
        if save {
            Some(Action::Preferences)
        } else {
            open
        }
    }

    fn maps(&mut self, ui: &mut Ui<'_>, globe: bool, writable: bool) -> Option<Action> {
        ui.heading(if globe {
            tr("Globo degli eventi")
        } else {
            tr("Mappe degli eventi e statistiche")
        });
        let mut rebuild = false;
        ui.row().w_fill().gap(7).children(|ui| {
            if globe {
                rebuild |= ui.checkbox(&mut self.migration, tr("Migrazioni")).changed();
            }
            if globe && self.migration {
                rebuild |= self.person_controls(ui, false);
            } else {
                rebuild |= ui
                    .select(&mut self.map_event, &crate::locale::options(EVENTS))
                    .w(140)
                    .changed();
                rebuild |= ui
                    .select(&mut self.map_measure, &crate::locale::options(METRICS))
                    .w(154)
                    .changed();
            }
            rebuild |= ui
                .text_input(&mut self.map_from)
                .placeholder(tr("Dal (anno)"))
                .w(88)
                .changed();
            rebuild |= ui
                .text_input(&mut self.map_to)
                .placeholder(tr("Al (anno)"))
                .w(88)
                .changed();
        });
        if rebuild {
            self.rebuild_points();
        }
        if globe {
            self.globe.controls(ui);
        } else {
            ui.row().w_fill().gap(7).children(|ui| {
                ui.select(&mut self.map_mode, &crate::locale::options(MAP_STYLES))
                    .w(142);
                ui.checkbox(&mut self.online, tr("Carica Apple Maps"));
                ui.text(tr("Apple riceve le richieste cartografiche."))
                    .text_sm()
                    .muted();
            });
        }
        let travel = globe && self.migration;
        let points = if travel {
            self.globe.route.clone()
        } else {
            self.points.clone()
        };
        if travel {
            ui.text(tr(
                "Tappe in ordine di data · collegamenti indicativi tra eventi documentati",
            ))
            .text_sm()
            .muted();
        }
        let mut action = None;
        ui.row().fill().gap(7).children(|ui| {
            ui.column().w(180).h_fill().gap(5).children(|ui| {
                let count = points.len();
                ui.text(format!("{} · {count}", tr("Luoghi")))
                    .text_sm()
                    .muted();
                if points.is_empty() {
                    ui.text(tr(
                        "Cerca un luogo nella scheda della persona o modifica i filtri.",
                    ))
                    .w_fill()
                    .muted();
                }
                ui.list(points.len())
                    .row_height(40)
                    .fill()
                    .show(|ui, index| {
                        let point = &points[index];
                        let title = if travel {
                            format!("{}. {}", index + 1, point.name)
                        } else {
                            point.name.clone()
                        };
                        if ui.button(title).small().w_fill().clicked() {
                            self.map_selection.clone_from(&point.id);
                            if globe {
                                self.globe.center(point);
                            }
                        }
                    });
                let selected = if globe {
                    &self.globe.selected
                } else {
                    &self.map_selection
                };
                if let Some(point) = points.iter().find(|point| point.id == *selected) {
                    ui.text(tr(&point.summary)).text_sm().muted();
                    if !travel
                        && writable
                        && ui.button(tr("Modifica luogo")).small().w_fill().clicked()
                    {
                        action = Some(Action::EditPlace(point.id.clone()));
                    }
                }
                if !globe && ui.button(tr("Inquadra tutti")).small().w_fill().clicked() {
                    self.map_selection.clear();
                }
            });
            if globe {
                self.globe.ui(ui, &points);
            } else if self.online {
                self.map_host.bind(ui);
                ui.custom_area(MAP_TAG, Sizing::FILL, Sizing::FILL)
                    .opaque()
                    .aria_label("Apple Maps");
            } else {
                self.map_host.hide();
                ui.column().fill().p(22).gap(8).children(|ui| {
                    ui.icon(IconName::MapPin).size(28);
                    ui.text(tr(
                        "Attiva Apple Maps per consultare i luoghi nella finestra.",
                    ))
                    .w_fill();
                });
            }
        });
        action
    }

    fn photo_workshop(&mut self, ui: &mut Ui<'_>, store: Option<&Store>) -> Option<Action> {
        ui.heading(tr("Laboratorio foto"));
        if let Some(store) = store {
            let media = self
                .data
                .rows(Kind::Media)
                .filter(|row| !row.data.stored_file.is_empty())
                .map(|row| (row.id.clone(), row.title.as_str()))
                .collect::<Vec<_>>();
            if !media.is_empty() {
                if self.attachment.is_empty() {
                    self.attachment.clone_from(&media[0].0);
                }
                ui.row().w_fill().gap(7).children(|ui| {
                    ui.select(&mut self.attachment, &media).w_fill();
                    if ui.button(tr("Apri allegato")).small().clicked() {
                        match store.attachment_image(&self.attachment) {
                            Ok(image) => self
                                .photos
                                .load(image, self.data.name(&self.attachment).to_owned()),
                            Err(error) => self.message = error.to_string(),
                        }
                    }
                });
            }
        }
        let (open, save, model) = self.photos.ui(ui);
        if let Some(folder) = model {
            return Some(Action::OpenModel(folder));
        }
        if open {
            return Some(Action::OpenPhoto);
        }
        if save {
            match self.photos.bytes() {
                Ok(bytes) => {
                    return Some(Action::Save(Output {
                        stem: "Foto modificata",
                        extension: "png",
                        bytes,
                    }))
                }
                Err(error) => self.message = error.to_string(),
            }
        }
        if !self.message.is_empty() {
            ui.text(tr(&self.message)).muted();
        }
        None
    }

    pub fn read_photo(&mut self, path: &std::path::Path) -> Result<()> {
        let image = Store::decode_image(path)
            .ok_or("Apri un’immagine PNG, JPEG, GIF o WebP fino a 20 MiB.")?;
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.photos.load(image, name);
        Ok(())
    }
}

fn table(ui: &mut Ui<'_>, rows: &[(String, String)], bars: bool) {
    if rows.is_empty() {
        ui.text(tr("Nessun dato per questa vista.")).muted();
        return;
    }
    let peak = if bars {
        rows.iter()
            .filter_map(|(_, number)| number.parse::<f32>().ok())
            .fold(1., f32::max)
    } else {
        1.
    };
    let accent = ui.theme().accent;
    ui.list(rows.len()).row_height(38).fill().show(|ui, index| {
        let (label, value) = &rows[index];
        ui.row().w_fill().px(7).gap(12).children(|ui| {
            ui.text(label).font_semibold().w(179).truncate();
            if bars {
                let width = value.parse::<f32>().unwrap_or_default() / peak * 150.;
                ui.row()
                    .w(width)
                    .h(10)
                    .bg(accent.alpha(0.60))
                    .rounded(5.)
                    .children(|_| {});
            }
            ui.text(value).w_fill().truncate();
        });
    });
}

fn month_day() -> String {
    std::process::Command::new("/bin/date")
        .arg("+%m/%d")
        .output()
        .ok()
        .filter(|result| result.status.success())
        .map(|result| String::from_utf8_lossy(&result.stdout).trim().to_owned())
        .unwrap_or_default()
}

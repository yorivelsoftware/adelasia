use crate::locale::tr;
use crate::{
    macos_platform::{self, PendingSearch, SearchPlace},
    person_edit::{FamilyEdit, FamilyTarget, PlaceInput, Relative, VitalDates},
    store::{Query, Result, Store},
};
use cpui::Ui;
use genealogy_core::model::{Entity, Kind, Member, Name, PlaceAlias, Relationship, Role};

const RELATIONSHIPS: &[(Relationship, &str)] = &[
    (Relationship::Biological, "Biologico"),
    (Relationship::Adoptive, "Adottivo"),
    (Relationship::Foster, "Affidamento"),
    (Relationship::Step, "Acquisito"),
    (Relationship::Unknown, "Non specificato"),
];
const ROLES: &[(Role, &str)] = &[(Role::Partner, "Partner"), (Role::Child, "Figlio/a")];
const SEX: &[(&str, &str)] = &[
    ("", "Non specificato"),
    ("F", "Femmina"),
    ("M", "Maschio"),
    ("X", "Altro"),
];
const EVENTS: &[(&str, &str)] = &[
    ("BIRT", "Nascita"),
    ("BAPM", "Battesimo"),
    ("MARR", "Matrimonio"),
    ("DEAT", "Morte"),
    ("BURI", "Sepoltura"),
    ("RESI", "Residenza"),
    ("IMMI", "Immigrazione"),
    ("EMIG", "Emigrazione"),
    ("OCCU", "Professione"),
    ("DIV", "Divorzio"),
    ("EVEN", "Altro"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Link {
    Member,
    Owner,
    ParentPlace,
    Source,
    Repository,
}

#[derive(Default)]
struct PlaceLookup {
    query: String,
    pending: Option<PendingSearch>,
    results: Vec<SearchPlace>,
    feedback: String,
}

#[derive(Default)]
struct Suggestions {
    pending: Option<PendingSearch>,
    choices: Vec<Entity>,
    feedback: String,
}
impl Suggestions {
    fn show(&mut self, ui: &mut Ui<'_>, store: &Store, label: &str, input: &mut PlaceInput) {
        ui.text(tr(label)).muted();
        ui.row().w_fill().gap(6).children(|ui| {
            if ui
                .text_input(&mut input.text)
                .placeholder(tr("Cerca città o località…"))
                .w_fill()
                .changed()
            {
                input.changed = true;
                input.selected = None;
                *self = Self::default();
                let q = input.text.trim();
                if !q.is_empty() {
                    match store.list(
                        Kind::Place,
                        Query {
                            search: q.into(),
                            limit: 3,
                            ..Default::default()
                        },
                    ) {
                        Ok(saved) => self.choices = saved.rows,
                        Err(err) => self.feedback = err.to_string(),
                    }
                    if q.chars().count() >= 2 {
                        self.add(crate::explore::local_places(q));
                    }
                }
            }
            if ui
                .button("Apple Maps")
                .small()
                .disabled(input.text.trim().is_empty() || self.pending.is_some())
                .clicked()
            {
                self.pending = macos_platform::search_place(input.text.trim(), ui.waker());
                self.feedback = "Ricerca su Apple Maps…".into();
            }
        });
        if let Some(result) = self
            .pending
            .as_ref()
            .and_then(|task| task.lock().ok()?.take())
        {
            self.pending = None;
            self.choices.clear();
            self.feedback = result.error;
            self.add(result.rows);
        }
        if !self.feedback.is_empty() {
            ui.text(tr(&self.feedback)).text_sm().muted().w_fill();
        }
        let mut pick = None;
        for (index, place) in self.choices.iter().take(5).enumerate() {
            let suffix = if place.id.is_empty() {
                ""
            } else {
                "  ·  nell’albero"
            };
            if ui.key(index, |ui| {
                ui.button(format!("{}{suffix}", place.title))
                    .small()
                    .w_fill()
                    .clicked()
            }) {
                pick = Some(place.clone());
            }
        }
        if let Some(place) = pick {
            input.text.clone_from(&place.title);
            input.selected = Some(place);
            input.changed = true;
            *self = Self::default();
        }
    }

    fn add(&mut self, places: Vec<SearchPlace>) {
        for place in places {
            let name = if place.summary.is_empty() {
                place.name.clone()
            } else if place.summary.starts_with(&place.name) {
                place.summary.clone()
            } else {
                format!("{}, {}", place.name, place.summary)
            };
            if self
                .choices
                .iter()
                .any(|e| e.title == name && e.data.latitude.is_some())
            {
                continue;
            }
            let mut item = Entity::new("", Kind::Place, name);
            item.data.latitude = Some(place.lat);
            item.data.longitude = Some(place.lon);
            item.data.place_aliases = place
                .aliases
                .into_iter()
                .map(|name| PlaceAlias {
                    name,
                    ..Default::default()
                })
                .collect();
            self.choices.push(item);
        }
        if self.choices.is_empty() && self.feedback.is_empty() {
            self.feedback = "Nessun risultato. Puoi salvare il testo così com’è.".into()
        }
    }
}

pub struct Draft {
    pub entity: Entity,
    dates: VitalDates,
    latitude: String,
    longitude: String,
    picker: Option<Link>,
    lookup: String,
    draft_member: Member,
    geo: PlaceLookup,
    suggestions: [Suggestions; 2],
    event_place: PlaceInput,
}

impl Draft {
    pub fn new(mut entity: Entity) -> Self {
        if entity.kind == Kind::Person && entity.data.names.is_empty() {
            entity.data.names.push(Name {
                given: entity.title.clone(),
                ..Name::default()
            });
        }
        let latitude = entity
            .data
            .latitude
            .map(|n| n.to_string())
            .unwrap_or_default();
        let longitude = entity
            .data
            .longitude
            .map(|n| n.to_string())
            .unwrap_or_default();
        Self {
            entity,
            dates: VitalDates::default(),
            latitude,
            longitude,
            picker: None,
            lookup: String::new(),
            geo: PlaceLookup::default(),
            suggestions: Default::default(),
            event_place: Default::default(),
            draft_member: Member {
                person_id: String::new(),
                role: Role::Partner,
                relationship: Relationship::Biological,
            },
        }
    }

    pub fn edit(entity: Entity, store: &Store) -> Result<Self> {
        let mut draft = Self::new(entity);
        if draft.entity.kind == Kind::Person && !draft.entity.id.is_empty() {
            draft.dates = store.vital_dates(&draft.entity.id)?;
        }
        if draft.entity.kind == Kind::Event {
            draft.event_place =
                PlaceInput::load(&draft.entity, store.get(&draft.entity.data.place_id)?);
        }
        Ok(draft)
    }

    pub fn save(&self, store: &mut Store, family: Option<&FamilyEdit>) -> Result<Entity> {
        let value = self.value()?;
        if value.kind == Kind::Person {
            return store.save_person(value, &self.dates, family);
        }
        if value.kind == Kind::Event {
            return store.save_event(value, &self.event_place);
        }
        store.save(value)
    }

    pub fn value(&self) -> Result<Entity> {
        let mut entity = self.entity.clone();
        if entity.kind == Kind::Place {
            let parse = |value: &str| -> Result<Option<f64>> {
                let value = value.trim().replace(',', ".");
                if value.is_empty() {
                    return Ok(None);
                }
                Ok(Some(value.parse()?))
            };
            entity.data.latitude = parse(&self.latitude)?;
            entity.data.longitude = parse(&self.longitude)?;
            entity
                .data
                .place_aliases
                .retain(|alias| !alias.name.trim().is_empty());
        }
        Ok(entity)
    }

    pub fn show(&mut self, ui: &mut Ui<'_>, store: &Store) {
        let kind = self.entity.kind;
        if kind != Kind::Person {
            field(ui, "Titolo", &mut self.entity.title);
        }
        if kind == Kind::Person {
            for (index, name) in self.entity.data.names.iter_mut().enumerate() {
                ui.key(("name", index), |ui| {
                    ui.row().w_fill().gap(8).children(|ui| {
                        field(ui, "Nome", &mut name.given);
                        field(ui, "Cognome", &mut name.surname);
                    });
                    if index == 0 {
                        ui.row().w_fill().gap(8).children(|ui| {
                            date_field(ui, "Data di nascita", &mut self.dates.birth.value);
                            date_field(ui, "Data di morte", &mut self.dates.death.value);
                        });
                        ui.key("birth", |ui| {
                            self.suggestions[0].show(
                                ui,
                                store,
                                "Luogo di nascita",
                                &mut self.dates.birth.place,
                            )
                        });
                        ui.key("death", |ui| {
                            self.suggestions[1].show(
                                ui,
                                store,
                                "Luogo di morte",
                                &mut self.dates.death.place,
                            )
                        });
                    }
                    ui.row().w_fill().gap(8).children(|ui| {
                        field(ui, "Prefisso", &mut name.prefix);
                        field(ui, "Suffisso", &mut name.suffix);
                        field(ui, "Tipo di nome", &mut name.kind);
                    });
                });
            }
            ui.row().gap(8).children(|ui| {
                if ui.button(tr("Aggiungi nome")).small().clicked() {
                    self.entity.data.names.push(Name::default());
                }
                if self.entity.data.names.len() > 1
                    && ui.button(tr("Rimuovi ultimo nome")).small().clicked()
                {
                    self.entity.data.names.pop();
                }
            });
            let mut sex = self.entity.data.sex.as_str();
            ui.text(tr("Sesso")).muted();
            if ui.select(&mut sex, &crate::locale::options(SEX)).changed() {
                self.entity.data.sex = sex.into();
            }
            ui.checkbox(&mut self.entity.data.living, tr("Vivente"));
        }
        if kind == Kind::Family {
            ui.heading(tr("Membri del nucleo"));
            let mut removal = None;
            for (index, member) in self.entity.data.members.iter_mut().enumerate() {
                let name = record_name(store, &member.person_id);
                ui.key(&member.person_id, |ui| {
                    ui.row().w_fill().gap(7).children(|ui| {
                        ui.text(name).w_fill();
                        ui.select(&mut member.role, &crate::locale::options(ROLES))
                            .w(102);
                        if member.role == Role::Child {
                            ui.select(
                                &mut member.relationship,
                                &crate::locale::options(RELATIONSHIPS),
                            )
                            .w(116);
                        }
                        if ui.button(tr("Rimuovi")).small().clicked() {
                            removal = Some(index);
                        }
                    });
                });
            }
            if let Some(index) = removal {
                self.entity.data.members.remove(index);
            }
            ui.row().gap(8).children(|ui| {
                ui.select(&mut self.draft_member.role, &crate::locale::options(ROLES))
                    .w(108);
                if ui.button(tr("Collega persona")).clicked() {
                    self.choose(Link::Member);
                }
            });
        }
        if kind == Kind::Event {
            let mut tag = self.entity.data.event_type.as_str();
            if !EVENTS.iter().any(|(code, _)| *code == tag) && !tag.is_empty() {
                ui.text(tag).muted();
            }
            if ui
                .select(&mut tag, &crate::locale::options(EVENTS))
                .changed()
            {
                self.entity.data.event_type = tag.into();
            }
            field(ui, "Data", &mut self.entity.data.date);
            self.suggestions[0].show(ui, store, "Luogo dell’evento", &mut self.event_place);
        }
        if kind == Kind::Place {
            self.place_search(ui);
            self.link_field(ui, store, "Luogo superiore", Link::ParentPlace);
            self.place_metadata(ui);
        }
        if kind == Kind::Source {
            field(ui, "Autore", &mut self.entity.data.author);
            self.link_field(ui, store, "Archivio", Link::Repository);
        }
        if kind == Kind::Citation {
            field(ui, "Pagina o riferimento", &mut self.entity.data.page);
            self.link_field(ui, store, "Fonte", Link::Source);
        }
        if matches!(
            kind,
            Kind::Event | Kind::Media | Kind::Citation | Kind::Task | Kind::Note
        ) {
            self.link_field(ui, store, "Scheda collegata", Link::Owner);
        }
        if kind == Kind::Media {
            field(ui, "Nome file", &mut self.entity.data.file_name);
        }
        if kind == Kind::Task {
            ui.checkbox(&mut self.entity.data.done, tr("Completata"));
        }
        if !matches!(kind, Kind::Person | Kind::Family | Kind::Place) {
            ui.text(tr("Note")).muted();
            ui.textarea(&mut self.entity.data.text).w_fill().h(104);
        }
        if let Some(link) = self.picker {
            self.show_picker(ui, store, link);
        }
    }

    fn place_metadata(&mut self, ui: &mut Ui<'_>) {
        const PRESETS: &[(&str, &str)] = &[
            ("Comune / Provincia / Regione / Stato", "Italia"),
            ("Commune / Département / Région / Pays", "Francia"),
            ("Municipality / County / State / Country", "Stati Uniti"),
            ("Gemeinde / Landkreis / Land / Staat", "Germania"),
            ("Town / District / County / Nation", "Regno Unito"),
        ];
        ui.heading(tr("Classificazione"));
        field(ui, "Categoria", &mut self.entity.data.place_category);
        let mut preset = self.entity.data.place_template.as_str();
        if ui
            .select(&mut preset, &crate::locale::options(PRESETS))
            .w_fill()
            .changed()
        {
            self.entity.data.place_template = preset.into();
        }
        field(
            ui,
            "Livelli amministrativi personalizzabili",
            &mut self.entity.data.place_template,
        );
        ui.heading(tr("Nomi storici e multilingue"));
        let mut remove = None;
        for (index, alias) in self.entity.data.place_aliases.iter_mut().enumerate() {
            ui.key(("place-alias", index), |ui| {
                ui.row().w_fill().gap(6).children(|ui| {
                    field(ui, "Nome alternativo", &mut alias.name);
                    if ui.button(tr("Rimuovi")).small().clicked() {
                        remove = Some(index);
                    }
                });
                ui.row().w_fill().gap(6).children(|ui| {
                    field(ui, "Lingua", &mut alias.language);
                    field(ui, "Periodo", &mut alias.period);
                });
            });
        }
        if let Some(index) = remove {
            self.entity.data.place_aliases.remove(index);
        }
        if ui.button(tr("Aggiungi nome del luogo")).small().clicked() {
            self.entity.data.place_aliases.push(PlaceAlias::default());
        }
    }
    fn place_search(&mut self, ui: &mut Ui<'_>) {
        ui.heading(tr("Cerca luogo"));
        if let Some(result) = self
            .geo
            .pending
            .as_ref()
            .and_then(|task| task.lock().ok()?.take())
        {
            self.geo.pending = None;
            self.geo.feedback = if result.error.is_empty() && result.rows.is_empty() {
                "Nessun luogo corrispondente.".into()
            } else {
                result.error
            };
            self.geo.results = result.rows;
        }
        ui.text_input(&mut self.geo.query)
            .placeholder(tr("Città, cimitero, indirizzo o punto di interesse"))
            .w_fill();
        let query = if self.geo.query.trim().is_empty() {
            &self.entity.title
        } else {
            &self.geo.query
        };
        ui.row().gap(5).children(|ui| {
            if ui
                .button(tr("Cerca nel catalogo"))
                .small()
                .disabled(query.trim().is_empty())
                .clicked()
            {
                self.geo.pending = None;
                self.geo.results = crate::explore::local_places(query);
                self.geo.feedback = if self.geo.results.is_empty() {
                    "Nessun luogo nel catalogo locale.".into()
                } else {
                    String::new()
                };
            }
            if ui
                .button(tr("Cerca in Apple Maps"))
                .small()
                .disabled(query.trim().is_empty() || self.geo.pending.is_some())
                .clicked()
            {
                self.geo.results.clear();
                self.geo.pending = macos_platform::search_place(query, ui.waker());
                self.geo.feedback = "Ricerca su Apple Maps…".into();
            }
        });
        if !self.geo.feedback.is_empty() {
            ui.text(tr(&self.geo.feedback)).text_sm().muted().w_fill();
        }
        let mut selected = None;
        for (index, place) in self.geo.results.iter().enumerate() {
            if ui.key(("candidate", index), |ui| {
                ui.button(format!("{} · {}", place.name, place.summary))
                    .small()
                    .w_fill()
                    .clicked()
            }) {
                selected = Some(index);
            }
        }
        if let Some(index) = selected {
            let place = &self.geo.results[index];
            self.latitude = place.lat.to_string();
            self.longitude = place.lon.to_string();
            if self.entity.title.trim().is_empty()
                || self.entity.title.eq_ignore_ascii_case(&place.name)
            {
                self.entity.title.clone_from(&place.name);
            }
            for alias in &place.aliases {
                if !self
                    .entity
                    .data
                    .place_aliases
                    .iter()
                    .any(|entry| &entry.name == alias)
                {
                    self.entity.data.place_aliases.push(PlaceAlias {
                        name: alias.clone(),
                        ..Default::default()
                    });
                }
            }
            self.geo.results.clear();
            self.geo.feedback = "Posizione associata al luogo.".into();
        }
    }

    fn choose(&mut self, link: Link) {
        self.picker = Some(link);
        self.lookup.clear();
    }

    fn link_field(&mut self, ui: &mut Ui<'_>, store: &Store, label: &str, link: Link) {
        let current = match link {
            Link::Owner => &mut self.entity.data.owner_id,
            Link::ParentPlace => &mut self.entity.data.parent_id,
            Link::Source => &mut self.entity.data.source_id,
            Link::Repository => &mut self.entity.data.repository_id,
            Link::Member => unreachable!("member picker has its own fields"),
        };
        let mut show = false;
        ui.row().w_fill().gap(7).children(|ui| {
            ui.text(tr(label)).muted();
            ui.text(record_name(store, current)).w_fill();
            if ui.button(tr("Scegli")).small().clicked() {
                show = true;
            }
            if !current.is_empty() && ui.button(tr("Scollega")).small().clicked() {
                current.clear();
            }
        });
        if show {
            self.choose(link);
        }
    }

    fn show_picker(&mut self, ui: &mut Ui<'_>, store: &Store, link: Link) {
        let kinds = match link {
            Link::Member => &[Kind::Person][..],
            Link::Owner => &[
                Kind::Person,
                Kind::Family,
                Kind::Event,
                Kind::Source,
                Kind::Place,
            ][..],
            Link::ParentPlace => &[Kind::Place][..],
            Link::Source => &[Kind::Source][..],
            Link::Repository => &[Kind::Repository][..],
        };
        ui.separator();
        ui.row().gap(8).children(|ui| {
            field(ui, "Cerca scheda da collegare", &mut self.lookup);
            if ui.button(tr("Annulla ricerca")).small().clicked() {
                self.picker = None;
            }
        });
        let mut chosen = None;
        for kind in kinds {
            if let Ok(result) = store.list(
                *kind,
                Query {
                    search: self.lookup.clone(),
                    limit: 10,
                    ..Query::default()
                },
            ) {
                for entity in result
                    .rows
                    .iter()
                    .filter(|entity| entity.id != self.entity.id)
                {
                    if link == Link::Member
                        && self
                            .entity
                            .data
                            .members
                            .iter()
                            .any(|member| member.person_id == entity.id)
                    {
                        continue;
                    }
                    if ui.key(&entity.id, |ui| {
                        ui.button(title(entity)).w_fill().small().clicked()
                    }) {
                        chosen = Some(entity.id.clone());
                    }
                }
            }
        }
        if let Some(id) = chosen {
            match link {
                Link::Member => self.entity.data.members.push(Member {
                    person_id: id,
                    ..self.draft_member.clone()
                }),
                Link::Owner => self.entity.data.owner_id = id,
                Link::ParentPlace => self.entity.data.parent_id = id,
                Link::Source => self.entity.data.source_id = id,
                Link::Repository => self.entity.data.repository_id = id,
            }
            self.picker = None;
        }
    }
}

pub struct RelativeDraft {
    edit: FamilyEdit,
    pub subject_name: String,
    person: Draft,
    parents: Vec<(String, String)>,
    choices: Vec<(FamilyTarget, String)>,
    existing: bool,
    query: String,
    chosen: Option<Entity>,
    results: Vec<Entity>,
    error: String,
}

impl RelativeDraft {
    pub fn new(store: &Store, subject: &Entity, relative: Relative) -> Result<Self> {
        let mut person = Entity::new("", Kind::Person, "");
        person.data.sex = relative.sex().into();
        let parents = if relative.collateral() {
            store
                .parents(&subject.id)?
                .into_iter()
                .map(|parent| {
                    let label = title(&parent).to_owned();
                    (parent.id, label)
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let anchor = if relative.collateral() {
            if parents.len() == 1 {
                parents[0].0.clone()
            } else {
                String::new()
            }
        } else {
            subject.id.clone()
        };
        let mut draft = Self {
            edit: FamilyEdit {
                relative,
                subject: subject.id.clone(),
                anchor,
                family: FamilyTarget::Choose,
            },
            subject_name: title(subject).to_owned(),
            person: Draft::new(person),
            parents,
            choices: Vec::new(),
            existing: false,
            query: String::new(),
            chosen: None,
            results: Vec::new(),
            error: String::new(),
        };
        draft.load_families(store)?;
        Ok(draft)
    }

    pub fn heading(&self) -> &'static str {
        self.edit.relative.label()
    }

    pub fn ready(&self) -> bool {
        self.edit.family != FamilyTarget::Choose && (!self.existing || self.chosen.is_some())
    }

    pub fn save(&self, store: &mut Store) -> Result<Entity> {
        if self.existing {
            let person = self
                .chosen
                .as_ref()
                .ok_or("Seleziona una persona da collegare.")?;
            return store.link_relative(&person.id, &self.edit);
        }
        self.person.save(store, Some(&self.edit))
    }

    fn load_families(&mut self, store: &Store) -> Result<()> {
        self.choices.clear();
        self.edit.family = FamilyTarget::Choose;
        if self.edit.anchor.is_empty() {
            return Ok(());
        }
        self.choices = store.family_options(&self.edit.anchor, self.edit.relative)?;
        let candidates = self
            .choices
            .iter()
            .filter(|(target, _)| matches!(target, FamilyTarget::Existing(_)));
        let mut candidates = candidates.map(|(target, _)| target);
        if self.choices.len() == 1 {
            self.edit.family = self.choices[0].0.clone();
        } else if let Some(first) = candidates.next() {
            if candidates.next().is_none() {
                self.edit.family = first.clone();
            }
        }
        if self.edit.family == FamilyTarget::Choose && !self.choices.is_empty() {
            self.choices
                .insert(0, (FamilyTarget::Choose, tr("Scegli nucleo").into()));
        }
        Ok(())
    }

    fn search(&mut self, store: &Store) -> Result<()> {
        self.results = store
            .list(
                Kind::Person,
                Query {
                    search: self.query.clone(),
                    limit: 30,
                    ..Default::default()
                },
            )?
            .rows;
        self.results
            .retain(|person| person.id != self.edit.anchor && person.id != self.edit.subject);
        Ok(())
    }

    pub fn show(&mut self, ui: &mut Ui<'_>, store: &Store) {
        if self.edit.relative.collateral() {
            if self.parents.is_empty() {
                ui.text(tr(
                    "Aggiungi prima il padre o la madre della persona selezionata.",
                ))
                .w_fill();
                return;
            }
            if self.parents.len() > 1 {
                ui.text(tr("Genitore del ramo")).text_sm().muted();
                let mut options = vec![(String::new(), tr("Scegli un genitore").into())];
                options.extend(self.parents.iter().cloned());
                if ui
                    .select(&mut self.edit.anchor, &options)
                    .w_fill()
                    .changed()
                {
                    self.error = self
                        .load_families(store)
                        .err()
                        .map(|error| error.to_string())
                        .unwrap_or_default();
                }
            }
        }
        if self.edit.anchor.is_empty() {
            return;
        }
        if self.choices.is_empty() {
            ui.text(tr("Il nucleo ha già questo genitore o non ha posti liberi. Puoi modificare i collegamenti dalla scheda Famiglie.")).w_fill();
            return;
        }
        if self.choices.len() > 1 {
            ui.text(tr("Nucleo familiare")).text_sm().muted();
            ui.select(&mut self.edit.family, &self.choices).w_fill();
        }
        ui.row().w_fill().gap(6).children(|ui| {
            let create = ui.button(tr("Crea persona")).w_fill();
            if (if self.existing {
                create
            } else {
                create.primary()
            })
            .clicked()
            {
                self.existing = false;
            }
            let link = ui.button(tr("Collega esistente")).w_fill();
            if (if self.existing { link.primary() } else { link }).clicked() {
                self.existing = true;
                self.error = self
                    .search(store)
                    .err()
                    .map(|error| error.to_string())
                    .unwrap_or_default();
            }
        });
        if self.existing {
            if ui
                .text_input(&mut self.query)
                .placeholder(tr("Cerca per nome"))
                .w_fill()
                .changed()
            {
                self.chosen = None;
                self.error = self
                    .search(store)
                    .err()
                    .map(|error| error.to_string())
                    .unwrap_or_default();
            }
            if let Some(person) = &self.chosen {
                ui.text(format!("{} · {}", tr("Da collegare"), title(person)))
                    .font_semibold();
            }
            for person in &self.results {
                if ui.key(&person.id, |ui| {
                    ui.button(title(person)).small().w_fill().clicked()
                }) {
                    self.chosen = Some(person.clone());
                }
            }
            if self.results.is_empty() {
                ui.text(tr("Nessuna persona trovata.")).muted();
            }
        } else {
            self.person.show(ui, store);
        }
        if !self.error.is_empty() {
            ui.text(tr(&self.error)).w_fill();
        }
    }
}

fn date_field(ui: &mut Ui<'_>, label: &str, value: &mut String) {
    ui.column().w_fill().gap(3).children(|ui| {
        ui.text(tr(label)).muted().text_sm();
        ui.text_input(value)
            .placeholder(tr("gg/mm/aaaa o anno"))
            .w_fill();
    });
}

fn field(ui: &mut Ui<'_>, label: &str, value: &mut String) {
    ui.column().w_fill().gap(3).children(|ui| {
        ui.text(tr(label)).muted().text_sm();
        ui.text_input(value).placeholder(tr(label)).w_fill();
    });
}

fn record_name(store: &Store, id: &str) -> String {
    store
        .get(id)
        .ok()
        .flatten()
        .map(|entity| title(&entity).to_owned())
        .unwrap_or_default()
}

pub fn title(entity: &Entity) -> &str {
    if entity.kind == Kind::Event {
        let label = EVENTS
            .iter()
            .find(|(code, _)| *code == entity.data.event_type)
            .map_or("Evento", |(_, label)| *label);
        if entity.title.trim().is_empty()
            || entity.title == label
            || entity.title == entity.data.event_type
        {
            return tr(label);
        }
    }
    if !entity.title.trim().is_empty() {
        return &entity.title;
    }
    [
        &entity.data.file_name[..],
        entity.data.text.lines().next().unwrap_or_default(),
        &entity.data.date[..],
    ]
    .into_iter()
    .find(|value| !value.trim().is_empty())
    .unwrap_or(tr("Senza titolo"))
}

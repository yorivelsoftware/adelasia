use crate::{family_graph::NATIVE_SAMPLE, person_edit::display_date, store::Result};
use genealogy_core::{
    date,
    exchange::{self, Import},
    gedcom,
    model::{Entity, Kind, Role},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

pub fn sample() -> Result<Vec<Entity>> {
    let source = Import {
        id: "sample".into(),
        document: gedcom::parse(NATIVE_SAMPLE)?,
    };
    Ok(exchange::project(&source)
        .into_iter()
        .map(|row| row.entity)
        .collect())
}

pub use crate::index::Data;
impl Data {
    pub fn walk(&self, id: &str, up: bool, max_level: usize) -> Vec<(String, usize)> {
        let links = if up { &self.parents } else { &self.children };
        let mut queue = VecDeque::from([(id.to_owned(), 0)]);
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        while let Some((person, depth)) = queue.pop_front() {
            if !seen.insert(person.clone()) || self.get(&person).is_none() {
                continue;
            }
            if depth < max_level {
                queue.extend(
                    links
                        .get(&person)
                        .into_iter()
                        .flatten()
                        .map(|id| (id.clone(), depth + 1)),
                );
            }
            rows.push((person, depth));
        }
        rows
    }

    pub fn kinship(&self, from: &str, to: &str) -> Vec<(String, &'static str)> {
        let mut path = HashMap::from([(from.to_owned(), (String::new(), "Riferimento"))]);
        let mut queue = VecDeque::from([from.to_owned()]);
        while let Some(person) = queue.pop_front() {
            if person == to {
                let mut result = Vec::new();
                let mut at = to;
                while let Some((previous, relation)) = path.get(at) {
                    result.push((at.to_owned(), *relation));
                    at = previous;
                }
                result.reverse();
                return result;
            }
            for (links, relation) in [
                (&self.parents, "Genitore"),
                (&self.children, "Figlio/a"),
                (&self.partners, "Partner"),
            ] {
                for neighbor in links.get(&person).into_iter().flatten() {
                    if !path.contains_key(neighbor) {
                        path.insert(neighbor.clone(), (person.clone(), relation));
                        queue.push_back(neighbor.clone());
                    }
                }
            }
        }
        Vec::new()
    }
}

pub use crate::index::event_name;

pub fn year(value: &str) -> Option<i32> {
    let parsed = date::parse(value)?;
    let julian = parsed.start.or(parsed.end)?;
    // Convert the ordering day to a Gregorian year using the civil calendar cycle.
    let a = julian.saturating_add(32_044);
    let b = (4 * a + 3).div_euclid(146_097);
    let c = a - (146_097 * b).div_euclid(4);
    let d = (4 * c + 3).div_euclid(1461);
    let e = c - (1461 * d).div_euclid(4);
    let month = (5 * e + 2).div_euclid(153) + 3;
    i32::try_from(100 * b + d - 4800 + i64::from(month > 12)).ok()
}

fn normalized(value: &str) -> String {
    value
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Rule {
    pub field: String,
    pub terms: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SmartFilter {
    pub name: String,
    pub kind: Kind,
    pub any: bool,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub ids: Vec<String>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct SavedSearches {
    pub filters: Vec<SmartFilter>,
    pub groups: Vec<Group>,
}

pub fn fields(kind: Kind) -> &'static [(&'static str, &'static str)] {
    match kind {
        Kind::Person => &[
            ("text", "Nome completo"),
            ("given", "Nome"),
            ("surname", "Cognome"),
            ("sex", "Sesso registrato"),
            ("born", "Anno di nascita"),
            ("birthplace", "Luogo di nascita"),
            ("eventplace", "Luogo di un evento"),
            ("migration", "Luoghi di migrazione"),
            ("media", "Ha allegati (sì/no)"),
            ("married", "Matrimonio registrato (sì/no)"),
            ("living", "Vivente (sì/no)"),
        ],
        Kind::Family => &[
            ("text", "Titolo o persone"),
            ("eventplace", "Luogo di un evento"),
            ("married", "Matrimonio registrato (sì/no)"),
        ],
        Kind::Place => &[
            ("text", "Nome"),
            ("category", "Categoria"),
            ("coordinates", "Ha coordinate (sì/no)"),
        ],
        Kind::Source => &[
            ("text", "Titolo"),
            ("author", "Autore"),
            ("repository", "Archivio"),
        ],
        Kind::Task => &[("text", "Titolo o note"), ("done", "Completata (sì/no)")],
        _ => &[("text", "Testo")],
    }
}

fn match_rule(data: &Data, row: &Entity, rule: &Rule) -> bool {
    let terms = rule
        .terms
        .split(['|', ','])
        .map(str::trim)
        .filter(|word| !word.is_empty());
    let mut terms = terms.peekable();
    if terms.peek().is_none() {
        return true;
    }
    let yes = |flag| if flag { "si" } else { "no" };
    let values: Vec<String> = match rule.field.as_str() {
        "given" => row
            .data
            .names
            .iter()
            .map(|name| name.given.clone())
            .collect(),
        "surname" => row
            .data
            .names
            .iter()
            .map(|name| name.surname.clone())
            .collect(),
        "sex" => vec![row.data.sex.clone()],
        "born" => data
            .event(&row.id, "BIRT")
            .and_then(|event| year(&event.data.date))
            .map(|year| year.to_string())
            .into_iter()
            .collect(),
        "birthplace" => data
            .event(&row.id, "BIRT")
            .map(|event| data.place(event).to_owned())
            .into_iter()
            .collect(),
        "eventplace" | "migration" => data
            .owned(&row.id)
            .filter(|record| {
                record.kind == Kind::Event
                    && (rule.field != "migration"
                        || matches!(record.data.event_type.as_str(), "IMMI" | "EMIG"))
            })
            .map(|event| data.place(event).to_owned())
            .collect(),
        "media" => vec![yes(data.owned(&row.id).any(|record| record.kind == Kind::Media)).into()],
        "living" => vec![yes(row.data.living).into()],
        "done" => vec![yes(row.data.done).into()],
        "married" => vec![yes(if row.kind == Kind::Family {
            data.event(&row.id, "MARR").is_some()
        } else {
            data.rows(Kind::Family).any(|family| {
                family
                    .data
                    .members
                    .iter()
                    .any(|member| member.role == Role::Partner && member.person_id == row.id)
                    && data.event(&family.id, "MARR").is_some()
            })
        })
        .into()],
        "category" => vec![row.data.place_category.clone()],
        "coordinates" => {
            vec![yes(row.data.latitude.is_some() && row.data.longitude.is_some()).into()]
        }
        "author" => vec![row.data.author.clone()],
        "repository" => vec![data.name(&row.data.repository_id).into()],
        _ => std::iter::once(row.title.clone())
            .chain(std::iter::once(row.data.text.clone()))
            .chain(
                row.data
                    .members
                    .iter()
                    .map(|member| data.name(&member.person_id).to_owned()),
            )
            .chain(
                row.data
                    .place_aliases
                    .iter()
                    .map(|alias| alias.name.clone()),
            )
            .collect(),
    }
    .into_iter()
    .map(|item| normalized(&item))
    .collect();
    terms.any(|term| {
        let term = normalized(term);
        if rule.field == "born" {
            if let Some((first, last)) = term.split_once("..") {
                if let (Ok(first), Ok(last)) = (first.parse::<i32>(), last.parse::<i32>()) {
                    return values.iter().any(|value| {
                        value
                            .parse::<i32>()
                            .is_ok_and(|y| (first..=last).contains(&y))
                    });
                }
            }
            return values.contains(&term);
        }
        if matches!(
            rule.field.as_str(),
            "sex" | "media" | "living" | "done" | "married" | "coordinates"
        ) {
            let canonical = match term.as_str() {
                "yes" | "oui" | "tak" | "да" | "ja" | "sim" => "si",
                "non" | "nie" | "нет" | "nein" | "nao" => "no",
                _ => term.as_str(),
            };
            values.iter().any(|value| value == canonical)
        } else {
            values.iter().any(|value| value.contains(&term))
        }
    })
}

pub fn search<'a>(data: &'a Data, filter: &SmartFilter) -> Vec<&'a Entity> {
    let active = filter
        .rules
        .iter()
        .filter(|rule| !rule.terms.trim().is_empty());
    data.rows(filter.kind)
        .filter(|row| {
            if active.clone().next().is_none() {
                return true;
            }
            if filter.any {
                active.clone().any(|rule| match_rule(data, row, rule))
            } else {
                active.clone().all(|rule| match_rule(data, row, rule))
            }
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Report {
    Person,
    Family,
    Kinship,
    Narrative,
    Places,
    Events,
    Features,
    Analysis,
    Anniversaries,
    People,
    Marriages,
    Plausibility,
    Sources,
    Tasks,
    Map,
    Descendants,
    Status,
    Today,
    Timeline,
    Statistics,
    GivenNames,
    Surnames,
}

pub const REPORTS: &[(Report, &str, &str)] = &[
    (Report::Person, "Scheda persona", "Person report"),
    (Report::Family, "Scheda famiglia", "Family report"),
    (Report::Kinship, "Parentela", "Kinship"),
    (Report::Narrative, "Biografia", "Narrative"),
    (Report::Places, "Elenco luoghi", "Places"),
    (Report::Events, "Elenco eventi", "Events"),
    (Report::Features, "Fatti e note", "Facts and notes"),
    (Report::Analysis, "Analisi persona", "Person analysis"),
    (Report::Anniversaries, "Anniversari", "Anniversaries"),
    (Report::People, "Elenco persone", "People"),
    (Report::Marriages, "Matrimoni", "Marriages"),
    (Report::Plausibility, "Coerenza dei dati", "Plausibility"),
    (Report::Sources, "Elenco fonti", "Sources"),
    (Report::Tasks, "Attività", "Tasks"),
    (Report::Map, "Luoghi con coordinate", "Mapped places"),
    (Report::Descendants, "Discendenti", "Descendants"),
    (Report::Status, "Stato della ricerca", "Research status"),
    (
        Report::Today,
        "Oggi nella storia di famiglia",
        "On this day",
    ),
    (Report::Timeline, "Cronologia", "Timeline"),
    (
        Report::Statistics,
        "Statistiche familiari",
        "Family statistics",
    ),
    (Report::GivenNames, "Distribuzione dei nomi", "Given names"),
    (Report::Surnames, "Distribuzione dei cognomi", "Surnames"),
];

pub fn report_rows(
    data: &Data,
    report: Report,
    root: &str,
    other: &str,
    today: &str,
    language: usize,
) -> Vec<(String, String)> {
    let label = |key: &str| crate::report_language::label(key, language).to_owned();
    let mut rows = Vec::new();
    let event_row = |event: &Entity| {
        (
            format!(
                "{} · {}",
                display_date(&event.data.date),
                label(event_name(&event.data.event_type))
            ),
            [data.name(&event.data.owner_id), data.place(event)]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
        )
    };
    let list_people = |ids: Option<&Vec<String>>| {
        ids.into_iter()
            .flatten()
            .map(|id| data.name(id))
            .collect::<Vec<_>>()
            .join(", ")
    };
    match report {
        Report::Person | Report::Analysis | Report::Narrative => {
            if let Some(person) = data.get(root) {
                rows.push((
                    person.title.clone(),
                    person
                        .data
                        .names
                        .iter()
                        .skip(1)
                        .map(|name| name.display())
                        .collect::<Vec<_>>()
                        .join(", "),
                ));
                rows.push((label("Genitori"), list_people(data.parents.get(root))));
                rows.push((label("Partner"), list_people(data.partners.get(root))));
                rows.push((label("Figli"), list_people(data.children.get(root))));
                let life = elapsed(data.event(root, "BIRT"), data.event(root, "DEAT"));
                if report == Report::Analysis {
                    rows.push((
                        label("Età al decesso (anni)"),
                        life.map_or("—".into(), |years| format!("{years:.1}")),
                    ));
                    rows.push((
                        label("Ascendenti documentati"),
                        data.walk(root, true, usize::MAX)
                            .len()
                            .saturating_sub(1)
                            .to_string(),
                    ));
                }
                for event in data.owned(root).filter(|row| row.kind == Kind::Event) {
                    let date = display_date(&event.data.date);
                    if report == Report::Narrative {
                        let sentence = [
                            &label(event_name(&event.data.event_type)),
                            &person.title,
                            &date,
                            data.place(event),
                        ]
                        .into_iter()
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                        rows.push((label(event_name(&event.data.event_type)), sentence));
                    } else {
                        rows.push(event_row(event));
                    }
                }
                rows.extend(
                    data.owned(root)
                        .filter(|row| matches!(row.kind, Kind::Media | Kind::Note | Kind::Citation))
                        .map(|row| (row.title.clone(), row.data.text.clone())),
                );
            }
        }
        Report::Family => {
            for family in data.rows(Kind::Family).filter(|family| {
                family.id == other
                    || (other.is_empty()
                        && family
                            .data
                            .members
                            .iter()
                            .any(|member| member.person_id == root))
            }) {
                rows.push((
                    family.title.clone(),
                    family
                        .data
                        .members
                        .iter()
                        .map(|member| {
                            format!(
                                "{} · {}",
                                data.name(&member.person_id),
                                label(if member.role == Role::Partner {
                                    "Partner"
                                } else {
                                    "Figlio/a"
                                })
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                ));
                rows.extend(
                    data.owned(&family.id)
                        .filter(|row| row.kind == Kind::Event)
                        .map(event_row),
                );
            }
        }
        Report::Kinship => rows.extend(
            data.kinship(root, other)
                .into_iter()
                .map(|(id, relation)| (label(relation), data.name(&id).into())),
        ),
        Report::Descendants => rows.extend(data.walk(root, false, usize::MAX).into_iter().map(
            |(id, depth)| {
                (
                    format!("{} {depth}", label("Generazione")),
                    data.name(&id).into(),
                )
            },
        )),
        Report::Places | Report::Map => rows.extend(
            data.rows(Kind::Place)
                .filter(|place| {
                    report == Report::Places
                        || place.data.latitude.zip(place.data.longitude).is_some()
                })
                .map(|place| {
                    let location = place
                        .data
                        .latitude
                        .zip(place.data.longitude)
                        .map_or(String::new(), |(lat, lon)| format!("{lat:.4}, {lon:.4}"));
                    (
                        place.title.clone(),
                        [place.data.place_category.as_str(), location.as_str()]
                            .into_iter()
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join(" · "),
                    )
                }),
        ),
        Report::Events
        | Report::Marriages
        | Report::Anniversaries
        | Report::Today
        | Report::Timeline => {
            let mut events = data
                .rows(Kind::Event)
                .filter(|event| match report {
                    Report::Marriages => event.data.event_type == "MARR",
                    Report::Anniversaries => {
                        ["BIRT", "MARR", "DEAT"].contains(&event.data.event_type.as_str())
                            && anniversary(&event.data.date).is_some()
                    }
                    Report::Today => {
                        anniversary(&event.data.date).is_some_and(|date| date == today)
                    }
                    _ => !event.data.date.is_empty(),
                })
                .collect::<Vec<_>>();
            if matches!(report, Report::Anniversaries | Report::Today) {
                events.sort_by_key(|event| anniversary(&event.data.date));
            } else {
                events.sort_by_key(|event| {
                    (
                        date::ordering_key(&event.data.date).is_none(),
                        date::ordering_key(&event.data.date),
                    )
                });
            }
            rows.extend(events.into_iter().map(event_row));
        }
        Report::People => rows.extend(data.rows(Kind::Person).map(|person| {
            let vital = ["BIRT", "DEAT"]
                .into_iter()
                .filter_map(|tag| data.event(&person.id, tag))
                .map(|event| display_date(&event.data.date))
                .collect::<Vec<_>>()
                .join(" – ");
            (person.title.clone(), vital)
        })),
        Report::Sources => rows.extend(
            data.rows(Kind::Source)
                .map(|row| (row.title.clone(), row.data.author.clone())),
        ),
        Report::Tasks => rows.extend(data.rows(Kind::Task).map(|row| {
            (
                row.title.clone(),
                format!(
                    "{} · {}",
                    label(if row.data.done { "Conclusa" } else { "Aperta" }),
                    row.data.text
                ),
            )
        })),
        Report::Features => rows.extend(
            data.rows(Kind::Note)
                .chain(data.rows(Kind::Event).filter(|event| {
                    !["BIRT", "MARR", "DEAT", "BURI"].contains(&event.data.event_type.as_str())
                }))
                .map(|row| {
                    (
                        if row.title.is_empty() {
                            label(event_name(&row.data.event_type))
                        } else {
                            row.title.clone()
                        },
                        format!("{} · {}", data.name(&row.data.owner_id), row.data.text),
                    )
                }),
        ),
        Report::Plausibility => {
            for person in data.rows(Kind::Person) {
                let born = data.event(&person.id, "BIRT");
                if let Some(age) = elapsed(born, data.event(&person.id, "DEAT")) {
                    if !(0. ..=120.).contains(&age) {
                        rows.push((
                            person.title.clone(),
                            format!("{} ({age:.1})", label("Età al decesso da verificare")),
                        ));
                    }
                }
                for parent in data.parents.get(&person.id).into_iter().flatten() {
                    if let Some(age) = elapsed(data.event(parent, "BIRT"), born) {
                        if !(12. ..=90.).contains(&age) {
                            rows.push((
                                person.title.clone(),
                                format!(
                                    "{} · {} ({age:.1})",
                                    label("Età del genitore alla nascita"),
                                    data.name(parent)
                                ),
                            ));
                        }
                    }
                }
            }
        }
        Report::Status => {
            for (kind, key) in [
                (Kind::Person, "Persone"),
                (Kind::Family, "Famiglie"),
                (Kind::Event, "Eventi"),
                (Kind::Source, "Fonti"),
                (Kind::Citation, "Citazioni"),
                (Kind::Media, "Allegati"),
            ] {
                rows.push((label(key), data.rows(kind).count().to_string()));
            }
            rows.push((
                label("Persone senza data di nascita"),
                data.rows(Kind::Person)
                    .filter(|person| {
                        data.event(&person.id, "BIRT")
                            .is_none_or(|event| event.data.date.is_empty())
                    })
                    .count()
                    .to_string(),
            ));
            rows.push((
                label("Attività aperte"),
                data.rows(Kind::Task)
                    .filter(|row| !row.data.done)
                    .count()
                    .to_string(),
            ));
        }
        Report::Statistics => {
            let ages = data.rows(Kind::Person).filter_map(|person| {
                elapsed(
                    data.event(&person.id, "BIRT"),
                    data.event(&person.id, "DEAT"),
                )
            });
            rows.push((label("Età media al decesso"), average(ages)));
            let mut marriage_ages = Vec::new();
            let mut first_child = Vec::new();
            let mut months = BTreeMap::<String, usize>::new();
            for family in data.rows(Kind::Family) {
                if let Some(wedding) = data.event(&family.id, "MARR") {
                    for partner in family
                        .data
                        .members
                        .iter()
                        .filter(|member| member.role == Role::Partner)
                    {
                        marriage_ages.extend(elapsed(
                            data.event(&partner.person_id, "BIRT"),
                            Some(wedding),
                        ));
                    }
                    if let Some(first) = family
                        .data
                        .members
                        .iter()
                        .filter(|member| member.role == Role::Child)
                        .filter_map(|member| {
                            elapsed(Some(wedding), data.event(&member.person_id, "BIRT"))
                        })
                        .filter(|delta| *delta >= 0.)
                        .min_by(f64::total_cmp)
                    {
                        first_child.push(first);
                    }
                    if let Some(parts) = anniversary(&wedding.data.date) {
                        *months.entry(parts[..2].to_owned()).or_default() += 1;
                    }
                }
            }
            rows.push((label("Età media al matrimonio"), average(marriage_ages)));
            rows.push((
                label("Anni medi dal matrimonio al primo figlio"),
                average(first_child),
            ));
            rows.extend(months.into_iter().map(|(month, count)| {
                (
                    format!("{} · {} {month}", label("Matrimoni"), label("Mese")),
                    count.to_string(),
                )
            }));
        }
        Report::GivenNames | Report::Surnames => {
            let mut counts = BTreeMap::<String, usize>::new();
            for name in data
                .rows(Kind::Person)
                .filter_map(|person| person.data.names.first())
            {
                let name = if report == Report::GivenNames {
                    &name.given
                } else {
                    &name.surname
                };
                if !name.trim().is_empty() {
                    *counts.entry(name.trim().to_owned()).or_default() += 1;
                }
            }
            let mut distribution: Vec<_> = counts.into_iter().collect();
            distribution.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            rows.extend(
                distribution
                    .into_iter()
                    .map(|(name, count)| (name, count.to_string())),
            );
        }
    }
    rows
}

fn anniversary(date: &str) -> Option<String> {
    let formatted = display_date(date);
    let (day, rest) = formatted.split_once('/')?;
    let (month, _) = rest.split_once('/')?;
    if day.len() == 2 && month.len() == 2 {
        Some(format!("{month}/{day}"))
    } else {
        None
    }
}

pub fn elapsed(start: Option<&Entity>, end: Option<&Entity>) -> Option<f64> {
    let instant = |event: &Entity| {
        let parsed = date::parse(&event.data.date)?;
        (parsed.qualifier == date::Qualifier::Exact)
            .then_some(parsed.start)
            .flatten()
    };
    Some((instant(end?)? - instant(start?)?) as f64 / 365.2425)
}

fn average(values: impl IntoIterator<Item = f64>) -> String {
    let (sum, count) = values
        .into_iter()
        .filter(|number| (0. ..=120.).contains(number))
        .fold((0., 0), |(sum, count), number| (sum + number, count + 1));
    if count == 0 {
        "—".into()
    } else {
        format!("{:.1} (n={count})", sum / f64::from(count))
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct MapPoint {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub lat: f64,
    pub lon: f64,
    pub weight: f64,
}

pub fn migration(data: &Data, id: &str, from: &str, to: &str) -> Vec<MapPoint> {
    let lo = from.parse::<i32>().unwrap_or(i32::MIN);
    let hi = to.parse::<i32>().unwrap_or(i32::MAX);
    let mut events = data
        .owned(id)
        .filter_map(|e| {
            if e.kind != Kind::Event
                || !matches!(
                    e.data.event_type.as_str(),
                    "BIRT" | "RESI" | "EMIG" | "IMMI" | "DEAT"
                )
            {
                return None;
            }
            let year = year(&e.data.date)?;
            if !(lo..=hi).contains(&year) {
                return None;
            }
            let place = data.get(&e.data.place_id)?;
            Some((
                date::ordering_key(&e.data.date),
                MapPoint {
                    id: e.id.clone(),
                    name: format!("{year} · {}", place.title),
                    summary: event_name(&e.data.event_type).into(),
                    lat: place.data.latitude?,
                    lon: place.data.longitude?,
                    weight: 1.,
                },
            ))
        })
        .collect::<Vec<_>>();
    events.sort_by_key(|(date, _)| *date);
    events.into_iter().map(|(_, point)| point).collect()
}

pub fn map_points(
    data: &Data,
    event: &str,
    measure: &str,
    since: &str,
    until: &str,
) -> Vec<MapPoint> {
    let start = since.parse::<i32>().ok();
    let end = until.parse::<i32>().ok();
    let mut points = BTreeMap::<String, (MapPoint, u32)>::new();
    for row in data.rows(Kind::Event) {
        if !event.is_empty() && row.data.event_type != event {
            continue;
        }
        if let Some(year) = year(&row.data.date) {
            if start.is_some_and(|from| year < from) || end.is_some_and(|to| year > to) {
                continue;
            }
        } else if start.is_some() || end.is_some() {
            continue;
        }
        let Some(place) = data.get(&row.data.place_id) else {
            continue;
        };
        let Some((lat, lon)) = place.data.latitude.zip(place.data.longitude) else {
            continue;
        };
        if !(-90. ..=90.).contains(&lat) || !(-180. ..=180.).contains(&lon) {
            continue;
        }
        let value = if measure == "age" {
            let Some(age) = elapsed(data.event(&row.data.owner_id, "BIRT"), Some(row)) else {
                continue;
            };
            if !(0. ..=120.).contains(&age) {
                continue;
            }
            age
        } else {
            1.
        };
        let (point, count) = points.entry(place.id.clone()).or_insert_with(|| {
            (
                MapPoint {
                    id: place.id.clone(),
                    name: place.title.clone(),
                    summary: String::new(),
                    lat,
                    lon,
                    weight: 0.,
                },
                0,
            )
        });
        *count += 1;
        point.weight += value;
    }
    points
        .into_values()
        .map(|(mut point, count)| {
            if measure == "age" {
                point.weight /= f64::from(count);
                point.summary = format!(
                    "{} {:.1} · {} {count}",
                    crate::locale::tr("Età media all’evento"),
                    point.weight,
                    crate::locale::tr("Eventi")
                );
            } else {
                point.summary = format!("{} {count}", crate::locale::tr("Eventi"));
            }
            point
        })
        .collect()
}

pub fn local_places(query: &str) -> Vec<crate::macos_platform::SearchPlace> {
    type Place = (String, String, f64, f64, Vec<String>);
    static PLACES: std::sync::OnceLock<Vec<(String, Place)>> = std::sync::OnceLock::new();
    let terms = normalized(&query.replace(',', " "));
    let terms: Vec<_> = terms.split_whitespace().collect();
    if terms.is_empty() {
        return vec![];
    }
    let places = PLACES.get_or_init(|| {
        let capitals: Vec<Place> =
            serde_json::from_str(include_str!("../assets/places.json")).expect("Natural Earth");
        include_str!("../assets/cities.jsonl")
            .lines()
            .map(|line| serde_json::from_str::<Place>(line).expect("GeoNames"))
            .chain(capitals)
            .map(|p| (normalized(&format!("{} {} {}", p.0, p.1, p.4.join(" "))), p))
            .collect()
    });
    let mut matches: Vec<_> = places
        .iter()
        .filter(|(index, _)| terms.iter().all(|word| index.contains(word)))
        .collect();
    matches.sort_by_key(|(index, p)| {
        let exact = p.0.eq_ignore_ascii_case(query.trim());
        let alias = p.4.iter().any(|a| a.eq_ignore_ascii_case(query.trim()));
        (
            !exact,
            !alias,
            !index.starts_with(terms[0]),
            !p.1.ends_with("Italia"),
        )
    });
    matches
        .into_iter()
        .take(12)
        .map(
            |(_, (name, country, lat, lon, aliases))| crate::macos_platform::SearchPlace {
                name: name.clone(),
                summary: country.clone(),
                lat: *lat,
                lon: *lon,
                aliases: aliases.clone(),
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        paper,
        visual_chart::{Chart, ChartStyle, CHARTS},
    };

    #[test]
    fn migration_requires_date_and_location_and_orders_stops() {
        let mut rows = vec![];
        for (id, year, lat) in [
            ("Rome", "1935", Some(41.9)),
            ("Missing", "1919", None),
            ("Milan", "1911", Some(45.46)),
            ("Undated", "", Some(42.)),
        ] {
            let mut place = Entity::new(id, Kind::Place, id);
            place.data.latitude = lat;
            place.data.longitude = Some(12.);
            rows.push(place);
            let mut event = Entity::new(format!("e{id}"), Kind::Event, "");
            event.data.owner_id = "owner".into();
            event.data.place_id = id.into();
            event.data.date = year.into();
            event.data.event_type = "RESI".into();
            rows.push(event);
        }
        let data = Data::new(rows);
        let stops = migration(&data, "owner", "", "");
        assert_eq!(stops.len(), 2);
        assert!(stops[0].name.ends_with("Milan"));
        assert_eq!(migration(&data, "owner", "1935", "1935").len(), 1);
        assert!(migration(&data, "other", "", "").is_empty());
    }
    #[test]
    fn sample_exploration_connects_filters_kinship_and_geography() -> Result<()> {
        let data = Data::new(sample()?);
        let root = data
            .rows(Kind::Person)
            .find(|row| row.title == "Bianca Belli")
            .unwrap();
        let other = data
            .rows(Kind::Person)
            .find(|row| row.title == "Arturo Belli")
            .unwrap();
        assert_eq!(
            data.kinship(&root.id, &other.id)
                .iter()
                .map(|(person, _)| data.name(person))
                .collect::<Vec<_>>(),
            [
                "Bianca Belli",
                "Leone Belli",
                "Vittorio Belli",
                "Arturo Belli"
            ]
        );
        let rule = SmartFilter {
            name: "Ramo Belli".into(),
            kind: Kind::Person,
            any: false,
            rules: vec![
                Rule {
                    field: "surname".into(),
                    terms: "Bélli|Rossi".into(),
                },
                Rule {
                    field: "born".into(),
                    terms: "1905..1920".into(),
                },
            ],
        };
        assert_eq!(
            search(&data, &rule)
                .iter()
                .map(|row| row.title.as_str())
                .collect::<Vec<_>>(),
            ["Bianca Belli"]
        );
        let points = map_points(&data, "BIRT", "count", "1900", "1930");
        assert_eq!(points[0].name, "Orvieto, Terni, Italia");
        assert_eq!(points[0].weight, 1.);
        assert!(local_places("Roma")
            .iter()
            .any(|place| place.name == "Rome"));
        for &(kind, title) in CHARTS {
            let chart = Chart::make(&data, kind, &root.id, &other.id, 4);
            assert!(!chart.nodes.is_empty());
            let style = ChartStyle::default();
            assert!(chart.svg(&style, title, kind).contains("Bianca Belli"));
            let pdf = chart.pdf(&style, title, 2, 2);
            assert!(String::from_utf8_lossy(&pdf).contains("/Count 4"));
        }
        let doc = paper::html(
            "pl",
            "Raport",
            "Adelasia",
            &[("Łódź".into(), "<dane>".into())],
            "",
            0x5279a9,
        );
        assert!(doc.contains(r#"lang="pl""#));
        assert!(doc.contains("&lt;dane&gt;"));
        Ok(())
    }
}

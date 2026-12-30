//! Portable biography, Wiki markup and self-contained family book.
use crate::{
    index::Data,
    locale::tr,
    store::{write_atomic, Result, Store},
};
use genealogy_core::model::{Entity, Kind};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::path::Path;

const MONTHS: [&str; 12] = [
    "gennaio",
    "febbraio",
    "marzo",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "agosto",
    "settembre",
    "ottobre",
    "novembre",
    "dicembre",
];

fn format_date(raw: &str, language: usize) -> String {
    let translate = |key: &'static str| crate::locale::translate(key, language);
    let words = raw.split_whitespace().collect::<Vec<_>>();
    words
        .iter()
        .copied()
        .enumerate()
        .map(|(i, word)| match word {
            "ABT" | "CAL" | "EST" => translate("circa").to_owned(),
            "BET" => translate("tra").to_owned(),
            "AND" => translate("e").to_owned(),
            "BEF" => translate("prima del").to_owned(),
            "AFT" => translate("dopo il").to_owned(),
            "FROM" => translate("dal").to_owned(),
            "TO" => translate("al").to_owned(),
            other => [
                "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
            ]
            .iter()
            .position(|m| *m == other)
            .map_or_else(
                || other.to_owned(),
                |month| {
                    let name = translate(MONTHS[month]);
                    let day = i > 0 && words[i - 1].parse::<u8>().is_ok();
                    let year = words.get(i + 1).is_some_and(|v| v.parse::<i32>().is_ok());
                    match language {
                        5 if day => format!(". {name}"),
                        6 | 7 => format!(
                            "{}{name}{}",
                            if day { "de " } else { "" },
                            if year { " de" } else { "" }
                        ),
                        _ => name.to_owned(),
                    }
                },
            ),
        })
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" . ", ". ")
}

pub fn article_date(raw: &str) -> String {
    format_date(raw, crate::locale::current())
}

pub fn event_label(event: &Entity) -> String {
    let code = event.data.event_type.as_str();
    let label = crate::index::event_name(code);
    let detail = event.title.trim();
    if detail == code || detail == label || detail == tr(label) {
        tr(label).to_owned()
    } else {
        join(&[tr(label), detail], " · ")
    }
}

pub fn join(parts: &[&str], sep: &str) -> String {
    parts
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(sep)
}

pub fn vital(data: &Data, event: Option<&Entity>) -> String {
    let Some(event) = event else {
        return String::new();
    };
    let city = data.place(event).split(',').next().unwrap_or_default();
    join(&[city, &article_date(&event.data.date)], ", ")
}
pub fn profession<'a>(data: &'a Data, p: &'a Entity) -> &'a str {
    if !p.data.wiki_activity.trim().is_empty() {
        return p.data.wiki_activity.trim();
    }
    data.event(&p.id, "OCCU")
        .map(|e| e.title.trim())
        .filter(|t| !matches!(*t, "Professione" | "OCCU"))
        .unwrap_or_default()
}

pub fn lead(data: &Data, p: &Entity) -> String {
    let birth = vital(data, data.event(&p.id, "BIRT"));
    let death = data.event(&p.id, "DEAT");
    let end = vital(data, death);
    let dates = match (birth.is_empty(), end.is_empty()) {
        (false, false) => format!(" ({birth} – {end})"),
        (false, true) => format!(" ({birth})"),
        (true, false) => format!(" († {end})"),
        _ => String::new(),
    };
    let job = profession(data, p);
    let nationality = p.data.wiki_nationality.trim();
    let language = crate::locale::current();
    if language != 0 {
        // Free-form fields are authored by the user. Avoid inflecting or translating them.
        let role = if language == 1 {
            join(&[nationality, job], " ")
        } else {
            join(&[job, nationality], ", ")
        };
        if role.is_empty() {
            return format!("{dates}.");
        }
        if language == 1 && (death.is_some() || p.data.living) {
            let verb = if death.is_some() { "was" } else { "is" };
            let article = if job.is_empty() {
                ""
            } else if role.to_lowercase().starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an "
            } else {
                "a "
            };
            return format!("{dates} {verb} {article}{role}.");
        }
        return format!("{dates}, {role}.");
    }
    let role = join(&[job, nationality], " ");
    if role.is_empty() {
        return format!("{dates}.");
    }
    let feminine = p.data.sex == "F";
    // A missing death record is not evidence that the subject is still living.
    if !matches!(p.data.sex.as_str(), "M" | "F") || (!p.data.living && death.is_none()) {
        return format!("{dates}, {role}.");
    }
    let verb = if death.is_none() {
        "è"
    } else if feminine {
        "è stata"
    } else {
        "è stato"
    };
    let lower = job.to_lowercase();
    let vowel = |c: char| "aeiou".contains(c);
    let special = lower.starts_with(['z', 'x', 'y'])
        || lower.starts_with("gn")
        || lower.starts_with("pn")
        || lower.starts_with("ps")
        || (lower.starts_with('s') && lower.chars().nth(1).is_some_and(|c| !vowel(c)));
    let article = if job.is_empty() {
        ""
    } else if feminine && lower.starts_with(vowel) {
        "un’"
    } else if feminine {
        "una "
    } else if special {
        "uno "
    } else {
        "un "
    };
    format!("{dates} {verb} {article}{role}.")
}

pub fn wikitext(data: &Data, p: &Entity) -> String {
    let mut out = String::from("{{Bio\n");
    let mut field = |key: &str, value: &str| {
        let clean = value.replace(['\n', '\r'], " ").replace('|', "{{!}}");
        let _ = writeln!(out, "|{key} = {clean}");
    };
    if let Some(name) = p.data.names.first() {
        field("Nome", &join(&[&name.prefix, &name.given], " "));
        field("Cognome", &name.surname);
    } else {
        field("Nome", &p.title);
    }
    field(
        "Sesso",
        match p.data.sex.as_str() {
            "M" => "M",
            "F" => "F",
            _ => "",
        },
    );
    for (tag, kind) in [("BIRT", "Nascita"), ("DEAT", "Morte")] {
        let event = data.event(&p.id, tag);
        let city = event
            .and_then(|e| data.place(e).split(',').next())
            .unwrap_or_default();
        field(&format!("Luogo{kind}"), city);
        let date = event
            .map(|e| format_date(&e.data.date, 0))
            .unwrap_or_default();
        let (day, year) = match date.rsplit_once(' ') {
            Some((day, year))
                if MONTHS.iter().any(|m| day.ends_with(m)) && year.parse::<u32>().is_ok() =>
            {
                (day, year)
            }
            _ => ("", date.as_str()),
        };
        field(&format!("GiornoMese{kind}"), day);
        field(&format!("Anno{kind}"), year);
    }
    field("Attività", profession(data, p));
    field("Nazionalità", &p.data.wiki_nationality);
    out.push_str("}}\n\n");
    out.push_str(&p.data.wiki_body);
    out
}

// Display-only projection for existing records. Never rewrite the stored wikitext
// on read. Match whole boilerplate lines only, including the recorded place/date.
pub fn article_body(data: &Data, p: &Entity, text: &str) -> String {
    if text.trim().is_empty() {
        return String::new();
    }
    let mut redundant = vec![format!("{}{}", p.title, lead(data, p))];
    for (tag, forms) in [
        ("BIRT", &["è nato", "è nata", "nacque"][..]),
        (
            "DEAT",
            &["è deceduto", "è deceduta", "è morto", "è morta", "morì"][..],
        ),
    ] {
        let Some(event) = data.event(&p.id, tag) else {
            continue;
        };
        let city = data.place(event).split(',').next().unwrap_or("").trim();
        let date = format_date(&event.data.date, 0);
        if city.is_empty() || date.is_empty() {
            continue;
        }
        let prep = if date.parse::<u32>().is_ok() {
            "nel"
        } else {
            "il"
        };
        let english = format_date(&event.data.date, 1);
        let action = if tag == "BIRT" { "was born" } else { "died" };
        let on = if english.parse::<u32>().is_ok() {
            "in"
        } else {
            "on"
        };
        redundant.push(format!("{} {action} in {city} {on} {english}.", p.title));
        for verb in forms {
            let sentence = format!("{verb} a {city} {prep} {date}.");
            redundant.push(format!("{} {sentence}", p.title));
            if tag == "DEAT" {
                redundant.push(sentence.replacen('è', "È", 1));
            }
        }
        let what = if tag == "BIRT" {
            "La nascita"
        } else {
            "La morte"
        };
        redundant.push(format!(
            "{what} di {} è documentata a {city} {prep} {date}.",
            p.title
        ));
    }
    let mut lines = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("==") && line.ends_with("==") {
            let heading = line.trim_matches('=').trim().to_lowercase();
            if matches!(
                heading.as_str(),
                "biografia"
                    | "biography"
                    | "narrative"
                    | "biographie"
                    | "биография"
                    | "biografie"
                    | "biografía"
            ) {
                continue;
            }
        }
        if !redundant.iter().any(|s| s == line) {
            lines.push(line);
        }
    }
    lines.join("\n").trim().to_owned()
}

#[cfg(native_mac)]
pub fn assistant_body(data: &Data, p: &Entity, raw: &str) -> String {
    let mut output = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in raw.lines().map(str::trim) {
        if line.is_empty() || line.starts_with("```") {
            continue;
        }
        let title = line.trim_start_matches('#').trim();
        let line = if line.starts_with("# ") || line.starts_with("## ") || line.starts_with("### ")
        {
            if title == p.title {
                continue;
            }
            format!("== {title} ==")
        } else {
            line.to_owned()
        };
        if seen.insert(line.clone()) {
            output.push(line);
        }
    }
    article_body(data, p, &output.join("\n\n"))
}

// Only the primary event for each vital tag is already covered by the lead.
pub fn in_lead(data: &Data, p: &Entity, e: &Entity) -> bool {
    matches!(e.data.event_type.as_str(), "BIRT" | "DEAT")
        && data
            .event(&p.id, &e.data.event_type)
            .is_some_and(|primary| primary.id == e.id)
}

pub fn local(data: &Data, p: &Entity) -> String {
    let mut lines = Vec::new();
    let mut events = data
        .owned(&p.id)
        .filter(|e| e.kind == Kind::Event)
        .collect::<Vec<_>>();
    events.sort_by_key(|e| genealogy_core::date::ordering_key(&e.data.date));
    for e in events {
        let what = match e.data.event_type.as_str() {
            // Birth and death already appear in the generated lead.
            "RESI" => "La residenza",
            "EMIG" => "L’emigrazione",
            "IMMI" => "L’immigrazione",
            "BURI" => "La sepoltura",
            _ => continue,
        };
        let city = data.place(e).split(',').next().unwrap_or("").trim();
        if e.data.date.is_empty() && city.is_empty() {
            continue;
        }
        if crate::locale::current() != 0 {
            let label = tr(crate::index::event_name(&e.data.event_type));
            lines.push(format!(
                "{} — {}.",
                p.title,
                join(&[label, city, &article_date(&e.data.date)], ", ")
            ));
            continue;
        }
        let mut line = format!("{what} di {} è documentata", p.title);
        if !city.is_empty() {
            line.push_str(&format!(" a {city}"))
        }
        if !e.data.date.is_empty() {
            let date = article_date(&e.data.date);
            if date.parse::<i32>().is_ok() {
                line.push_str(&format!(" nel {date}"))
            } else if date
                .split_whitespace()
                .next()
                .is_some_and(|s| s.parse::<u32>().is_ok())
            {
                line.push_str(&format!(" il {date}"))
            } else {
                line.push_str(&format!(" ({date})"))
            }
        }
        line.push('.');
        lines.push(line);
    }
    if let Some(ids) = data.children.get(&p.id) {
        let names = ids
            .iter()
            .map(|id| format!("[[{}]]", data.name(id)))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "{} {names}.",
            tr("Tra i figli di {} si annoverano").replace("{}", &p.title)
        ));
    }
    lines.join("\n\n")
}
pub fn escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

// Follow the original owner chain, including source documents attached
// to citations on individual events. Never infer ownership from a surname.
pub fn documents<'a>(data: &'a Data, p: &Entity) -> Vec<&'a Entity> {
    let mut list = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::from([p.id.clone()]);
    while let Some(id) = queue.pop_front() {
        if !seen.insert(id.clone()) {
            continue;
        }
        if let Some(e) = data.get(&id) {
            if matches!(
                e.kind,
                Kind::Citation | Kind::Source | Kind::Media | Kind::Note
            ) {
                list.push(e);
            }
            if e.kind == Kind::Citation && !e.data.source_id.is_empty() {
                queue.push_back(e.data.source_id.clone());
            }
        }
        queue.extend(data.owned(&id).map(|e| e.id.clone()));
    }
    list
}
pub fn document_name(data: &Data, d: &Entity) -> String {
    let title = if d.kind == Kind::Citation {
        data.get(&d.data.source_id)
            .map_or(d.title.as_str(), |s| &s.title)
    } else {
        &d.title
    };
    let label = match d.kind {
        Kind::Source => "Fonte",
        Kind::Note => "Nota",
        Kind::Citation => "Citazione",
        _ => "Documento",
    };
    [
        tr(label),
        title,
        &d.data.page,
        &d.data.text,
        &d.data.file_name,
    ]
    .into_iter()
    .filter(|s| !s.trim().is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

pub fn inline_html(
    mut line: &str,
    names: &std::collections::HashMap<String, Option<usize>>,
) -> String {
    let mut out = String::new();
    while let Some((pos, marker)) = ["[[", "'''''", "'''", "''"]
        .into_iter()
        .filter_map(|m| line.find(m).map(|pos| (pos, m)))
        .min_by_key(|(pos, _)| *pos)
    {
        let close = if marker == "[[" { "]]" } else { marker };
        let Some((part, rest)) = line[pos + marker.len()..].split_once(close) else {
            break;
        };
        out.push_str(&escape(&line[..pos]));
        if marker == "[[" {
            let (name, label) = part.split_once('|').unwrap_or((part, part));
            if let Some(Some(n)) = names.get(&name.trim().to_lowercase()) {
                let _ = write!(out, "<a href=\"#p{n}\">{}</a>", escape(label));
            } else {
                out.push_str(&escape(label));
            }
        } else {
            let (start, end) = match marker.len() {
                2 => ("<i>", "</i>"),
                3 => ("<b>", "</b>"),
                _ => ("<b><i>", "</i></b>"),
            };
            let _ = write!(out, "{start}{}{end}", escape(part));
        }
        line = rest;
    }
    out.push_str(&escape(line));
    out
}

pub fn order(data: &Data) -> Vec<String> {
    let mut ids: Vec<String> = data.rows(Kind::Person).map(|p| p.id.clone()).collect();
    ids.sort_by_cached_key(|id| {
        data.get(id).and_then(|p| p.data.names.first()).map_or_else(
            || data.name(id).to_lowercase(),
            |name| format!("{} {}", name.surname, name.given).to_lowercase(),
        )
    });
    ids
}
pub fn html(title: &str, ids: &[String], data: &Data, store: Option<&Store>) -> String {
    let title = escape(title);
    let mut html = format!(
        r#"<!doctype html><html><meta charset="utf-8"><title>{title}</title><style>body{{margin:3rem auto;max-width:48rem;padding:1rem;font:18px/1.6 Georgia;color:#20232b}}a{{color:#24598a}}article{{break-before:page;border-top:1px solid #bbb;margin-top:3rem}}img{{float:right;width:9rem}}p{{white-space:pre-wrap}}</style><body><h1 id="index">{title}</h1><small>AdelasiaWiki · Yorivel Software</small><ol>"#
    );
    for (i, id) in ids.iter().enumerate() {
        let _ = write!(
            html,
            "<li><a href=\"#p{i}\">{}</a></li>",
            escape(data.name(id))
        );
    }
    html.push_str("</ol>");
    let pages: std::collections::HashMap<_, _> =
        ids.iter().enumerate().map(|(i, id)| (id, i)).collect();
    let mut names = std::collections::HashMap::new();
    for (i, id) in ids.iter().enumerate() {
        names
            .entry(data.name(id).to_lowercase())
            .and_modify(|n| *n = None)
            .or_insert(Some(i));
    }
    for (i, id) in ids.iter().enumerate() {
        let Some(p) = data.get(id) else { continue };
        let _ = write!(html, "<article id=\"p{i}\"><h1>{}</h1>", escape(&p.title));
        if let Some(url) = store.and_then(|db| db.person_portrait(id).ok().flatten()) {
            let _ = write!(html, "<img alt=\"\" src=\"{}\">", escape(&url));
        }
        let _ = write!(
            html,
            "<p><b>{}</b>{}</p>",
            escape(&p.title),
            escape(&lead(data, p))
        );
        for line in article_body(data, p, &p.data.wiki_body)
            .lines()
            .filter(|l| !l.is_empty())
        {
            let heading = line.starts_with("==") && line.ends_with("==");
            let tag = if heading { "h2" } else { "p" };
            let text = if heading {
                escape(line.trim_matches('=').trim())
            } else {
                inline_html(line, &names)
            };
            let _ = write!(html, "<{tag}>{text}</{tag}>");
        }
        for (name, links) in [
            ("Genitori", &data.parents),
            ("Partner", &data.partners),
            ("Figli", &data.children),
        ] {
            if let Some(ids) = links.get(id) {
                let _ = write!(html, "<p><b>{}</b> ", escape(tr(name)));
                for other in ids {
                    if let Some(n) = pages.get(other) {
                        let _ = write!(html, "<a href=\"#p{n}\">{}</a> ", escape(data.name(other)));
                    }
                }
                html.push_str("</p>");
            }
        }
        for e in data
            .owned(id)
            .filter(|e| e.kind == Kind::Event && !in_lead(data, p, e))
        {
            let _ = write!(
                html,
                "<p>{} · {} · {}</p>",
                escape(&event_label(e)),
                escape(&article_date(&e.data.date)),
                escape(data.place(e))
            );
        }
        for d in documents(data, p) {
            let _ = write!(html, "<p>{}</p>", escape(&document_name(data, d)));
        }
        let _ = write!(html, "<a href=\"#index\">{}</a></article>", tr("Indice"));
    }
    html.push_str("</body></html>");
    html
}

pub fn person<'a>(data: &'a Data, id: &str) -> Result<&'a Entity> {
    data.get(id)
        .filter(|p| p.kind == Kind::Person)
        .ok_or_else(|| "Unknown person".into())
}

pub fn page(data: &Data, store: &Store, id: &str) -> Result<Value> {
    let p = person(data, id)?;
    let mut events = data
        .owned(id)
        .filter(|e| e.kind == Kind::Event)
        .collect::<Vec<_>>();
    events.sort_by_key(|e| genealogy_core::date::ordering_key(&e.data.date));
    Ok(json!({
        "person":p,
        "portrait":store.person_portrait(id)?,
        "lead":lead(data,p),
        "draft":local(data,p),
        "body":article_body(data,p,&p.data.wiki_body),
        "parents":data.parents.get(id).cloned().unwrap_or_default(),
        "partners":data.partners.get(id).cloned().unwrap_or_default(),
        "children":data.children.get(id).cloned().unwrap_or_default(),
        "events":events.into_iter().filter(|e| !in_lead(data,p,e)).map(|e| join(&[&article_date(&e.data.date),&event_label(e),data.place(e)]," · ")).collect::<Vec<_>>(),
        "documents":documents(data,p).into_iter().map(|d|json!({"id":d.id,"label":document_name(data,d)})).collect::<Vec<_>>()
    }))
}

pub fn write(store: &Store, path: &Path, extension: &str, text: &str) -> Result<()> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        || (path.exists() && path.canonicalize()? == store.path)
    {
        return Err(format!("Choose a .{extension} file outside the active database.").into());
    }
    write_atomic(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_biography_does_not_repeat_the_lead_or_erase_authored_details() {
        let mut p = Entity::new("p", Kind::Person, "Paolo Verdi");
        let event = |tag: &str, place: &str, date: &str| {
            let mut e = Entity::new(tag, Kind::Event, "");
            e.data.owner_id = p.id.clone();
            e.data.event_type = tag.into();
            e.data.place_text = place.into();
            e.data.date = date.into();
            e
        };
        let birth = event("BIRT", "Bari, Italia", "1 MAY 1900");
        let death = event("DEAT", "Roma", "2 JUN 1980");
        let old="== Biografia ==\nPaolo Verdi è nato a Bari il 1 maggio 1900.\n\nÈ deceduto a Roma il 2 giugno 1980.";
        p.data.wiki_body = old.into();
        let data = Data::new(vec![p.clone(), birth, death]);
        assert_eq!(article_body(&data, &p, old), "");
        let extra="== Studi ==\nPaolo Verdi è nato a Bari il 1 maggio 1900, secondo [[Ada]].\nÈ deceduto a Roma il 2 giugno 1981.";
        assert_eq!(article_body(&data, &p, &format!("{old}\n{extra}")), extra);
        let book = html("Test", std::slice::from_ref(&p.id), &data, None);
        assert_eq!(book.matches("1 maggio 1900").count(), 1);
        assert!(!book.contains("<h2>Biografia</h2>"));
        assert_eq!(data.get("p").unwrap().data.wiki_body, old);
        assert!(wikitext(&data, &p).contains(old));
    }
}

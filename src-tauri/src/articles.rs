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

pub fn italian_date(raw: &str) -> String {
    raw.split_whitespace()
        .map(|word| match word {
            "ABT" | "CAL" | "EST" => "circa",
            "BET" => "tra",
            "AND" => "e",
            "BEF" => "prima del",
            "AFT" => "dopo il",
            "FROM" => "dal",
            "TO" => "al",
            other => [
                "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
            ]
            .iter()
            .position(|m| *m == other)
            .map_or(other, |i| MONTHS[i]),
        })
        .collect::<Vec<_>>()
        .join(" ")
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
    join(&[city, &italian_date(&event.data.date)], ", ")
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
            .map(|e| italian_date(&e.data.date))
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

pub fn local(data: &Data, p: &Entity) -> String {
    let mut lines = Vec::new();
    let mut events = data
        .owned(&p.id)
        .filter(|e| e.kind == Kind::Event)
        .collect::<Vec<_>>();
    events.sort_by_key(|e| genealogy_core::date::ordering_key(&e.data.date));
    for e in events {
        let what = match e.data.event_type.as_str() {
            "BIRT" => "La nascita",
            "DEAT" => "La morte",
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
        let mut line = format!("{what} di {} è documentata", p.title);
        if !city.is_empty() {
            line.push_str(&format!(" a {city}"))
        }
        if !e.data.date.is_empty() {
            let date = italian_date(&e.data.date);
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
        lines.push(format!("Tra i figli di {} si annoverano {names}.", p.title));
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
        for line in p.data.wiki_body.lines() {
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
        for e in data.owned(id).filter(|e| e.kind == Kind::Event) {
            let _ = write!(
                html,
                "<p>{} · {} · {}</p>",
                escape(&e.title),
                escape(&e.data.date),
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
        "parents":data.parents.get(id).cloned().unwrap_or_default(),
        "partners":data.partners.get(id).cloned().unwrap_or_default(),
        "children":data.children.get(id).cloned().unwrap_or_default(),
        "events":events.into_iter().map(|e| join(&[&italian_date(&e.data.date),&e.title,data.place(e)]," · ")).collect::<Vec<_>>(),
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

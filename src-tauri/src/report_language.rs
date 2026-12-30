pub const LANGUAGES: &[(usize, &str)] = &[
    (0, "Italiano"),
    (1, "English"),
    (2, "Français"),
    (3, "Deutsch"),
    (4, "Español"),
    (5, "Português"),
    (6, "Nederlands"),
    (7, "Polski"),
    (8, "Svenska"),
    (9, "Dansk"),
    (10, "Norsk"),
    (11, "Suomi"),
    (12, "Čeština"),
    (13, "Magyar"),
    (14, "Română"),
];

pub fn code(index: usize) -> &'static str {
    [
        "it", "en", "fr", "de", "es", "pt", "nl", "pl", "sv", "da", "nb", "fi", "cs", "hu", "ro",
    ]
    .get(index)
    .copied()
    .unwrap_or("it")
}

pub fn label(value: &str, language: usize) -> &str {
    if language == 0 {
        return value;
    }
    include_str!("../assets/report-locales.tsv")
        .lines()
        .find_map(|line| {
            let mut fields = line.split('\t');
            (fields.next()? == value)
                .then(|| fields.nth(language - 1))
                .flatten()
        })
        .unwrap_or(value)
}

pub fn generated_heading(value: &str, language: usize) -> String {
    if let Some((base, rest)) = value.split_once(" · ") {
        return format!("{} · {}", label(base, language), label(rest, language));
    }
    if let Some(level) = value.strip_prefix("Generazione ") {
        return format!("{} {level}", label("Generazione", language));
    }
    label(value, language).into()
}

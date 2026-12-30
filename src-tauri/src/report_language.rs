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
    (15, "Русский"),
];

pub fn interface_language() -> usize {
    let name = crate::locale::LANGS[crate::locale::current()].1;
    LANGUAGES
        .iter()
        .find(|(_, label)| *label == name)
        .map_or(0, |&(index, _)| index)
}

pub fn code(index: usize) -> &'static str {
    [
        "it", "en", "fr", "de", "es", "pt", "nl", "pl", "sv", "da", "nb", "fi", "cs", "hu", "ro",
        "ru",
    ]
    .get(index)
    .copied()
    .unwrap_or("it")
}

pub fn label(value: &str, language: usize) -> &str {
    if let Some((_, name)) = LANGUAGES.get(language) {
        if let Some((index, _)) = crate::locale::LANGS.iter().find(|(_, label)| label == name) {
            return crate::locale::translate(value, *index);
        }
    }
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

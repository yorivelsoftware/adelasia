use std::{cell::Cell, collections::HashMap, sync::OnceLock};
#[cfg(native_mac)]
pub const LANGS: &[(usize, &str)] = &[
    (0, "Italiano"),
    (1, "English"),
    (2, "Français"),
    (3, "Polski"),
    (4, "Русский"),
    (5, "Deutsch"),
    (6, "Español"),
    (7, "Português"),
];
thread_local! {static LANGUAGE:Cell<usize>=const {Cell::new(0)};}
pub fn set(n: usize) {
    LANGUAGE.set(n.min(7));
}
pub fn current() -> usize {
    LANGUAGE.get()
}
pub fn tr(label: &str) -> &str {
    translate(label, current())
}
pub fn translate(label: &str, n: usize) -> &str {
    static MESSAGES: OnceLock<HashMap<&str, Vec<&str>>> = OnceLock::new();
    if n == 0 {
        return label;
    }
    let catalog = MESSAGES.get_or_init(|| {
        include_str!("../assets/interface.tsv")
            .lines()
            .filter_map(|line| {
                let fields: Vec<_> = line.split('\t').collect();
                (fields.len() == 8).then(|| (fields[0], fields))
            })
            .collect()
    });
    catalog.get(label).map_or(label, |row| row[n])
}

#[cfg(native_mac)]
pub fn options<T: Clone>(values: &[(T, &'static str)]) -> Vec<(T, &'static str)> {
    values
        .iter()
        .map(|(key, label)| (key.clone(), tr(label)))
        .collect()
}

#[cfg(all(test, native_mac))]
mod tests {
    use super::*;
    #[test]
    fn every_language_has_navigation_and_complete_rows() {
        let mut keys = std::collections::HashSet::new();
        for row in include_str!("../assets/interface.tsv").lines() {
            let fields = row.split('\t').collect::<Vec<_>>();
            assert_eq!(fields.len(), LANGS.len(), "{row}");
            assert!(
                keys.insert(fields[0]) && fields.iter().all(|v| !v.is_empty()),
                "{row}"
            );
        }
        for &(i, _) in LANGS {
            set(i);
            let report = crate::report_language::interface_language();
            assert_eq!(crate::report_language::LANGUAGES[report].1, LANGS[i].1);
            assert_eq!(
                crate::report_language::label("Genitori", report),
                tr("Genitori")
            );
            assert!(!tr("I miei alberi").is_empty());
            for &(_, label, _) in crate::native_explore::VIEWS {
                assert!(label == "Wiki" || keys.contains(label), "{label}");
            }
            if i != 0 {
                assert_ne!(tr("Nuovo albero"), "Nuovo albero");
            }
            assert_eq!(tr("Bianca Belli"), "Bianca Belli");
        }
        set(0);
    }
}

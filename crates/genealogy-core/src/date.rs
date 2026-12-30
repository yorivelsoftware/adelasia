//! An ordering key for genealogical dates. A calendar that cannot be converted
//! retains its literal year and month order and is reported as unconverted.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Qualifier {
    Exact,
    About,
    Before,
    After,
    Between,
    From,
    Until,
    Period,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateRange {
    pub qualifier: Qualifier,
    pub start: Option<i64>,
    pub end: Option<i64>,
    pub converted: bool,
}

const WESTERN_MONTHS: &[&str] = &[
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];
const HEBREW_MONTHS: &[&str] = &[
    "TSH", "CSH", "KSL", "TVT", "SHV", "ADR", "ADS", "NSN", "IYR", "SVN", "TMZ", "AAV", "ELL",
];
const FRENCH_MONTHS: &[&str] = &[
    "VEND", "BRUM", "FRIM", "NIVO", "PLUV", "VENT", "GERM", "FLOR", "PRAI", "MESS", "THER", "FRUC",
    "COMP",
];

fn point(mut words: &[&str]) -> Option<(i64, bool)> {
    let mut calendar = "GREGORIAN";
    if let Some(first) = words.first().filter(|word| {
        word.starts_with("@#D")
            || word.starts_with('_')
            || ["GREGORIAN", "JULIAN", "HEBREW", "FRENCH_R"].contains(word)
    }) {
        calendar = first.trim_start_matches("@#D").trim_end_matches('@');
        words = &words[1..];
        if calendar == "FRENCH" && words.first() == Some(&"R@") {
            calendar = "FRENCH_R";
            words = &words[1..];
        }
    }
    let bce = matches!(words.last(), Some(&"BCE" | &"BC"));
    if bce {
        words = &words[..words.len() - 1];
    }
    let (year_text, month_text, day_text) = match words {
        [year] => (*year, None, None),
        [month, year] => (*year, Some(*month), None),
        [day, month, year] => (*year, Some(*month), Some(*day)),
        _ => return None,
    };
    let year: i64 = year_text.split('/').next()?.parse().ok()?;
    if !(1..=99999).contains(&year) {
        return None;
    }
    let year = if bce { 1 - year } else { year };
    let months = match calendar {
        "HEBREW" => HEBREW_MONTHS,
        "FRENCH_R" => FRENCH_MONTHS,
        _ => WESTERN_MONTHS,
    };
    let month = match month_text {
        Some(month) => months.iter().position(|&candidate| candidate == month)? as i64 + 1,
        None => 1,
    };
    let day = match day_text {
        Some(day) => day.parse::<i64>().ok()?,
        None => 1,
    };
    if !(1..=31).contains(&day) {
        return None;
    }
    let converted = matches!(calendar, "GREGORIAN" | "JULIAN");
    let a = (14 - month) / 12;
    let y = year + 4800 - a;
    let m = month + 12 * a - 3;
    let base = day + (153 * m + 2).div_euclid(5) + 365 * y + y.div_euclid(4);
    let key = if calendar == "JULIAN" {
        base - 32083
    } else {
        base - y.div_euclid(100) + y.div_euclid(400) - 32045
    };
    Some((key, converted))
}

pub fn parse(input: &str) -> Option<DateRange> {
    use Qualifier::*;
    let input = input.to_ascii_uppercase();
    let words: Vec<_> = input.split_whitespace().collect();
    let (kind, left, right) = match words.as_slice() {
        ["BET", rest @ ..] => {
            let at = rest.iter().position(|&word| word == "AND")?;
            (Between, Some(&rest[..at]), Some(&rest[at + 1..]))
        }
        ["FROM", rest @ ..] => match rest.iter().position(|&word| word == "TO") {
            Some(at) => (Period, Some(&rest[..at]), Some(&rest[at + 1..])),
            None => (From, Some(rest), None),
        },
        ["TO", rest @ ..] => (Until, None, Some(rest)),
        ["ABT" | "CAL" | "EST", rest @ ..] => (About, Some(rest), None),
        ["BEF", rest @ ..] => (Before, None, Some(rest)),
        ["AFT", rest @ ..] => (After, Some(rest), None),
        _ => (Exact, Some(words.as_slice()), None),
    };
    let start = match left {
        Some(words) => Some(point(words)?),
        None => None,
    };
    let end = match right {
        Some(words) => Some(point(words)?),
        None => None,
    };
    Some(DateRange {
        qualifier: kind,
        start: start.map(|value| value.0),
        end: end.map(|value| value.0),
        converted: start.is_none_or(|value| value.1) && end.is_none_or(|value| value.1),
    })
}

pub fn ordering_key(input: &str) -> Option<i64> {
    let date = parse(input)?;
    date.start.or(date.end)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orders_qualified_and_different_calendars() {
        assert_eq!(parse("ABT 1900").unwrap().qualifier, Qualifier::About);
        let date = parse("BET 1850 AND 12 MAY 1860").unwrap();
        assert!(date.start < date.end);
        assert!(ordering_key("BEF 1850") < ordering_key("AFT 1851"));
        assert_eq!(
            ordering_key("@#DJULIAN@ 1 JAN 1900"),
            ordering_key("GREGORIAN 13 JAN 1900")
        );
        assert!(!parse("@#DHEBREW@ 1 TSH 5700").unwrap().converted);
        assert!(ordering_key("in primavera").is_none());
    }
}

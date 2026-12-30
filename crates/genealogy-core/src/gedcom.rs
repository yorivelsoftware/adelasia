use serde::{Deserialize, Serialize};
use std::fmt::Write;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Version {
    #[serde(rename = "5.5.1")]
    V551,
    #[serde(rename = "7.0")]
    V7,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub tag: String,
    pub value: String,
    pub xref: Option<String>,
    pub children: Vec<Node>,
}

impl Node {
    pub fn new(tag: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            tag: tag.into(),
            value: value.into(),
            xref: None,
            children: Vec::new(),
        }
    }

    pub fn child(&self, tag: &str) -> Option<&Self> {
        self.children.iter().find(|node| node.tag == tag)
    }

    pub fn value(&self, tag: &str) -> &str {
        self.child(tag).map_or("", |node| node.value.as_str())
    }

    pub fn text(&self) -> String {
        let mut text = self.value.clone();
        for child in &self.children {
            match child.tag.as_str() {
                "CONT" => {
                    text.push('\n');
                    text.push_str(&child.text());
                }
                "CONC" => text.push_str(&child.text()),
                _ => {}
            }
        }
        text
    }

    pub fn set(&mut self, tag: &str, value: &str) {
        if let Some(position) = self.children.iter().position(|node| node.tag == tag) {
            if value.is_empty() && self.children[position].children.is_empty() {
                self.children.remove(position);
            } else {
                self.children[position].value = value.to_owned();
            }
        } else if !value.is_empty() {
            self.children.push(Self::new(tag, value));
        }
    }

    pub fn set_text(&mut self, value: &str) {
        self.children
            .retain(|node| !matches!(node.tag.as_str(), "CONT" | "CONC"));
        let mut lines = value.split('\n');
        self.value = lines.next().unwrap_or_default().into();
        self.children
            .splice(0..0, lines.map(|line| Self::new("CONT", line)));
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    pub version: Version,
    pub roots: Vec<Node>,
    pub warnings: Vec<String>,
}

const ANSEL_SPACING: [u16; 48] = [
    0, 0x141, 0xd8, 0x110, 0xde, 0xc6, 0x152, 0x2b9, 0xb7, 0x266d, 0xae, 0xb1, 0x1a0, 0x1af, 0x2bc,
    0, 0x2bb, 0x142, 0xf8, 0x111, 0xfe, 0xe6, 0x153, 0x2ba, 0x131, 0xa3, 0xf0, 0, 0x1a1, 0x1b0,
    0x25a1, 0x25a0, 0xb0, 0x2113, 0x2117, 0xa9, 0x266f, 0xbf, 0xa1, 0xdf, 0x20ac, 0, 0, 0, 0, 0x65,
    0x6f, 0xdf,
];
const ANSEL_COMBINING: [u16; 32] = [
    0x309, 0x300, 0x301, 0x302, 0x303, 0x304, 0x306, 0x307, 0x308, 0x30c, 0x30a, 0xfe20, 0xfe21,
    0x315, 0x30b, 0x310, 0x327, 0x328, 0x323, 0x324, 0x325, 0x333, 0x332, 0x326, 0x31c, 0x32e,
    0xfe22, 0xfe23, 0x338, 0, 0x313, 0,
];

fn decode(bytes: &[u8]) -> Result<(String, Vec<String>), String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let probe = String::from_utf8_lossy(&bytes[..bytes.len().min(8192)]);
    let ansel = probe
        .split(['\r', '\n'])
        .take_while(|line| !line.starts_with("0 @"))
        .any(|line| line.trim().eq_ignore_ascii_case("1 CHAR ANSEL"));
    if !ansel {
        return String::from_utf8(bytes.to_vec())
            .map(|text| (text, Vec::new()))
            .map_err(|error| {
                format!(
                    "Invalid UTF-8 at byte {}. Supported encodings are UTF-8 and ANSEL.",
                    error.utf8_error().valid_up_to()
                )
            });
    }
    let mut text = String::with_capacity(bytes.len());
    let mut marks = Vec::new();
    let mut unsupported = 0;
    for &byte in bytes {
        let code = match byte {
            0..=0x7f => u16::from(byte),
            0xa0..=0xcf => ANSEL_SPACING[usize::from(byte - 0xa0)],
            0xe0..=0xff => {
                let code = ANSEL_COMBINING[usize::from(byte - 0xe0)];
                if code != 0 {
                    marks.push(char::from_u32(u32::from(code)).unwrap());
                    continue;
                }
                0
            }
            _ => 0,
        };
        if code == 0 {
            unsupported += 1;
        }
        if matches!(byte, b'\r' | b'\n') && !marks.is_empty() {
            unsupported += marks.len();
            text.push('\u{fffd}');
            text.extend(marks.drain(..).rev());
        }
        text.push(if code == 0 {
            '\u{fffd}'
        } else {
            char::from_u32(u32::from(code)).unwrap()
        });
        text.extend(marks.drain(..).rev());
    }
    if !marks.is_empty() {
        unsupported += marks.len();
        text.push('\u{fffd}');
        text.extend(marks.into_iter().rev());
    }
    let warnings = (unsupported > 0)
        .then(|| format!("ANSEL: {unsupported} undefined bytes or unattached marks."))
        .into_iter()
        .collect();
    Ok((text.nfc().collect(), warnings))
}

fn parse_line(line: &str) -> Option<(usize, Node)> {
    let (level, rest) = line.split_once(' ')?;
    let level: usize = level.parse().ok()?;
    let rest = rest.trim_start_matches(' ');
    let (xref, rest) = if rest.starts_with('@') {
        let (xref, rest) = rest.split_once(' ')?;
        if !is_pointer(xref) {
            return None;
        }
        (Some(xref.into()), rest.trim_start_matches(' '))
    } else {
        (None, rest)
    };
    let (tag, value) = rest.split_once(' ').unwrap_or((rest, ""));
    if tag.is_empty()
        || !tag
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        || value.contains('\0')
    {
        return None;
    }
    Some((
        level,
        Node {
            tag: tag.into(),
            value: value.into(),
            xref,
            children: Vec::new(),
        },
    ))
}

pub fn is_pointer(input: &str) -> bool {
    input.len() >= 3
        && input.starts_with('@')
        && input.ends_with('@')
        && input[1..input.len() - 1]
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b':'))
}

fn push_pending(stack: &mut Vec<Node>, roots: &mut Vec<Node>) {
    if let Some(node) = stack.pop() {
        if let Some(parent) = stack.last_mut() {
            parent.children.push(node);
        } else {
            roots.push(node);
        }
    }
}

pub fn parse(bytes: &[u8]) -> Result<Document, String> {
    let (text, mut warnings) = decode(bytes)?;
    let mut roots = Vec::new();
    let mut stack = Vec::new();
    let mut skipped = 0;
    for (index, line) in text
        .split_terminator(['\r', '\n'])
        .filter(|line| !line.is_empty())
        .enumerate()
    {
        if let Some((level, node)) =
            parse_line(line).filter(|(level, _)| *level <= stack.len() && *level < 64)
        {
            while stack.len() > level {
                push_pending(&mut stack, &mut roots);
            }
            stack.push(node);
        } else {
            skipped += 1;
            if skipped <= 20 {
                warnings.push(format!("Invalid GEDCOM line {}: skipped.", index + 1));
            }
        }
    }
    if skipped > 20 {
        warnings.push(format!(
            "{} additional invalid lines skipped.",
            skipped - 20
        ));
    }
    while !stack.is_empty() {
        push_pending(&mut stack, &mut roots);
    }
    let head = roots
        .first()
        .filter(|node| node.tag == "HEAD")
        .ok_or("Missing GEDCOM HEAD record.")?;
    let version = match head
        .child("GEDC")
        .map(|node| node.value("VERS"))
        .unwrap_or_default()
    {
        "5.5.1" => Version::V551,
        value if value == "7.0" || value.starts_with("7.0.") => Version::V7,
        value => {
            return Err(format!(
                "Unsupported GEDCOM version {value:?}. Expected 5.5.1 or 7.0."
            ))
        }
    };
    if roots.last().is_none_or(|node| node.tag != "TRLR") {
        warnings.push("Missing GEDCOM TRLR record.".into());
    }
    Ok(Document {
        version,
        roots,
        warnings,
    })
}

fn render_node(node: &Node, depth: usize, version: Version, output: &mut String) {
    let mut line = format!("{depth} ");
    if let Some(xref) = &node.xref {
        let _ = write!(line, "{xref} ");
    }
    line.push_str(&node.tag);
    let mut values = node.value.split(['\n', '\r']);
    for (index, value) in values.by_ref().enumerate() {
        let head = if index == 0 {
            line.clone()
        } else {
            format!("{} CONT", depth + 1)
        };
        let mut rest = value;
        let mut prefix = head;
        if version == Version::V551 {
            while prefix.len() + 1 + rest.len() > 248 {
                let mut end = 248usize.saturating_sub(prefix.len() + 1);
                if end == 0 {
                    break;
                }
                while !rest.is_char_boundary(end) {
                    end -= 1;
                }
                if end == 0 {
                    break;
                }
                // GEDCOM 5.5.1 discourages CONC boundaries next to spaces.
                while end > 4 && (rest.as_bytes()[end - 1] == b' ' || rest.as_bytes()[end] == b' ')
                {
                    end -= 1;
                    while !rest.is_char_boundary(end) {
                        end -= 1;
                    }
                }
                let _ = writeln!(output, "{prefix} {}", &rest[..end]);
                rest = &rest[end..];
                prefix = format!("{} CONC", depth + 1 + usize::from(index > 0));
            }
        }
        output.push_str(&prefix);
        if !rest.is_empty() {
            output.push(' ');
            output.push_str(rest);
        }
        output.push('\n');
    }
    for child in &node.children {
        render_node(child, depth + 1, version, output);
    }
}

impl Document {
    pub fn render(&self) -> String {
        let mut output = String::new();
        for root in &self.roots {
            render_node(root, 0, self.version, &mut output);
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_ansel_and_preserves_extension_tree() {
        let bytes = b"0 HEAD\r\n1 GEDC\r\n2 VERS 5.5.1\r\n1 CHAR ANSEL\r\n0 @I1@ INDI\r\n1 NAME Andr\xe2e /L\xe2eon/\r\n1 _CUSTOM original\r\n2 CONT line two\r\n0 TRLR\r\n";
        let document = parse(bytes).unwrap();
        assert_eq!(document.roots[1].value("NAME"), "André /Léon/");
        assert_eq!(
            document.roots[1].child("_CUSTOM").unwrap().text(),
            "original\nline two"
        );
    }
}

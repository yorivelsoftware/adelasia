use std::fmt::Write as _;

pub use crate::articles::escape;
pub fn html(
    language: &str,
    title: &str,
    subtitle: &str,
    rows: &[(String, String)],
    decoration: &str,
    accent: u32,
) -> String {
    let title = escape(title);
    let subtitle = escape(subtitle);
    let mut result = format!(
        "<!doctype html><html lang=\"{language}\"><meta charset=\"utf-8\"><title>{title}</title><style>body{{margin:3rem auto;max-width:62rem;padding:0 2rem;font:16px system-ui;color:#172237}}h1{{line-height:1.13;color:#{accent:06x}}}small{{color:#465a76}}img{{max-width:8rem;border-radius:.65rem}}svg{{display:block;max-height:24rem;width:100%}}table{{width:100%;border-collapse:collapse}}tr{{break-inside:avoid}}th,td{{border-bottom:1px solid #dfe7ef;padding:.55rem .35rem;text-align:left;vertical-align:top}}th{{width:36%}}@media print{{body{{margin:0;padding:0}}}}</style><body><header><small>{subtitle}</small><h1>{title}</h1>{decoration}</header><table>"
    );
    for (label, text) in rows {
        let _ = write!(
            result,
            "<tr><th scope=\"row\">{}</th><td>{}</td></tr>",
            escape(label),
            escape(text)
        );
    }
    result.push_str("</table></body></html>");
    result
}

pub fn csv(rows: &[(String, String)]) -> String {
    let quote = |value: &str| format!("\"{}\"", value.replace('"', "\"\""));
    rows.iter()
        .map(|(label, value)| format!("{},{}\r\n", quote(label), quote(value)))
        .collect()
}

pub fn text(output: &mut String, x: f32, y: f32, size: f32, label: &str) {
    let encoded = label
        .chars()
        .map(|character| match character {
            '–' | '—' => 0x96,
            '’' => 0x92,
            '…' => 0x85,
            '\n' | '\r' => b' ',
            character => u8::try_from(u32::from(character)).unwrap_or(b'?'),
        })
        .fold(String::new(), |mut output, byte| {
            let _ = write!(output, "{byte:02x}");
            output
        });
    let _ = writeln!(
        output,
        "BT /F1 {size:.2} Tf {x:.2} {y:.2} Td <{encoded}> Tj ET"
    );
}

pub fn pdf(width: f32, height: f32, pages: &[String]) -> Vec<u8> {
    let mut data = b"%PDF-1.4\n%\xd3\xf4\xcc\xe1\n".to_vec();
    let mut offsets = vec![0];
    let mut object = |body: &str| {
        offsets.push(data.len());
        data.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", offsets.len() - 1).as_bytes());
    };
    object("<< /Type /Catalog /Pages 2 0 R >>");
    let kids = (0..pages.len())
        .map(|page| format!("{} 0 R", 4 + page * 2))
        .collect::<Vec<_>>()
        .join(" ");
    object(&format!(
        "<< /Type /Pages /Count {} /Kids [{kids}] >>",
        pages.len()
    ));
    object("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    for (index, content) in pages.iter().enumerate() {
        object(&format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", 5 + index * 2));
        object(&format!(
            "<< /Length {} >>\nstream\n{content}endstream",
            content.len()
        ));
    }
    let table = data.len();
    data.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len()).as_bytes());
    for offset in &offsets[1..] {
        data.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    data.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
            offsets.len()
        )
        .as_bytes(),
    );
    data
}

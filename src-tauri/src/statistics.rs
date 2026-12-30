use crate::explore::{self, Data};
use crate::locale::tr;
use cpui::{Color, Font, Frame, Rect, Sizing, Ui};
use genealogy_core::model::Kind;
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub const TAG: u32 = 25;
const COLORS: [u32; 3] = [0x76a8eb, 0xf2a783, 0x939dac];
const LABELS: [&str; 3] = ["Maschi", "Femmine", "Altri / non indicato"];
const PERIODS: &[(i32, &str)] = &[
    (1, "Ogni anno"),
    (5, "5 anni"),
    (10, "10 anni"),
    (25, "25 anni"),
    (50, "50 anni"),
];

pub struct Distribution {
    pub event: &'static str,
    period: i32,
    buckets: Vec<(i32, [usize; 3])>,
    unknown: usize,
    hover: Option<usize>,
}
impl Default for Distribution {
    fn default() -> Self {
        Self {
            event: "BIRT",
            period: 10,
            buckets: Vec::new(),
            unknown: 0,
            hover: None,
        }
    }
}
impl Distribution {
    pub fn update(&mut self, data: &Data) {
        let mut bins = BTreeMap::<i32, [usize; 3]>::new();
        self.unknown = 0;
        self.hover = None;
        for person in data.rows(Kind::Person) {
            let Some(year) = data
                .event(&person.id, self.event)
                .and_then(|e| explore::year(&e.data.date))
            else {
                self.unknown += 1;
                continue;
            };
            let index = match person.data.sex.as_str() {
                "M" => 0,
                "F" => 1,
                _ => 2,
            };
            bins.entry(year.div_euclid(self.period) * self.period)
                .or_default()[index] += 1;
        }
        self.buckets = bins.into_iter().collect();
    }
    fn title(&self) -> &str {
        if self.event == "BIRT" {
            tr("Anno di nascita")
        } else {
            tr("Anno di morte")
        }
    }
    fn range(&self, start: i32) -> String {
        if self.period == 1 {
            start.to_string()
        } else {
            format!("{start}–{}", start + self.period - 1)
        }
    }
    pub fn controls(&mut self, ui: &mut Ui<'_>, data: &Data) {
        let mut changed = ui
            .select(
                &mut self.event,
                &[("BIRT", tr("Nascite")), ("DEAT", tr("Decessi"))],
            )
            .w(113)
            .changed();
        changed |= ui
            .select(&mut self.period, &crate::locale::options(PERIODS))
            .w(105)
            .changed();
        if changed {
            self.update(data)
        }
    }
    pub fn show(&mut self, ui: &mut Ui<'_>) {
        if self.buckets.is_empty() {
            ui.text(format!("{} · {}", self.title(), tr("Senza data")))
                .muted();
            return;
        }
        let response = ui
            .custom_area(TAG, Sizing::FILL, Sizing::FILL)
            .opaque()
            .track_pointer()
            .aria_label(self.title())
            .response();
        let plot = Self::plot(response.rect());
        self.hover = ui.input().pointer.and_then(|(x, y)| {
            if x < plot.x || x >= plot.right() || y < plot.y || y > plot.bottom() {
                return None;
            }
            Some(((x - plot.x) / plot.w * self.buckets.len() as f32) as usize)
        });
        let summary = if let Some((year, [m, f, x])) = self.hover.and_then(|i| self.buckets.get(i))
        {
            format!(
                "{} · {} {m}    {} {f}    {} {x}    {} {}",
                self.range(*year),
                tr(LABELS[0]),
                tr(LABELS[1]),
                tr(LABELS[2]),
                tr("Totale"),
                m + f + x
            )
        } else {
            format!(
                "{} {} · {} {}",
                tr("Con data"),
                self.buckets.iter().flat_map(|(_, n)| n).sum::<usize>(),
                tr("Senza data"),
                self.unknown
            )
        };
        ui.text(summary).muted().text_sm().w_fill();
    }
    fn plot(rect: Rect) -> Rect {
        let width = (rect.w - 108.).clamp(1., 920.);
        Rect::new(
            rect.x + (rect.w - width) / 2. + 8.,
            rect.y + 116.,
            width,
            (rect.h - 182.).max(1.),
        )
    }
    fn peak(&self) -> usize {
        self.buckets
            .iter()
            .flat_map(|(_, n)| n)
            .copied()
            .max()
            .unwrap_or(1)
            .max(1)
    }
    pub fn draw(&self, frame: &mut Frame<'_>, rect: Rect, dark: bool) {
        let ink = Color::hex(if dark { 0xe0e7f2 } else { 0x394659 });
        let paper = Color::hex(if dark { 0x192331 } else { 0xffffff });
        let plot = Self::plot(rect);
        let step = self.peak().div_ceil(6);
        let peak = self.peak().div_ceil(step) * step;
        let slot = plot.w / self.buckets.len().max(1) as f32;
        let stride = (77. / slot).ceil().max(1.) as usize;
        frame.rect(rect, paper);
        let center = rect.x + rect.w / 2.;
        let title = Font::ui(30.).bold();
        let width = frame.measure(title, self.title());
        frame.text(
            title,
            (center - width / 2., rect.y + 40.),
            self.title(),
            ink,
            rect,
        );
        for (i, label) in LABELS.iter().enumerate() {
            let x = center - 185. + i as f32 * 117.;
            frame.rounded(
                Rect::new(x, rect.y + 70., 12., 12.),
                3.,
                Color::hex(COLORS[i]),
            );
            frame.text(Font::ui(12.), (x + 18., rect.y + 80.), tr(label), ink, rect);
        }
        let small = Font::ui(11.);
        frame.text(
            small,
            (plot.x - 32., plot.y - 24.),
            tr("Persone"),
            ink,
            rect,
        );
        for n in (0..=peak).step_by(step) {
            let y = plot.bottom() - plot.h * n as f32 / peak as f32;
            frame.rect(
                Rect::new(plot.x, y, plot.w, 1.),
                ink.alpha(if n == 0 { 0.4 } else { 0.11 }),
            );
            let label = n.to_string();
            let width = frame.measure(small, &label);
            frame.text(small, (plot.x - 10. - width, y + 4.), &label, ink, rect);
        }
        frame.rect(Rect::new(plot.x, plot.y, 1., plot.h), ink.alpha(0.35));
        let bars = if self.buckets.iter().any(|(_, v)| v[2] > 0) {
            3
        } else {
            2
        };
        let w = (slot * 0.77 / bars as f32).min(42.);
        for (i, (year, values)) in self.buckets.iter().enumerate() {
            let x = plot.x + (i as f32 + 0.5) * slot;
            if self.hover == Some(i) {
                frame.rect(
                    Rect::new(x - slot / 2., plot.y, slot, plot.h),
                    ink.alpha(0.055),
                );
            }
            if i % stride == 0 {
                let label = self.range(*year);
                let width = frame.measure(small, &label);
                frame.text(
                    small,
                    (x - width / 2., plot.bottom() + 20.),
                    &label,
                    ink,
                    rect,
                );
            }
            for (j, &count) in values.iter().enumerate() {
                if count == 0 {
                    continue;
                }
                let h = plot.h * count as f32 / peak as f32;
                let x = x + (j as f32 - bars as f32 / 2.) * w;
                let bar = Rect::new(x, plot.bottom() - h, w * 0.9, h);
                if w > 5. {
                    frame.shadow(bar, 2., 5., 2., ink.alpha(0.11), None)
                }
                frame.rounded(
                    bar,
                    2_f32.min(w / 4.),
                    Color::hex(COLORS[j]).mix(paper, 0.17),
                );
                if w >= 18. {
                    let n = count.to_string();
                    let width = frame.measure(small, &n);
                    frame.text(small, (x + (bar.w - width) / 2., bar.y - 6.), &n, ink, rect);
                }
            }
        }
        frame.text(
            Font::ui(12.).bold(),
            (center - 16., plot.bottom() + 38.),
            tr("Anno"),
            ink,
            rect,
        );
    }
    pub fn csv(&self) -> String {
        let mut out = [
            "Dal (anno)",
            "Al (anno)",
            LABELS[0],
            LABELS[1],
            LABELS[2],
            "Totale",
        ]
        .map(tr)
        .join(",")
            + "\r\n";
        for (year, [m, f, x]) in &self.buckets {
            let _ = write!(
                out,
                "{year},{},{m},{f},{x},{}\r\n",
                year + self.period - 1,
                m + f + x
            );
        }
        out
    }
    pub fn svg(&self) -> String {
        let width = (self.buckets.len() * 105 + 100).max(900);
        let mut out = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="660" font-family="sans-serif" text-anchor="middle" fill="#394659"><rect width="100%" height="100%" fill="white"/><text x="50%" y="44" font-size="30">{}</text>"##,
            self.title()
        );
        for (j, label) in LABELS.iter().enumerate() {
            let label = tr(label);
            let _ = write!(
                out,
                r##"<text x="{}" y="83" fill="#{:06x}">{label}</text>"##,
                width / 2 + j * 175 - 175,
                COLORS[j]
            );
        }
        let slot = (width - 100) as f32 / self.buckets.len().max(1) as f32;
        for (i, (year, values)) in self.buckets.iter().enumerate() {
            let x = 50. + (i as f32 + 0.5) * slot;
            let _ = write!(
                out,
                r#"<text x="{x}" y="612" font-size="13">{}</text>"#,
                self.range(*year)
            );
            for (j, n) in values.iter().enumerate() {
                if *n == 0 {
                    continue;
                }
                let x = x + 28. * (j as f32 - 1.);
                let h = 455. * *n as f32 / self.peak() as f32;
                let _ = write!(
                    out,
                    r##"<rect x="{}" y="{}" width="25" height="{h}" rx="2" fill="#{:06x}"/><text x="{x}" y="{}">{n}</text>"##,
                    x - 12.5,
                    580. - h,
                    COLORS[j],
                    572. - h
                );
            }
        }
        let _ = write!(
            out,
            r#"<path stroke="gray" d="M40 104V580H{}"/></svg>"#,
            width - 30
        );
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distribution_counts_people_once_and_keeps_unknown_sex() {
        let mut records = explore::sample().unwrap();
        let person = records.iter_mut().find(|p| p.kind == Kind::Person).unwrap();
        person.data.sex.clear();
        let data = Data::new(records);
        let mut stats = Distribution::default();
        stats.update(&data);
        assert_eq!(
            stats.buckets.iter().flat_map(|(_, v)| v).sum::<usize>() + stats.unknown,
            19
        );
        assert!(stats.buckets.iter().any(|(_, v)| v[2] > 0));
        assert!(stats.svg().contains("Anno di nascita"));
        assert_eq!(stats.csv().lines().count(), stats.buckets.len() + 1);
    }
}

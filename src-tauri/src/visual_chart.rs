use crate::{explore::Data, person_edit::display_date};
use cpui::{Color, FillRule, Font, Frame, Path, Rect, StrokeStyle};
use genealogy_core::model::Role;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChartKind {
    Ancestors,
    Descendants,
    Hourglass,
    Double,
    Fan,
    Kinship,
    Genogram,
}

pub const CHARTS: &[(ChartKind, &str)] = &[
    (ChartKind::Ancestors, "Ascendenti"),
    (ChartKind::Descendants, "Discendenti"),
    (ChartKind::Hourglass, "Clessidra"),
    (ChartKind::Double, "Doppia ascendenza"),
    (ChartKind::Fan, "Ventaglio"),
    (ChartKind::Kinship, "Parentela"),
    (ChartKind::Genogram, "Genogramma"),
];

#[derive(Clone, Copy, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone)]
pub struct Node {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub point: Point,
    pub sex: String,
    sector: Option<Vec<Point>>,
}

pub struct Edge {
    pub from: usize,
    pub to: usize,
    union: bool,
    dashed: bool,
}

#[derive(Default)]
pub struct Chart {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

impl Chart {
    pub fn make(data: &Data, kind: ChartKind, first: &str, second: &str, depth: usize) -> Self {
        let mut chart = Self::default();
        match kind {
            ChartKind::Ancestors => chart.generations(data, data.walk(first, true, depth), 0., -1.),
            ChartKind::Descendants => {
                chart.generations(data, data.walk(first, false, depth), 0., 1.)
            }
            ChartKind::Hourglass | ChartKind::Genogram => {
                let mut people = data.walk(first, true, depth);
                let mut seen: HashSet<_> =
                    people.iter().map(|(person, _)| person.clone()).collect();
                for (id, level) in data.walk(first, false, depth) {
                    if seen.insert(id.clone()) {
                        people.push((id, depth + 1 + level));
                    }
                }
                if kind == ChartKind::Genogram {
                    let close = people.clone();
                    for (id, level) in close {
                        for partner in data.partners.get(&id).into_iter().flatten() {
                            if seen.insert(partner.clone()) {
                                people.push((partner.clone(), level));
                            }
                        }
                    }
                }
                chart.generations(data, people, 0., -1.);
                for node in chart
                    .nodes
                    .iter_mut()
                    .filter(|node| node.point.y < -((depth + 1) as f32 * 94.))
                {
                    node.point.y = -node.point.y - (depth + 1) as f32 * 94.;
                }
            }
            ChartKind::Double => {
                let left = data.walk(first, true, depth);
                let right = data.walk(second, true, depth);
                chart.generations(data, left, 0., -1.);
                let distance = chart
                    .nodes
                    .iter()
                    .map(|node| node.point.x.abs())
                    .fold(100., f32::max);
                let split = chart.nodes.len();
                chart.generations(data, right, 0., -1.);
                let right = chart.nodes[split..]
                    .iter()
                    .map(|node| node.point.x.abs())
                    .fold(100., f32::max);
                for (index, node) in chart.nodes.iter_mut().enumerate() {
                    node.point.x += if index < split {
                        -right - 55.
                    } else {
                        distance + 55.
                    };
                }
            }
            ChartKind::Fan => chart.fan(data, first, depth.min(8)),
            ChartKind::Kinship => {
                let chain = data.kinship(first, second);
                for (index, (id, relation)) in chain.into_iter().enumerate() {
                    if let Some(node) = make_node(
                        data,
                        &id,
                        Point {
                            x: 0.,
                            y: index as f32 * 82.,
                        },
                    ) {
                        chart.nodes.push(Node {
                            detail: relation.into(),
                            ..node
                        });
                        if index > 0 {
                            chart.edges.push(Edge {
                                from: index - 1,
                                to: index,
                                union: relation == "Partner",
                                dashed: false,
                            });
                        }
                    }
                }
            }
        }
        chart
    }

    fn generations(
        &mut self,
        data: &Data,
        nodes: Vec<(String, usize)>,
        offset: f32,
        direction: f32,
    ) {
        let mut rows = BTreeMap::<usize, Vec<String>>::new();
        for (person, rank) in nodes {
            rows.entry(rank).or_default().push(person);
        }
        let mut indexed = HashMap::new();
        for (rank, row) in rows {
            let width = row.len().saturating_sub(1) as f32 * 182.;
            for (index, id) in row.into_iter().enumerate() {
                let point = Point {
                    x: offset + index as f32 * 182. - width * 0.5,
                    y: direction * rank as f32 * 94.,
                };
                if let Some(node) = make_node(data, &id, point) {
                    indexed.insert(id, self.nodes.len());
                    self.nodes.push(node);
                }
            }
        }
        let mut linked = HashSet::new();
        for family in data.rows(genealogy_core::model::Kind::Family) {
            let members = &family.data.members;
            let partners = members
                .iter()
                .filter(|member| member.role == Role::Partner)
                .filter_map(|member| indexed.get(&member.person_id).copied())
                .collect::<Vec<_>>();
            for (index, &from) in partners.iter().enumerate() {
                for &to in &partners[index + 1..] {
                    if linked.insert((from.min(to), from.max(to), true)) {
                        self.edges.push(Edge {
                            from,
                            to,
                            union: true,
                            dashed: false,
                        });
                    }
                }
                for child in members.iter().filter(|member| member.role == Role::Child) {
                    if let Some(&to) = indexed.get(&child.person_id) {
                        if linked.insert((from, to, false)) {
                            let dashed = !matches!(
                                child.relationship,
                                genealogy_core::model::Relationship::Biological
                                    | genealogy_core::model::Relationship::Unknown
                            );
                            self.edges.push(Edge {
                                from,
                                to,
                                union: false,
                                dashed,
                            });
                        }
                    }
                }
            }
        }
    }

    fn fan(&mut self, data: &Data, root: &str, depth: usize) {
        let mut slots = vec![(root.to_owned(), 0, std::f32::consts::PI, 0.)];
        while let Some((id, rank, first, last)) = slots.pop() {
            if self.nodes.len() >= 700 {
                break;
            }
            let middle = (first + last) * 0.5;
            let inner = rank as f32 * 108.;
            let outer = inner + 102.;
            let point = |angle: f32, radius: f32| Point {
                x: angle.cos() * radius,
                y: -angle.sin() * radius,
            };
            let mut sector = (0..=18)
                .map(|step| point(first + (last - first) * step as f32 / 18., outer))
                .collect::<Vec<_>>();
            sector.extend(
                (0..=18)
                    .rev()
                    .map(|step| point(first + (last - first) * step as f32 / 18., inner)),
            );
            if let Some(node) = make_node(data, &id, point(middle, inner + 55.)) {
                self.nodes.push(Node {
                    sector: Some(sector),
                    ..node
                });
            }
            if rank < depth {
                if let Some(parents) = data.parents.get(&id) {
                    let width = (last - first) / parents.len() as f32;
                    for (index, parent) in parents.iter().enumerate() {
                        slots.push((
                            parent.clone(),
                            rank + 1,
                            first + index as f32 * width,
                            first + (index + 1) as f32 * width,
                        ));
                    }
                }
            }
        }
    }

    pub fn bounds(&self, style: &ChartStyle) -> (f32, f32, f32, f32) {
        self.nodes
            .iter()
            .filter(|node| !style.hidden.contains(&node.id))
            .flat_map(|node| {
                node.sector
                    .as_deref()
                    .into_iter()
                    .flatten()
                    .copied()
                    .chain([
                        Point {
                            x: node.point.x - 83.,
                            y: node.point.y - 28.,
                        },
                        Point {
                            x: node.point.x + 83.,
                            y: node.point.y + 28.,
                        },
                    ])
            })
            .fold((-125., -60., 125., 60.), |(xmin, ymin, xmax, ymax), p| {
                (xmin.min(p.x), ymin.min(p.y), xmax.max(p.x), ymax.max(p.y))
            })
    }

    fn presentation(&self, area: Rect, style: &ChartStyle) -> (f32, f32, f32) {
        let (x0, y0, x1, y1) = self.bounds(style);
        let factor = ((area.w - 24.) / (x1 - x0))
            .min((area.h - 24.) / (y1 - y0))
            .clamp(0.01, 1.5)
            * style.zoom;
        (
            factor,
            area.x + area.w * 0.5 + style.pan.x - (x0 + x1) * factor / 2.,
            area.y + area.h * 0.5 + style.pan.y - (y0 + y1) * factor / 2.,
        )
    }

    pub fn hit(&self, area: Rect, point: Point, style: &ChartStyle) -> Option<usize> {
        let (scale, x0, y0) = self.presentation(area, style);
        let x = (point.x - x0) / scale;
        let y = (point.y - y0) / scale;
        self.nodes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, node)| {
                if style.hidden.contains(&node.id) {
                    return false;
                }
                if let Some(polygon) = &node.sector {
                    return inside(polygon, Point { x, y });
                }
                (node.point.x - x).abs() <= 78. && (node.point.y - y).abs() <= 26.
            })
            .map(|(index, _)| index)
    }

    pub fn drag(
        &mut self,
        area: Rect,
        previous: Point,
        next: Point,
        style: &mut ChartStyle,
        node: Option<usize>,
    ) {
        if let Some(index) = node.filter(|&index| index < self.nodes.len()) {
            let (scale, _, _) = self.presentation(area, style);
            let node = &mut self.nodes[index];
            let delta = Point {
                x: (next.x - previous.x) / scale,
                y: (next.y - previous.y) / scale,
            };
            node.point.x += delta.x;
            node.point.y += delta.y;
            if let Some(sector) = &mut node.sector {
                for point in sector {
                    point.x += delta.x;
                    point.y += delta.y;
                }
            }
        } else {
            style.pan.x += next.x - previous.x;
            style.pan.y += next.y - previous.y;
        }
    }

    pub fn draw(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        style: &ChartStyle,
        kind: ChartKind,
        dark: bool,
    ) {
        let (zoom, ox, oy) = self.presentation(area, style);
        let local = |point: Point| (ox + point.x * zoom, oy + point.y * zoom);
        let background = Color::hex(if dark { 0x18202c } else { 0xf6f8fc });
        let ink = Color::hex(if dark { 0xe9eff5 } else { 0x233349 });
        let color = Color::hex(style.color);
        frame.within(area, |frame| {
            frame.rect(area, background);
            for edge in &self.edges {
                let (from, to) = (&self.nodes[edge.from], &self.nodes[edge.to]);
                if style.hidden.contains(&from.id) || style.hidden.contains(&to.id) {
                    continue;
                }
                let (x0, y0) = local(from.point);
                let (x1, y1) = local(to.point);
                let mut path = Path::new();
                path.move_to(x0, y0);
                if edge.union {
                    path.line_to(x1, y1);
                } else {
                    path.cubic_to(x0, (y0 + y1) / 2., x1, (y0 + y1) / 2., x1, y1);
                }
                let dash = [4. * zoom, 3. * zoom];
                let stroke = StrokeStyle::new(if edge.union { 2. * zoom } else { 1.35 * zoom });
                frame.stroke_path(
                    &path,
                    if edge.dashed {
                        stroke.dash(&dash, 0.)
                    } else {
                        stroke
                    },
                    color,
                    area,
                );
            }
            for node in &self.nodes {
                if style.hidden.contains(&node.id) {
                    continue;
                }
                let fill = match node.sex.as_str() {
                    "M" => Color::hex(0x7dbdee),
                    "F" => Color::hex(0xec97bc),
                    _ => Color::hex(0xa6adba),
                };
                let (x, y) = local(node.point);
                let selection = style.selected == node.id;
                let stroke = StrokeStyle::new(if selection { 2.2 * zoom } else { 1. * zoom });
                if let Some(sector) = &node.sector {
                    let mut path = Path::new();
                    for (index, &point) in sector.iter().enumerate() {
                        let (x, y) = local(point);
                        if index == 0 {
                            path.move_to(x, y);
                        } else {
                            path.line_to(x, y);
                        }
                    }
                    path.close();
                    frame.fill_path(&path, FillRule::NonZero, background.mix(fill, 0.32), area);
                    frame.stroke_path(&path, stroke, color, area);
                } else if kind == ChartKind::Genogram {
                    let size = 25. * zoom;
                    let mark = Rect::new(x - size / 2., y - 22. * zoom, size, size);
                    let radius = if node.sex == "F" {
                        size / 2.
                    } else if node.sex == "M" {
                        2. * zoom
                    } else {
                        size / 4.
                    };
                    frame.rounded(mark, radius, background.mix(fill, 0.5));
                    frame.stroke_rounded(mark, radius, stroke, ink, area);
                } else {
                    let rect = Rect::new(x - 78. * zoom, y - 23. * zoom, 156. * zoom, 46. * zoom);
                    frame.rounded(rect, 9. * zoom, background.mix(fill, 0.3));
                    frame.stroke_rounded(rect, 9. * zoom, stroke, color, area);
                }
                if zoom * style.font < 6. {
                    continue;
                }
                let font = Font::ui(style.font * zoom).bold();
                let label = style.labels.get(&node.id).unwrap_or(&node.name);
                let available = if let Some(samples) = &node.sector {
                    (samples[0].x - samples[18].x)
                        .hypot(samples[0].y - samples[18].y)
                        .min(150.)
                        * zoom
                        * 0.8
                } else {
                    145. * zoom
                };
                let label = fitted(frame, font, label, available);
                let dy = if kind == ChartKind::Genogram {
                    14.
                } else {
                    -2.
                };
                let width = frame.measure(font, &label);
                frame.text(font, (x - width / 2., y + dy * zoom), &label, ink, area);
                if style.show_dates && !node.detail.is_empty() && node.sector.is_none() {
                    let font = Font::ui((style.font - 2.) * zoom);
                    let text = fitted(frame, font, crate::locale::tr(&node.detail), 145. * zoom);
                    let width = frame.measure(font, &text);
                    frame.text(
                        font,
                        (x - width / 2., y + (dy + 16.) * zoom),
                        &text,
                        ink,
                        area,
                    );
                }
            }
        });
    }

    pub fn svg(&self, style: &ChartStyle, title: &str, kind: ChartKind) -> String {
        use std::fmt::Write as _;
        let (x0, y0, x1, y1) = self.bounds(style);
        let view = format!(
            "{} {} {} {}",
            x0 - 20.,
            y0 - 20.,
            x1 - x0 + 40.,
            y1 - y0 + 40.
        );
        let mut svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{view}\"><title>{}</title>",
            crate::paper::escape(title)
        );
        for edge in &self.edges {
            let (a, b) = (&self.nodes[edge.from], &self.nodes[edge.to]);
            if style.hidden.contains(&a.id) || style.hidden.contains(&b.id) {
                continue;
            }
            let mid = (a.point.y + b.point.y) * 0.5;
            let segment = if edge.union {
                format!("L{} {}", b.point.x, b.point.y)
            } else {
                format!(
                    "C{} {} {} {} {} {}",
                    a.point.x, mid, b.point.x, mid, b.point.x, b.point.y
                )
            };
            let dash = if edge.dashed {
                " stroke-dasharray=\"4 3\""
            } else {
                ""
            };
            let _ = write!(
                svg,
                "<path d=\"M{} {} {segment}\" stroke=\"#{:06x}\" fill=\"none\"{dash}/>",
                a.point.x, a.point.y, style.color
            );
        }
        for node in &self.nodes {
            if style.hidden.contains(&node.id) {
                continue;
            }
            let (x, y) = (node.point.x, node.point.y);
            let tint = match node.sex.as_str() {
                "M" => "#e0f0fb",
                "F" => "#f8e4ee",
                _ => "#ecedf2",
            };
            if let Some(sector) = &node.sector {
                let points = sector
                    .iter()
                    .map(|p| format!("{},{}", p.x, p.y))
                    .collect::<Vec<_>>()
                    .join(" ");
                let _ = write!(
                    svg,
                    "<polygon points=\"{points}\" fill=\"{tint}\" stroke=\"#{:06x}\"/>",
                    style.color
                );
            } else if kind == ChartKind::Genogram && node.sex == "F" {
                let _ = write!(
                    svg,
                    "<circle cx=\"{x}\" cy=\"{}\" r=\"13\" fill=\"{tint}\" stroke=\"#{:06x}\"/>",
                    y - 8.,
                    style.color
                );
            } else {
                let (w, h) = if kind == ChartKind::Genogram {
                    (26., 26.)
                } else {
                    (156., 46.)
                };
                let _ = write!(svg, "<rect x=\"{}\" y=\"{}\" width=\"{w}\" height=\"{h}\" rx=\"7\" fill=\"{tint}\" stroke=\"#{:06x}\"/>", x - w / 2., y - 23., style.color);
            }
            let dy = if kind == ChartKind::Genogram {
                14.
            } else {
                -2.
            };
            let label = crate::paper::escape(style.labels.get(&node.id).unwrap_or(&node.name));
            let _ = write!(svg, "<text x=\"{x}\" y=\"{}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"{}\">{label}</text>", y + dy, style.font);
            if style.show_dates && node.sector.is_none() {
                let _ = write!(
                    svg,
                    "<text x=\"{x}\" y=\"{}\" text-anchor=\"middle\" font-size=\"{}\">{}</text>",
                    y + dy + 16.,
                    style.font - 2.,
                    crate::paper::escape(crate::locale::tr(&node.detail))
                );
            }
        }
        svg.push_str("</svg>");
        svg
    }
}

fn inside(polygon: &[Point], point: Point) -> bool {
    let mut inside = false;
    for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    inside
}

fn fitted(frame: &mut Frame<'_>, font: Font, value: &str, width: f32) -> String {
    if frame.measure(font, value) <= width {
        return value.to_owned();
    }
    let mut text = value.to_owned();
    while text.pop().is_some() {
        let candidate = format!("{text}…");
        if frame.measure(font, &candidate) <= width {
            return candidate;
        }
    }
    String::new()
}

fn make_node(data: &Data, id: &str, point: Point) -> Option<Node> {
    let person = data.get(id)?;
    let detail = ["BIRT", "DEAT"]
        .into_iter()
        .filter_map(|tag| data.event(id, tag))
        .map(|event| display_date(&event.data.date))
        .filter(|date| !date.is_empty())
        .collect::<Vec<_>>()
        .join(" – ");
    Some(Node {
        id: id.into(),
        name: person.title.clone(),
        detail,
        point,
        sex: person.data.sex.clone(),
        sector: None,
    })
}

pub struct ChartStyle {
    pub zoom: f32,
    pub pan: Point,
    pub font: f32,
    pub color: u32,
    pub show_dates: bool,
    pub selected: String,
    pub labels: HashMap<String, String>,
    pub hidden: HashSet<String>,
}

impl Default for ChartStyle {
    fn default() -> Self {
        Self {
            zoom: 1.,
            pan: Point::default(),
            font: 13.,
            color: 0x5279a9,
            show_dates: true,
            selected: String::new(),
            labels: HashMap::new(),
            hidden: HashSet::new(),
        }
    }
}

impl Chart {
    pub fn pdf(&self, style: &ChartStyle, title: &str, columns: usize, rows: usize) -> Vec<u8> {
        use std::fmt::Write as _;
        let (x0, y0, x1, y1) = self.bounds(style);
        let width = 842.;
        let height = 595.;
        let tile_x = width - 58.;
        let tile_y = height - 79.;
        let scale = (tile_x * columns as f32 / (x1 - x0)).min(tile_y * rows as f32 / (y1 - y0));
        let color = |shift| ((style.color >> shift) & 255_u32) as f32 / 255.;
        let mut pages = Vec::new();
        for row in 0..rows {
            for column in 0..columns {
                let x = |p: Point| 29. + (p.x - x0) * scale - tile_x * column as f32;
                let y = |p: Point| height - 44. - (p.y - y0) * scale + tile_y * row as f32;
                let mut stream = String::new();
                crate::paper::text(&mut stream, 29., 566., 16., title);
                crate::paper::text(
                    &mut stream,
                    29.,
                    16.,
                    9.,
                    &format!(
                        "Adelasia · {} / {}",
                        row * columns + column + 1,
                        rows * columns
                    ),
                );
                let _ = writeln!(
                    stream,
                    "q 23 30 {} {} re W n {} {} {} RG 1.2 w",
                    width - 46.,
                    height - 68.,
                    color(16),
                    color(8),
                    color(0)
                );
                for edge in &self.edges {
                    let (a, b) = (&self.nodes[edge.from], &self.nodes[edge.to]);
                    if style.hidden.contains(&a.id) || style.hidden.contains(&b.id) {
                        continue;
                    }
                    let (ax, ay, bx, by) = (x(a.point), y(a.point), x(b.point), y(b.point));
                    if edge.dashed {
                        stream.push_str("[4 3] 0 d\n");
                    }
                    if edge.union {
                        let _ = writeln!(stream, "{ax} {ay} m {bx} {by} l S");
                    } else {
                        let middle = (ay + by) / 2.;
                        let _ = writeln!(
                            stream,
                            "{ax} {ay} m {ax} {middle} {bx} {middle} {bx} {by} c S"
                        );
                    }
                    if edge.dashed {
                        stream.push_str("[] 0 d\n");
                    }
                }
                for node in &self.nodes {
                    if style.hidden.contains(&node.id) {
                        continue;
                    }
                    let (nx, ny) = (x(node.point), y(node.point));
                    let fill = match node.sex.as_str() {
                        "M" => "0.88 0.94 0.99",
                        "F" => "0.98 0.90 0.94",
                        _ => "0.92 0.93 0.96",
                    };
                    let _ = writeln!(stream, "{fill} rg");
                    if let Some(sector) = &node.sector {
                        for (index, &point) in sector.iter().enumerate() {
                            let _ = writeln!(
                                stream,
                                "{} {} {}",
                                x(point),
                                y(point),
                                if index == 0 { "m" } else { "l" }
                            );
                        }
                        stream.push_str("h B\n");
                    } else {
                        let _ = writeln!(
                            stream,
                            "{} {} {} {} re B",
                            nx - 78. * scale,
                            ny - 23. * scale,
                            156. * scale,
                            46. * scale
                        );
                    }
                    stream.push_str("0.10 0.16 0.25 rg\n");
                    let label = style.labels.get(&node.id).unwrap_or(&node.name);
                    let size = (style.font * scale).clamp(4., 25.);
                    let shift = label.chars().count() as f32 * size * 0.24;
                    crate::paper::text(&mut stream, nx - shift, ny + 1., size, label);
                    if style.show_dates && !node.detail.is_empty() && node.sector.is_none() {
                        let size = (size - 2.).max(4.);
                        let shift =
                            crate::locale::tr(&node.detail).chars().count() as f32 * size * 0.22;
                        crate::paper::text(
                            &mut stream,
                            nx - shift,
                            ny - 11. * scale,
                            size,
                            crate::locale::tr(&node.detail),
                        );
                    }
                }
                stream.push_str("Q\n");
                pages.push(stream);
            }
        }
        crate::paper::pdf(width, height, &pages)
    }
}

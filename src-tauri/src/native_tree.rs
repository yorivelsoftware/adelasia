use crate::locale::tr;
use crate::{
    family_graph::FamilyGraph,
    person_edit::display_date,
    tree_layout::{arrange, Point, TreeLayout, PERSON_HEIGHT, PERSON_WIDTH},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use cpui::{
    Bitmap, Color, ColorStop, Font, Frame, GradientShape, Key, Path, Rect, Response, Sizing,
    StrokeStyle, Ui,
};
use genealogy_core::model::{Entity, Relationship};
use image::{imageops::FilterType, RgbaImage};
use std::{cell::RefCell, collections::HashMap};

const PORTRAIT_SIZE: u32 = 512;
const ASSOCIATION: f32 = 31.0;
const ANCESTOR_TEAL: u32 = 0x4c8791;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    Person(usize),
    Family(usize),
}

pub struct TreeResponse {
    pub area: Response,
    pub clicked: Option<(Selection, bool)>,
    pub under_pointer: Option<Selection>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Angle {
    Flat,
    Raised,
    Oblique,
}

impl Angle {
    fn height(self) -> f32 {
        match self {
            Self::Flat => 1.,
            Self::Raised => 0.94,
            Self::Oblique => 0.81,
        }
    }
}

pub struct TreeScene {
    pub graph: FamilyGraph,
    pub folds: crate::family_graph::Folds,
    layout: TreeLayout,
    portraits: Vec<Option<RgbaImage>>,
    family_years: Vec<String>,
    symbols: RefCell<HashMap<(u8, u32), Bitmap>>,
    photo_scales: RefCell<HashMap<(usize, u32), Bitmap>>,
    pub angle: Angle,
    zoom: f32,
    pan: Point,
    press: Option<Point>,
    dragged: bool,
}

impl TreeScene {
    pub fn new(graph: FamilyGraph) -> Self {
        let layout = arrange(&graph);
        let family_years = layout
            .bands
            .iter()
            .map(|band| {
                let years = band
                    .iter()
                    .filter_map(|&node| {
                        graph
                            .details
                            .get(&graph.people[layout.people[node].person].id)
                    })
                    .flat_map(|details| details.birth.split_ascii_whitespace())
                    .filter(|word| word.len() >= 3)
                    .filter_map(|word| word.parse::<u32>().ok());
                years
                    .fold(None, |range: Option<(u32, u32)>, year| {
                        let (low, high) = range.unwrap_or((year, year));
                        Some((low.min(year), high.max(year)))
                    })
                    .map_or_else(String::new, |(first, last)| {
                        if first == last {
                            first.to_string()
                        } else {
                            format!("{first}–{last}")
                        }
                    })
            })
            .collect();
        let portraits = graph
            .people
            .iter()
            .map(|person| {
                let url = graph.details.get(&person.id)?.portrait.as_ref()?;
                let png = STANDARD
                    .decode(url.strip_prefix("data:image/png;base64,")?)
                    .ok()?;
                let photo = image::load_from_memory(&png).ok()?;
                let side = photo.width().min(photo.height()).clamp(1, PORTRAIT_SIZE);
                Some(
                    photo
                        .resize_to_fill(side, side, FilterType::Lanczos3)
                        .into_rgba8(),
                )
            })
            .collect();
        Self {
            graph,
            folds: Default::default(),
            layout,
            portraits,
            family_years,
            angle: Angle::Raised,
            zoom: 1.0,
            pan: Point::default(),
            press: None,
            dragged: false,
            symbols: RefCell::default(),
            photo_scales: RefCell::default(),
        }
    }

    pub fn reset(&mut self) {
        self.zoom = 1.;
        self.pan = Point::default();
    }

    pub fn zoom_level(&self) -> f32 {
        self.zoom
    }

    pub fn keep_view_from(&mut self, previous: &Self) {
        if self.graph.focus_id == previous.graph.focus_id {
            self.zoom = previous.zoom;
            self.pan = previous.pan;
        }
    }

    pub fn entity(&self, selection: Selection) -> &Entity {
        match selection {
            Selection::Person(i) => &self.graph.people[i],
            Selection::Family(i) => &self.graph.families[i],
        }
    }

    fn avatar(&self, index: usize, side: u32) -> Option<Bitmap> {
        let side = side.clamp(12, 1024).div_ceil(8) * 8;
        if let Some(photo) = &self.portraits[index] {
            let mut cache = self.photo_scales.borrow_mut();
            if let Some(bitmap) = cache.get(&(index, side)) {
                return Some(bitmap.clone());
            }
            if cache.len() >= (16_000_000 / (side as usize * side as usize)).clamp(16, 192) {
                cache.clear();
            }
            let mut photo = image::imageops::resize(photo, side, side, FilterType::Triangle);
            round_photo(&mut photo);
            let bitmap = Bitmap::from_rgba(side, side, photo.into_raw())?;
            cache.insert((index, side), bitmap.clone());
            return Some(bitmap);
        }
        let tint = match self.graph.people[index].data.sex.as_str() {
            "M" => 0,
            "F" => 1,
            _ => 2,
        };
        let mut cache = self.symbols.borrow_mut();
        if let Some(bitmap) = cache.get(&(tint, side)) {
            return Some(bitmap.clone());
        }
        if cache.len() >= 48 {
            cache.clear();
        }
        let mut image = crate::macos_platform::person_symbol(side)?;
        let color = [[94, 172, 238], [230, 133, 177], [148, 157, 170]][tint as usize];
        for pixel in image.pixels_mut() {
            pixel.0[..3].copy_from_slice(&color);
        }
        let bitmap = Bitmap::from_rgba(side, side, image.into_raw())?;
        cache.insert((tint, side), bitmap.clone());
        Some(bitmap)
    }

    pub fn portrait_bitmap(&self, id: &str) -> Option<Bitmap> {
        let index = self
            .graph
            .people
            .iter()
            .position(|person| person.id == id)?;
        self.avatar(index, 128)
    }

    pub fn zoom(&mut self, ratio: f32, anchor: Point) {
        let next = (self.zoom * ratio).clamp(0.35, 110.);
        let change = next / self.zoom;
        self.pan = Point(
            anchor.0 - (anchor.0 - self.pan.0) * change,
            anchor.1 - (anchor.1 - self.pan.1) * change,
        );
        self.zoom = next;
    }

    pub fn show(&mut self, ui: &mut Ui<'_>) -> TreeResponse {
        let response = ui
            .custom_area(1, Sizing::FILL, Sizing::FILL)
            .opaque()
            .track_pointer()
            .keys(&[Key::Left, Key::Right, Key::Up, Key::Down, Key::Home])
            .aria_label(tr("Albero delle famiglie. Usa le frecce per spostarti."))
            .response();
        ui.grab(&response);
        let rect = response.rect();
        let pointer = ui.input().pointer.map(|(x, y)| Point(x, y));
        let pinch = ui.pinch_on(&response);
        let input = ui.input();
        let mut delta = Point(0., 0.);
        if let Some(pinch) = pinch {
            self.zoom(
                pinch.factor,
                Point(pinch.center.0 - rect.w / 2., pinch.center.1 - rect.h / 2.),
            );
        } else if response.hovered() {
            delta = Point(-input.scroll_x, -input.scroll);
        }
        if response.pressed() && input.down {
            if let Some(point) = pointer {
                if let Some(previous) = self.press {
                    let movement = Point(point.0 - previous.0, point.1 - previous.1);
                    self.dragged |= movement.0.abs() + movement.1.abs() > 0.5;
                    delta.0 += movement.0;
                    delta.1 += movement.1;
                } else {
                    self.dragged = false;
                }
                self.press = Some(point);
            }
        } else {
            self.press = None;
        }
        for (key, x, y) in [
            (Key::Left, 35., 0.),
            (Key::Right, -35., 0.),
            (Key::Up, 0., 35.),
            (Key::Down, 0., -35.),
        ] {
            if ui.key_pressed_on(&response, key) {
                delta.0 += x;
                delta.1 += y;
            }
        }
        self.pan.0 += delta.0;
        self.pan.1 += delta.1;
        if ui.key_pressed_on(&response, Key::Home) {
            self.reset();
        }
        let under_pointer = pointer
            .filter(|_| response.hovered() || response.clicked() || response.secondary_clicked())
            .and_then(|point| self.hit(rect, point));
        if under_pointer.is_some() && response.hovered() && !self.dragged {
            ui.set_cursor(cpui::CursorIcon::Pointer);
        }
        let clicked = under_pointer
            .filter(|_| response.clicked() && !self.dragged)
            .map(|selection| (selection, response.clicks() >= 2));
        TreeResponse {
            area: response,
            clicked,
            under_pointer,
        }
    }

    fn scale(&self, rect: Rect) -> f32 {
        ((rect.w - 24.) / self.layout.width)
            .min((rect.h - 18.) / (self.layout.height * self.angle.height()))
            .clamp(0.001, 1.2)
            * self.zoom
    }

    fn project(&self, rect: Rect, point: Point, scale: f32) -> Point {
        let y = point.1 - self.layout.height * 0.5;
        let x = point.0 - self.layout.width * 0.5;
        let (strength, slant) = match self.angle {
            Angle::Flat => (0., 0.),
            Angle::Raised => (0.12, 0.),
            Angle::Oblique => (0.21, 0.22),
        };
        let perspective = 1. + strength * y / self.layout.height;
        Point(
            rect.x + rect.w * 0.5 + (x * perspective + y * slant) * scale + self.pan.0,
            rect.y + rect.h * 0.5 + y * scale * self.angle.height() + self.pan.1,
        )
    }

    fn junction(&self, viewport: Rect, home: &crate::tree_layout::Household, scale: f32) -> Point {
        let mut joint = self.project(viewport, home.joint, scale);
        if let Some(&first) = home.partners.first() {
            let y = self.layout.people[first].center.1;
            joint = self.project(viewport, Point(home.joint.0, y), scale);
            joint.1 += ASSOCIATION * scale;
        }
        joint
    }

    fn hit(&self, viewport: Rect, point: Point) -> Option<Selection> {
        let scale = self.scale(viewport);
        for household in &self.layout.households {
            let center = self.junction(viewport, household, scale);
            if (point.0 - center.0).abs() <= 13. * scale
                && (point.1 - center.1).abs() <= 12. * scale
            {
                return Some(Selection::Family(household.family));
            }
        }
        for node in self.layout.people.iter().rev() {
            let center = self.project(viewport, node.center, scale);
            let area = person_rect(center, scale);
            if point.0 >= area.x
                && point.0 <= area.right()
                && point.1 >= area.y
                && point.1 <= area.bottom()
            {
                return Some(Selection::Person(node.person));
            }
        }
        None
    }

    pub fn draw(&self, frame: &mut Frame<'_>, viewport: Rect, dark: bool, selected_id: &str) {
        let paper = if dark {
            Color::hex(0x17212c)
        } else {
            Color::hex(0xf7f9fc)
        };
        frame.within(viewport, |frame| {
            frame.rect(viewport, paper);
            let scale = self.scale(viewport);
            let point = |p| self.project(viewport, p, scale);
            let edge = |rank: i32, right: bool| {
                let accent = Color::hex(match rank {
                    ..=-5 => 0x4ab4ac,
                    -4 => 0x70ae64,
                    -3 => ANCESTOR_TEAL,
                    -2 => 0xc47a38,
                    -1 => 0xc65085,
                    0 => 0xa151c3,
                    1 => 0x6357c1,
                    _ => 0x4a809b,
                });
                let accent = if right {
                    accent.mix(Color::hex(0x778392), 0.19)
                } else {
                    accent
                };
                if dark {
                    accent.mix(Color::hex(0xd0e6f4), 0.39)
                } else {
                    accent
                }
            };
            for (band, years) in self.layout.bands.iter().zip(&self.family_years) {
                let first = &self.layout.people[band[0]];
                let rank = first.rank;
                let mut from = point(first.center);
                let to = point(self.layout.people[*band.last().unwrap()].center);
                from.1 += ASSOCIATION * scale;
                let joint = Point((from.0 + to.0) / 2., from.1);
                let tint = edge(rank, first.center.0 > self.layout.width / 2.);
                let plaque = Rect::new(
                    from.0 - 68. * scale,
                    joint.1 - 37. * scale,
                    to.0 - from.0 + 136. * scale,
                    124. * scale,
                );
                let pastel = Color::hex(match rank {
                    ..=-5 => 0xb4f3ef,
                    -4 => 0xb6f4ce,
                    -3 => 0xe3f6ad,
                    -2 => 0xffdfbd,
                    -1 => 0xffccdf,
                    0 => 0xf7cffb,
                    1 => 0xded7ff,
                    _ => 0xccdeff,
                });
                let backing = if dark {
                    paper.mix(tint, 0.22)
                } else {
                    paper.mix(pastel, 0.84)
                };
                plate(
                    frame,
                    plaque,
                    viewport,
                    backing,
                    tint,
                    scale,
                    self.angle != Angle::Flat,
                );
                if scale >= 0.42 && band.len() >= 2 {
                    let font = Font::ui((9.5 * scale).max(5.)).bold();
                    let tag = match rank {
                        0 => tr("Radice").to_owned(),
                        n => format!("{} {:+}", tr("Gen."), -n),
                    };
                    let caption = if years.is_empty() {
                        tag
                    } else {
                        format!("{tag}  ·  {years}")
                    };
                    let caption_width = frame.measure(font, &caption);
                    let x = plaque.x + 9. * scale;
                    let first_width = (point(self.layout.people[band[1]].center).0 - from.0) * 0.5;
                    if caption_width + 14. * scale < first_width + 68. * scale
                        && self.graph.people[first.person].id != selected_id
                        && self.graph.people[first.person].id != self.graph.focus_id
                    {
                        frame.text(
                            font,
                            (x, plaque.bottom() - 5. * scale),
                            &caption,
                            tint,
                            viewport,
                        );
                    }
                }
            }
            for home in &self.layout.households {
                let joint = self.junction(viewport, home, scale);
                let tint = edge(home.rank, home.joint.0 > self.layout.width / 2.);
                for &index in &home.partners {
                    let center = point(self.layout.people[index].center);
                    route(
                        frame,
                        joint,
                        Point(center.0, center.1 + ASSOCIATION * scale),
                        scale,
                        tint,
                        (false, None),
                        viewport,
                    );
                }
            }

            // Child stems leave the couple's shared junction and split across the next generation.
            for home in &self.layout.households {
                let joint = self.junction(viewport, home, scale);
                let tint = edge(home.rank, home.joint.0 > self.layout.width / 2.);
                for &(index, relation) in &home.children {
                    let child = point(self.layout.people[index].center);
                    let dashed = matches!(
                        relation,
                        Relationship::Adoptive | Relationship::Foster | Relationship::Step
                    );
                    route(
                        frame,
                        joint,
                        Point(child.0, child.1 + ASSOCIATION * scale),
                        scale,
                        tint,
                        (
                            dashed,
                            Some(
                                child.1
                                    - (10.
                                        + (self.angle.height() * 177. - 136.).max(5.) * home.rail)
                                        * scale,
                            ),
                        ),
                        viewport,
                    );
                }
            }
            for home in &self.layout.households {
                let joint = self.junction(viewport, home, scale);
                let tone = edge(home.rank, home.joint.0 > self.layout.width / 2.);
                if home.partners.len() < 2 {
                    frame.rounded(
                        Rect::new(
                            joint.0 - 4. * scale,
                            joint.1 - 4. * scale,
                            8. * scale,
                            8. * scale,
                        ),
                        4. * scale,
                        tone,
                    );
                    continue;
                }
                let hit = Rect::new(
                    joint.0 - 10. * scale,
                    joint.1 - 9. * scale,
                    20. * scale,
                    18. * scale,
                );
                frame.rounded(hit, 6. * scale, paper);
                frame.stroke_rounded(
                    hit,
                    6. * scale,
                    StrokeStyle::new((1.3 * scale).max(0.8)),
                    tone,
                    viewport,
                );
                for offset in [-2.7, 2.7] {
                    let ring = Rect::new(
                        joint.0 + (offset - 4.) * scale,
                        joint.1 - 3.5 * scale,
                        8. * scale,
                        7. * scale,
                    );
                    frame.stroke_rounded(
                        ring,
                        4. * scale,
                        StrokeStyle::new((1.1 * scale).max(0.65)),
                        tone,
                        viewport,
                    );
                }
            }

            for node in &self.layout.people {
                let center = point(node.center);
                let bounds = person_rect(center, scale);
                if bounds.intersect(viewport).w <= 0. || bounds.intersect(viewport).h <= 0. {
                    continue;
                }
                let person = &self.graph.people[node.person];
                let focal = person.id == self.graph.focus_id;
                let color = edge(node.rank, node.center.0 > self.layout.width / 2.);
                let held = person.id == selected_id;
                let ink = if dark {
                    Color::hex(0xe8ecf1)
                } else {
                    Color::hex(0x21313b)
                };
                if focal || held {
                    let ring = Rect::new(
                        center.0 - 61. * scale,
                        center.1 - 5. * scale,
                        122. * scale,
                        122. * scale,
                    );
                    frame.shadow(
                        ring,
                        61. * scale,
                        (7. * scale).min(16.),
                        3. * scale,
                        color.alpha(0.3),
                        None,
                    );
                    frame.rounded(ring, 61. * scale, paper.mix(Color::hex(0x84e3ea), 0.14));
                    frame.stroke_rounded(
                        ring,
                        61. * scale,
                        StrokeStyle::new((2.3 * scale).max(1.)).dash(&[2. * scale, 4. * scale], 0.),
                        color,
                        viewport,
                    );
                }
                let portrait_scale = scale
                    * if focal {
                        1.12
                    } else {
                        1. - 0.06 * node.rank.unsigned_abs().min(5) as f32
                    };
                let frame_rect = Rect::new(
                    center.0 - 28. * portrait_scale,
                    center.1 + ASSOCIATION * scale - 27.5 * portrait_scale,
                    56. * portrait_scale,
                    55. * portrait_scale,
                );
                frame.shadow(
                    frame_rect,
                    12. * scale,
                    (5. * scale).min(16.),
                    (2. * scale).min(7.),
                    color.alpha(0.34),
                    None,
                );
                frame.rounded(frame_rect, 12. * scale, paper);
                let inset = Rect::new(
                    frame_rect.x + 3. * scale,
                    frame_rect.y + 3. * scale,
                    frame_rect.w - 6. * scale,
                    frame_rect.h - 6. * scale,
                );
                if let Some(avatar) =
                    self.avatar(node.person, (inset.w * frame.scale()).ceil() as u32)
                {
                    let (width, height) = avatar.size();
                    frame.pixels_scaled(inset, width, height, avatar.rgba(), viewport);
                } else {
                    fallback_avatar(frame, inset, color);
                }
                frame.stroke_rounded(
                    frame_rect,
                    12. * scale,
                    StrokeStyle::new((1.4 * scale).max(0.7)),
                    color.alpha(0.7),
                    viewport,
                );
                for up in [true, false] {
                    if self.folds.contains(&(person.id.clone(), up)) {
                        let x = frame_rect.right() - 6. * scale;
                        let y = if up {
                            frame_rect.y
                        } else {
                            frame_rect.bottom()
                        };
                        frame.rounded(
                            Rect::new(x - 9. * scale, y - 9. * scale, 18. * scale, 18. * scale),
                            9. * scale,
                            color,
                        );
                        frame.text(
                            Font::ui(15. * scale).bold(),
                            (x - 5. * scale, y + 5. * scale),
                            "+",
                            paper,
                            viewport,
                        );
                    }
                }
                if scale < 0.24 {
                    continue;
                }
                let title = if person.title.trim().is_empty() {
                    tr("Senza nome")
                } else {
                    &person.title
                };
                let mut size = (13. * scale).max(5.);
                while frame.measure(Font::ui(size).bold(), title) > bounds.w - 10. * scale
                    && size > (9.5 * scale).max(5.)
                {
                    size -= 0.5 * scale;
                }
                label(
                    frame,
                    center,
                    73.,
                    title,
                    Font::ui(size).bold(),
                    ink,
                    bounds,
                    scale,
                );
                if let Some(vital) = self.graph.details.get(&person.id) {
                    if !vital.birth.is_empty() {
                        label(
                            frame,
                            center,
                            89.,
                            &format!("✦ {}", display_date(&vital.birth)),
                            Font::ui((11. * scale).max(5.)),
                            ink.alpha(0.78),
                            bounds,
                            scale,
                        );
                    }
                    if !vital.death.is_empty() {
                        label(
                            frame,
                            center,
                            103.,
                            &format!("† {}", display_date(&vital.death)),
                            Font::ui((11. * scale).max(5.)),
                            ink.alpha(0.78),
                            bounds,
                            scale,
                        );
                    }
                }
            }
        });
    }
}

fn person_rect(center: Point, scale: f32) -> Rect {
    Rect::new(
        center.0 - PERSON_WIDTH * scale * 0.5,
        center.1,
        PERSON_WIDTH * scale,
        PERSON_HEIGHT * scale,
    )
}

fn plate(
    frame: &mut Frame<'_>,
    rect: Rect,
    clip: Rect,
    base: Color,
    edge: Color,
    scale: f32,
    depth: bool,
) {
    let radius = 13. * scale;
    if depth {
        frame.shadow(
            rect,
            radius,
            (8. * scale).min(18.),
            (5. * scale).min(9.),
            edge.alpha(0.22),
            None,
        );
        let lip = Rect::new(rect.x, rect.y + (4. * scale).min(12.), rect.w, rect.h);
        frame.rounded(lip, radius, base.mix(edge, 0.32));
    }
    let stops = [
        ColorStop::new(base.mix(Color::hex(0xffffff), 0.21), 0.0),
        ColorStop::new(base.mix(edge, 0.08), 1.0),
    ];
    frame.fill_gradient(rect, radius, GradientShape::Linear(155.), &stops, clip);
    frame.stroke_rounded(
        rect,
        radius,
        StrokeStyle::new((0.9 * scale).max(0.55)),
        edge.alpha(0.33),
        clip,
    );
}

fn route(
    frame: &mut Frame<'_>,
    a: Point,
    b: Point,
    scale: f32,
    color: Color,
    (dashed, rail): (bool, Option<f32>),
    clip: Rect,
) {
    let mut path = Path::new();
    path.move_to(a.0, a.1);
    if let Some(rail) = rail.filter(|y| *y > a.1 + 10. * scale && *y < b.1) {
        let bend = (10. * scale).min((b.0 - a.0).abs() / 2.).min(rail - a.1);
        let direction = (b.0 - a.0).signum();
        path.line_to(a.0, rail - bend);
        path.quad_to(a.0, rail, a.0 + direction * bend, rail);
        path.line_to(b.0 - direction * bend, rail);
        path.quad_to(b.0, rail, b.0, rail + bend);
        path.line_to(b.0, b.1);
    } else if (b.1 - a.1).abs() < 12. * scale {
        path.line_to(b.0, b.1);
    } else {
        let mid = a.1 + (b.1 - a.1) * 0.56;
        path.cubic_to(a.0, mid, b.0, mid, b.0, b.1);
    }
    let size = (1.8 * scale).max(0.75);
    let lengths = [4.1 * scale, 3.2 * scale];
    let style = StrokeStyle::new(size);
    frame.stroke_path(
        &path,
        if dashed {
            style.dash(&lengths, 0.)
        } else {
            style
        },
        color,
        clip,
    );
}

#[allow(clippy::too_many_arguments)]
fn label(
    frame: &mut Frame<'_>,
    center: Point,
    y: f32,
    text: &str,
    font: Font,
    color: Color,
    clip: Rect,
    scale: f32,
) {
    let available = (clip.w - 8. * scale).max(0.);
    let mut shown = text.to_owned();
    if frame.measure(font, &shown) > available {
        while shown.pop().is_some() && frame.measure(font, &format!("{shown}…")) > available {}
        shown.push('…');
    }
    let left = center.0 - frame.measure(font, &shown) / 2.;
    frame.text(font, (left, center.1 + y * scale), &shown, color, clip);
}

fn round_photo(photo: &mut RgbaImage) {
    let side = photo.width();
    let radius = side as f32 * 0.18;
    let distance = |p: u32| p.min(side - 1 - p) as f32 + 0.5;
    for (x, y, pixel) in photo.enumerate_pixels_mut() {
        let dx = (radius - distance(x)).max(0.);
        let dy = (radius - distance(y)).max(0.);
        pixel.0[3] = (f32::from(pixel.0[3]) * (radius + 0.5 - dx.hypot(dy)).clamp(0., 1.)) as u8;
    }
}

fn fallback_avatar(frame: &mut Frame<'_>, rect: Rect, tint: Color) {
    let radius = rect.w * 0.16;
    frame.rounded(
        Rect::new(
            rect.x + rect.w * 0.34,
            rect.y + rect.h * 0.12,
            radius * 2.,
            radius * 2.,
        ),
        radius,
        tint,
    );
    frame.rounded(
        Rect::new(
            rect.x + rect.w * 0.19,
            rect.y + rect.h * 0.51,
            rect.w * 0.62,
            rect.h * 0.32,
        ),
        radius,
        tint,
    );
}

use crate::locale::tr;
use crate::{explore::MapPoint, visual_chart::Point};
use cpui::{Color, Font, Frame, Key, Rect, Sizing, StrokeStyle, Ui};

pub const GLOBE_TAG: u32 = 23;

pub struct Globe {
    lat: f32,
    lon: f32,
    previous: Option<Point>,
    moved: bool,
    zoom: f32,
    surface: Option<Surface>,
    pub route: Vec<MapPoint>,
    pub selected: String,
}

impl Default for Globe {
    fn default() -> Self {
        Self {
            lat: 26.,
            lon: 12.,
            previous: None,
            moved: false,
            zoom: 1.,
            surface: None,
            route: Vec::new(),
            selected: String::new(),
        }
    }
}

impl Globe {
    fn magnify(&mut self, ratio: f32) {
        self.zoom = (self.zoom * ratio).clamp(1., 128.);
    }

    pub fn controls(&mut self, ui: &mut Ui<'_>) {
        ui.row().gap(6).children(|ui| {
            if ui.button("−").small().disabled(self.zoom <= 1.).clicked() {
                self.magnify(0.66667);
            }
            ui.text(format!("{:.0}%", 100. * self.zoom)).w(60);
            if ui.button("+").small().disabled(self.zoom >= 128.).clicked() {
                self.magnify(1.5);
            }
            if ui.button(tr("Globo intero")).small().clicked() {
                self.zoom = 1.;
            }
            ui.text(tr("Trascina per ruotare · Scorri o pizzica per lo zoom"))
                .text_sm()
                .muted();
        });
    }

    pub fn center(&mut self, place: &MapPoint) {
        self.zoom = self.zoom.max(8.);
        self.lat = place.lat as f32;
        self.lon = place.lon as f32;
        self.selected.clone_from(&place.id);
    }

    pub fn ui(&mut self, ui: &mut Ui<'_>, points: &[MapPoint]) {
        let response = ui
            .custom_area(GLOBE_TAG, Sizing::FILL, Sizing::FILL)
            .opaque()
            .track_pointer()
            .keys(&[Key::Left, Key::Right, Key::Up, Key::Down])
            .aria_label(tr(
                "Globo genealogico. Trascina o usa le frecce per ruotarlo.",
            ))
            .response();
        ui.grab(&response);
        if let Some(pinch) = ui.pinch_on(&response) {
            self.magnify(pinch.factor);
        } else if response.hovered() {
            self.magnify((ui.input().scroll * 0.008).clamp(-0.45, 0.45).exp());
        }
        let point = ui.input().pointer.map(|(x, y)| Point { x, y });
        if response.pressed() && ui.input().down {
            if let Some(point) = point {
                if let Some(previous) = self.previous {
                    let rotation = 57.3 / (radius(response.rect()) * self.zoom);
                    let dx = point.x - previous.x;
                    let dy = point.y - previous.y;
                    self.moved |= dx.abs() + dy.abs() > 0.3;
                    self.lon = (self.lon - dx * rotation / self.lat.to_radians().cos().max(0.05))
                        .rem_euclid(360.);
                    self.lat = (self.lat + dy * rotation).clamp(-89., 89.);
                } else {
                    self.moved = false;
                }
                self.previous = Some(point);
            }
        } else {
            self.previous = None;
        }
        for (key, latitude, longitude) in [
            (Key::Left, 0., -8.),
            (Key::Right, 0., 8.),
            (Key::Up, 8., 0.),
            (Key::Down, -8., 0.),
        ] {
            if ui.key_pressed_on(&response, key) {
                self.lat = (self.lat + latitude / self.zoom).clamp(-89., 89.);
                self.lon = (self.lon + longitude / self.zoom).rem_euclid(360.);
            }
        }
        if response.clicked() && !self.moved {
            if let Some(point) = point {
                let view = Projection::new(response.rect(), self.lat, self.lon, self.zoom);
                let closest = points
                    .iter()
                    .filter_map(|place| {
                        let (x, y, z) = view.project(place.lat as f32, place.lon as f32);
                        let d = (point.x - x).hypot(point.y - y);
                        (z >= 0. && d <= 14.).then_some((d, place))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, place)) = closest {
                    self.selected.clone_from(&place.id);
                }
                if response.clicks() >= 2 {
                    if let Some((lat, lon, _)) = view.inverse(point.x, point.y) {
                        self.lat = lat;
                        self.lon = lon;
                        self.magnify(2.);
                    }
                }
            }
        }
    }

    pub fn draw(
        &mut self,
        frame: &mut Frame<'_>,
        rect: Rect,
        points: &[MapPoint],
        dark: bool,
        travel: bool,
    ) {
        let points = if travel {
            self.route.as_slice()
        } else {
            points
        };
        let view = Projection::new(rect, self.lat, self.lon, self.zoom);
        let density = if self.previous.is_some() {
            0.55
        } else {
            frame.scale().min(1.5)
        };
        let key = [rect.w, rect.h, self.lat, self.lon, self.zoom, density];
        if self.surface.as_ref().is_none_or(|s| s.key != key) {
            self.surface = Some(Surface::make(&view, rect, key));
        }
        frame.within(rect, |frame| {
            frame.rect(rect, Color::hex(if dark { 0x101c2c } else { 0xeaf0f8 }));
            if let Some(surface) = &self.surface {
                frame.pixels_scaled(rect, surface.width, surface.height, &surface.pixels, rect);
            }
            if self.route.len() > 1 {
                let mut path = cpui::Path::new();
                for pair in self.route.windows(2) {
                    let mut visible = false;
                    for i in 0..=128 {
                        let (lat, lon) = arc(&pair[0], &pair[1], i as f32 / 128.);
                        let (x, y, z) = view.project(lat, lon);
                        if z >= 0. {
                            if visible {
                                path.line_to(x, y);
                            } else {
                                path.move_to(x, y);
                            }
                        }
                        visible = z >= 0.;
                    }
                }
                frame.stroke_path(
                    &path,
                    StrokeStyle::new(4.),
                    Color::hex(0x10243e).alpha(0.55),
                    rect,
                );
                frame.stroke_path(&path, StrokeStyle::new(2.), Color::hex(0xffdf84), rect);
            }
            for place in points {
                let (x, y, z) = view.project(place.lat as f32, place.lon as f32);
                if z < 0. || x < rect.x || x > rect.right() || y < rect.y || y > rect.bottom() {
                    continue;
                }
                let radius = (4. + place.weight.sqrt() as f32).clamp(4., 13.);
                let selected = self.selected == place.id;
                frame.rounded(
                    Rect::new(x - radius, y - radius, radius * 2., radius * 2.),
                    radius,
                    Color::hex(if selected { 0xfff1a8 } else { 0xffb762 }),
                );
                frame.stroke_rounded(
                    Rect::new(x - radius, y - radius, 2. * radius, 2. * radius),
                    radius,
                    StrokeStyle::new(1.5),
                    Color::hex(0xffffff),
                    rect,
                );
            }
            for (i, p) in self.route.iter().enumerate() {
                let (x, y, z) = view.project(p.lat as f32, p.lon as f32);
                if z >= 0. && x >= rect.x && x <= rect.right() && y >= rect.y && y <= rect.bottom()
                {
                    let label = (i + 1).to_string();
                    let font = Font::ui(11.).bold();
                    let width = frame.measure(font, &label);
                    frame.rounded(
                        Rect::new(x - 10., y - 10., 20., 20.),
                        10.,
                        Color::hex(0xfcecbe),
                    );
                    frame.text(
                        font,
                        (x - width / 2., y + 4.),
                        &label,
                        Color::hex(0x11324a),
                        rect,
                    );
                }
            }
            if let Some(place) = points.iter().find(|p| p.id == self.selected) {
                let (x, y, z) = view.project(place.lat as f32, place.lon as f32);
                if z >= 0. && x >= rect.x && x <= rect.right() && y >= rect.y && y <= rect.bottom()
                {
                    let font = Font::ui(13.).bold();
                    let width = frame.measure(font, &place.name) + 20.;
                    let left = (x - width / 2.)
                        .min(rect.right() - width - 4.)
                        .max(rect.x + 4.);
                    let top = if y < rect.y + 50. { y + 16. } else { y - 43. };
                    frame.rounded(
                        Rect::new(left, top, width, 27.),
                        8.,
                        Color::hex(0x10243e).alpha(0.92),
                    );
                    frame.text(
                        font,
                        (left + 10., top + 18.),
                        &place.name,
                        Color::hex(0xffffff),
                        rect,
                    );
                }
            }
        });
    }
}

struct Projection {
    x: f32,
    y: f32,
    radius: f32,
    lat: f32,
    lon: f32,
}

fn radius(rect: Rect) -> f32 {
    (rect.w.min(rect.h) * 0.44).max(1.)
}

impl Projection {
    fn new(rect: Rect, lat: f32, lon: f32, zoom: f32) -> Self {
        Self {
            x: rect.x + rect.w / 2.,
            y: rect.y + rect.h / 2.,
            radius: radius(rect) * zoom,
            lat: lat.to_radians(),
            lon,
        }
    }

    fn project(&self, lat: f32, lon: f32) -> (f32, f32, f32) {
        let (sin, cos) = lat.to_radians().sin_cos();
        let (sl, cl) = (lon - self.lon).to_radians().sin_cos();
        let (s0, c0) = self.lat.sin_cos();
        (
            self.x + self.radius * cos * sl,
            self.y - self.radius * (c0 * sin - s0 * cos * cl),
            s0 * sin + c0 * cos * cl,
        )
    }
    fn inverse(&self, x: f32, y: f32) -> Option<(f32, f32, f32)> {
        let u = (x - self.x) / self.radius;
        let v = (self.y - y) / self.radius;
        let depth = 1. - u * u - v * v;
        if depth < 0. {
            return None;
        }
        let z = depth.sqrt();
        let (s, c) = self.lat.sin_cos();
        let lat = (z * s + v * c).clamp(-1., 1.).asin().to_degrees();
        let lon = (self.lon + u.atan2(z * c - v * s).to_degrees() + 180.).rem_euclid(360.) - 180.;
        Some((lat, lon, z))
    }
}

// Render only the viewport, including at the maximum zoom level.
struct Surface {
    key: [f32; 6],
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}
impl Surface {
    fn make(view: &Projection, rect: Rect, key: [f32; 6]) -> Self {
        static LAND: std::sync::OnceLock<Vec<Vec<u16>>> = std::sync::OnceLock::new();
        let land = LAND.get_or_init(|| {
            let mut words = include_bytes!("../assets/land.bin")
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]));
            assert_eq!(words.next(), Some(16384));
            let rows = words.next().unwrap();
            (0..rows)
                .map(|_| {
                    let n = words.next().unwrap() as usize;
                    words.by_ref().take(n).collect()
                })
                .collect()
        });
        let width = (rect.w * key[5]).clamp(1., 2200.) as u32;
        let height = (rect.h * key[5]).clamp(1., 1600.) as u32;
        let mut pixels = vec![0; width as usize * height as usize * 4];
        let dx = rect.w / width as f32;
        let dy = rect.h / height as f32;
        for (row, line) in pixels.chunks_exact_mut(width as usize * 4).enumerate() {
            let y = rect.y + (row as f32 + 0.5) * dy;
            for (col, pixel) in line.chunks_exact_mut(4).enumerate() {
                let x = rect.x + (col as f32 + 0.5) * dx;
                let Some((lat, lon, z)) = view.inverse(x, y) else {
                    continue;
                };
                let scan = &land[(((90. - lat) * 8192. / 180.) as usize).min(8191)];
                let pos = ((lon + 180.) * 16384. / 360.) as u16;
                let solid = scan.partition_point(|&v| v <= pos) % 2 == 1;
                let light = 0.61 + z * 0.39 - 0.18 * (x - view.x + y - view.y) / view.radius;
                let rgb = if solid {
                    [133., 190., 164.]
                } else {
                    [36., 107., 151.]
                };
                let haze = (1. - z).powi(4);
                for i in 0..3 {
                    pixel[i] = (rgb[i] * light + 72. * haze) as u8;
                }
                pixel[3] = 255;
            }
        }
        Self {
            key,
            width,
            height,
            pixels,
        }
    }
}

// Interpolate unit vectors to follow the short arc across the date line.
fn arc(a: &MapPoint, b: &MapPoint, t: f32) -> (f32, f32) {
    let xyz = |p: &MapPoint| {
        let (s, c) = (p.lat as f32).to_radians().sin_cos();
        let (u, v) = (p.lon as f32).to_radians().sin_cos();
        [c * v, c * u, s]
    };
    let (a, b) = (xyz(a), xyz(b));
    let mix = |i: usize| a[i] * (1. - t) + b[i] * t;
    let (x, y, z) = (mix(0), mix(1), mix(2));
    (z.atan2(x.hypot(y)).to_degrees(), y.atan2(x).to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_preserves_center_and_hit_testing() {
        let mut globe = Globe::default();
        globe.magnify(24.);
        let rect = Rect::new(80., 30., 560., 440.);
        let view = Projection::new(rect, 45., 9., globe.zoom);
        let (x, y, z) = view.project(45.46, 9.19);
        assert!(z > 0. && y < view.y - 30.);
        let (lat, lon, _) = view.inverse(x, y).unwrap();
        assert!((lat - 45.46).abs() < 0.001 && (lon - 9.19).abs() < 0.001);
        globe.magnify(0.001);
        assert_eq!(globe.zoom, 1.);
    }
}

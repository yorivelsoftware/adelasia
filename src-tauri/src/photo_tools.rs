use crate::locale::tr;
use crate::store::Result;
use cpui::{Bitmap, Ui};
use image::{DynamicImage, ImageFormat, RgbaImage};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::mpsc,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Adjust {
    Enhance,
    Document,
    Denoise,
    Repair,
    Tint,
}

const ADJUSTMENTS: &[(Adjust, &str)] = &[
    (Adjust::Enhance, "Migliora contrasto"),
    (Adjust::Document, "Leggibilità documento"),
    (Adjust::Denoise, "Riduci rumore"),
    (Adjust::Repair, "Attenua graffi sottili"),
    (Adjust::Tint, "Viraggio a colori"),
];

pub struct Photos {
    mode: Adjust,
    strength: f32,
    original: Option<DynamicImage>,
    label: String,
    before: Option<Bitmap>,
    after: Option<Bitmap>,
    notice: String,
    ai: Option<DynamicImage>,
    pending: Option<mpsc::Receiver<std::result::Result<DynamicImage, String>>>,
    wake: Option<cpui::Waker>,
    ddcolor: Option<PathBuf>,
}

impl Default for Photos {
    fn default() -> Self {
        Self {
            mode: Adjust::Enhance,
            strength: 0.65,
            original: None,
            label: String::new(),
            before: None,
            after: None,
            notice: String::new(),
            ai: None,
            pending: None,
            wake: None,
            ddcolor: bundled_model(),
        }
    }
}

impl Photos {
    pub fn load(&mut self, image: DynamicImage, label: String) {
        let preview = image.thumbnail(650, 540).into_rgba8();
        self.before = Bitmap::from_rgba(preview.width(), preview.height(), preview.into_raw());
        self.original = Some(image);
        self.ai = None;
        self.pending = None;
        self.label = label;
        self.notice.clear();
        self.update();
    }

    fn update(&mut self) {
        if let Some(image) = &self.original {
            let result = adjust(
                image.thumbnail(650, 540).into_rgba8(),
                self.mode,
                self.strength,
            );
            self.after = Bitmap::from_rgba(result.width(), result.height(), result.into_raw());
        }
    }

    pub fn run_model(&mut self, model: &Path) -> Result<()> {
        if self.pending.is_some() {
            return Err("Un modello è già in esecuzione.".into());
        }
        let original = self
            .original
            .as_ref()
            .ok_or("Apri prima un’immagine.")?
            .clone();
        if !model
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "mlmodel" | "mlpackage" | "mlmodelc"
                )
            })
        {
            return Err("Scegli un file .mlmodel o una cartella .mlpackage / .mlmodelc.".into());
        }
        let (send, receive) = mpsc::channel();
        let wake = self.wake.clone();
        let model = model.to_owned();
        self.pending = Some(receive);
        self.notice = "Elaborazione Core ML sul Mac…".into();
        std::thread::spawn(move || {
            let process = || -> Result<DynamicImage> {
                let folder = tempfile::tempdir()?;
                let input = folder.path().join("input.png");
                let output = folder.path().join("output.png");
                original.save_with_format(&input, ImageFormat::Png)?;
                crate::macos_platform::apply_photo_model(&model, &input, &output)?;
                Ok(image::open(output)?)
            };
            let _ = send.send(process().map_err(|error| error.to_string()));
            if let Some(wake) = wake {
                wake.wake();
            }
        });
        Ok(())
    }

    fn poll(&mut self) {
        let Some(pending) = &self.pending else {
            return;
        };
        let result = match pending.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("Elaborazione Core ML interrotta.".into()),
        };
        self.pending = None;
        match result {
            Ok(image) => {
                let preview = image.thumbnail(650, 540).into_rgba8();
                self.after =
                    Bitmap::from_rgba(preview.width(), preview.height(), preview.into_raw());
                self.ai = Some(image);
                self.notice = "Risultato Core ML disponibile.".into();
            }
            Err(error) => self.notice = error,
        }
    }

    pub fn ui(&mut self, ui: &mut Ui<'_>) -> (bool, bool, Option<bool>) {
        self.wake = Some(ui.waker());
        self.poll();
        let mut open = false;
        let mut save = false;
        let mut model = None;
        ui.row().w_fill().gap(8).children(|ui| {
            open = ui
                .button(tr("Apri immagine"))
                .icon(cpui::IconName::FolderOpen)
                .clicked();
            if self.original.is_some() {
                let changed = ui
                    .select(&mut self.mode, &crate::locale::options(ADJUSTMENTS))
                    .w(178)
                    .changed();
                let strength = ui.slider(&mut self.strength, 0. ..=1.).w(90).changed();
                if changed || strength {
                    self.ai = None;
                    self.update();
                }
                ui.spacer();
                if let Some(model) = self.ddcolor.clone() {
                    if ui
                        .button(tr("Colora con DDColor"))
                        .small()
                        .disabled(self.pending.is_some())
                        .clicked()
                    {
                        if let Err(error) = self.run_model(&model) {
                            self.notice = error.to_string();
                        }
                    }
                }
                let trigger = ui
                    .button(tr("Modello Core ML"))
                    .small()
                    .disabled(self.pending.is_some())
                    .response();
                model = ui
                    .dropdown_menu(&trigger)
                    .children(|ui| {
                        if ui.menu_item(tr("Apri modello .mlmodel")).clicked() {
                            return Some(false);
                        }
                        ui.menu_item(tr("Apri cartella .mlpackage / .mlmodelc"))
                            .clicked()
                            .then_some(true)
                    })
                    .flatten();
                save = ui.button(tr("Salva copia PNG")).primary().clicked();
            }
        });
        if let (Some(before), Some(after)) = (&self.before, &self.after) {
            ui.text(&self.label).font_semibold();
            ui.row().fill().gap(12).children(|ui| {
                for (name, image) in [("Originale", before), ("Anteprima", after)] {
                    ui.column().fill().gap(6).children(|ui| {
                        ui.text(tr(name)).muted();
                        ui.image(image).size(cpui::Sizing::FILL, cpui::Sizing::FILL);
                    });
                }
            });
        }
        if !self.notice.is_empty() {
            ui.text(tr(&self.notice)).w_fill();
        }
        (open, save, model)
    }

    pub fn bytes(&self) -> Result<Vec<u8>> {
        let input = self.original.as_ref().ok_or("Apri prima un’immagine.")?;
        let mut output = Cursor::new(Vec::new());
        if let Some(result) = &self.ai {
            result.write_to(&mut output, ImageFormat::Png)?;
        } else {
            DynamicImage::ImageRgba8(adjust(input.to_rgba8(), self.mode, self.strength))
                .write_to(&mut output, ImageFormat::Png)?;
        }
        Ok(output.into_inner())
    }
}

fn bundled_model() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let model = executable
        .parent()?
        .parent()?
        .join("Resources/Models/DDColor_Tiny.mlpackage");
    model.is_dir().then_some(model)
}

fn luminance(rgb: &[u8]) -> u8 {
    ((u32::from(rgb[0]) * 54 + u32::from(rgb[1]) * 183 + u32::from(rgb[2]) * 19) / 256) as u8
}

fn adjust(source: RgbaImage, mode: Adjust, amount: f32) -> RgbaImage {
    let (width, height) = source.dimensions();
    let mut histogram = [0u64; 256];
    for pixel in source.pixels() {
        histogram[usize::from(luminance(&pixel.0))] += 1;
    }
    let count = u64::from(width) * u64::from(height);
    let cutoff = |reverse: bool| {
        let mut total = 0;
        for offset in 0..256 {
            let index = if reverse { 255 - offset } else { offset };
            total += histogram[index];
            if total > count / 100 {
                return index as f32;
            }
        }
        if reverse {
            255.
        } else {
            0.
        }
    };
    let (low, high) = (cutoff(false), cutoff(true));
    let median = |x: u32, y: u32, channel: usize| {
        let mut values = [0; 9];
        let mut index = 0;
        for yy in y.saturating_sub(1)..=(y + 1).min(height - 1) {
            for xx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                values[index] = source.get_pixel(xx, yy).0[channel];
                index += 1;
            }
        }
        values[..index].sort_unstable();
        values[index / 2]
    };
    RgbaImage::from_fn(width, height, |x, y| {
        let mut output = *source.get_pixel(x, y);
        let original = output.0;
        let light = f32::from(luminance(&original));
        let stretched = if high > low {
            ((light - low) * 255. / (high - low)).clamp(0., 255.)
        } else {
            light
        };
        for channel in 0..3 {
            let value = f32::from(original[channel]);
            let result = match mode {
                Adjust::Enhance => value + stretched - light,
                Adjust::Document => (stretched * 1.32 - 24.).clamp(0., 255.),
                Adjust::Denoise => f32::from(median(x, y, channel)),
                Adjust::Repair => {
                    let replacement = f32::from(median(x, y, channel));
                    if (value - replacement).abs() >= 45. {
                        replacement
                    } else {
                        value
                    }
                }
                Adjust::Tint => {
                    stretched + (1. - (stretched / 127.5 - 1.).abs()) * [27., 8., -18.][channel]
                }
            };
            output.0[channel] = (value + amount * (result - value)).clamp(0., 255.).round() as u8;
        }
        output
    })
}

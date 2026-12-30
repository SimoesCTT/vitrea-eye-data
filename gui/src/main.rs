use eframe::egui;

#[derive(Default)]
struct Eye {
    path: String,
    dicom: Option<vitrea_core::Dicom>,
    tex: Option<egui::TextureHandle>,
    thick_tex: Option<egui::TextureHandle>,
    meta: String,
}
impl Eye {
    fn load(&mut self, ctx: &egui::Context, data: &[u8], frame: usize) -> Result<(), String> {
        let d = vitrea_core::parse(data).map_err(|e| e.to_string())?;
        self.meta = format!(
            "{} {} {}x{} {}-bit frames={}\n{}\n{}",
            vitrea_core::laterality_label(&d),
            d.modality(),
            d.cols(),
            d.rows(),
            d.bits(),
            d.frames().max(1),
            d.transfer_syntax_name(),
            d.text(0x0008, 0x103E)
        );
        if let Ok((_, w, h, img)) = d.thickness_map() {
            if d.frames() > 1 {
                self.thick_tex = Some(ctx.load_texture(
                    "thickness",
                    egui::ColorImage::from_gray([w, h], &img),
                    egui::TextureOptions::NEAREST,
                ));
            }
        }
        self.dicom = Some(d);
        self.show_frame(ctx, frame);
        Ok(())
    }
    fn show_frame(&mut self, ctx: &egui::Context, frame: usize) {
        if let Some(d) = &self.dicom {
            let idx = frame.min(d.frames().max(1) - 1);
            if let Ok(f) = d.frame8_at(idx) {
                let img = if d.samples() >= 3 {
                    egui::ColorImage::from_rgb([d.cols(), d.rows()], &f)
                } else {
                    egui::ColorImage::from_gray([d.cols(), d.rows()], &f)
                };
                self.tex = Some(ctx.load_texture("eye", img, egui::TextureOptions::LINEAR));
            }
        }
    }
    fn frames(&self) -> usize {
        self.dicom.as_ref().map(|d| d.frames().max(1)).unwrap_or(1)
    }
}

struct App {
    od: Eye,
    os: Eye,
    frame: usize,
    sync: bool,
    show_thickness: bool,
    status: String,
}
impl Default for App {
    fn default() -> Self {
        Self {
            od: Eye::default(),
            os: Eye::default(),
            frame: 0,
            sync: true,
            show_thickness: true,
            status: "Open DICOM OCT/fundus (uncompressed, JPEG or RLE), or load synthetic OD/OS volumes. No diagnosis.".into(),
        }
    }
}
impl App {
    fn max_frames(&self) -> usize {
        self.od.frames().max(self.os.frames())
    }
    fn refresh(&mut self, ctx: &egui::Context) {
        // Synced OD/OS: one B-scan index drives both eyes.
        self.od.show_frame(ctx, self.frame);
        self.os.show_frame(ctx, self.frame);
    }
    fn eye_ui(&mut self, ui: &mut egui::Ui, title: &str, is_od: bool) {
        let eye = if is_od { &mut self.od } else { &mut self.os };
        ui.vertical(|ui| {
            ui.heading(title);
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut eye.path);
                if ui.button("Open").clicked() {
                    match std::fs::read(&eye.path) {
                        Ok(data) => {
                            let ctx = ui.ctx().clone();
                            let frame = self.frame;
                            match eye.load(&ctx, &data, frame) {
                                Ok(()) => self.status = format!("Loaded {title}."),
                                Err(e) => self.status = format!("Error: {e}"),
                            }
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            });
            ui.label(&eye.meta);
            if let Some(t) = &eye.tex {
                let s = t.size_vec2();
                let sc = (ui.available_width() / s.x).min(1.5);
                ui.image((t.id(), egui::vec2(s.x * sc, s.y * sc)));
            }
            if self.show_thickness {
                if let Some(t) = &eye.thick_tex {
                    ui.label("Signal-band thickness map (estimate, not segmentation)");
                    let s = t.size_vec2();
                    let sc = (ui.available_width() / s.x).min(2.0);
                    ui.image((t.id(), egui::vec2(s.x * sc, (s.y * sc).max(24.0))));
                }
            }
        });
    }
}
impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        ui.heading("Vitrea — eye-data viewer/converter");
        ui.label("Vendor-neutral DICOM OCT/fundus. Uncompressed / JPEG / RLE. Offline. No diagnosis.");
        ui.horizontal(|ui| {
            if ui.button("Synthetic OD+OS volumes").clicked() {
                let ctx = ui.ctx().clone();
                let od = vitrea_core::synthetic_oct_volume(25, 256, 512, "R");
                let os = vitrea_core::synthetic_oct_volume(25, 256, 512, "L");
                let _ = self.od.load(&ctx, &od, self.frame);
                let _ = self.os.load(&ctx, &os, self.frame);
                self.status = "Synthetic OD/OS volumes loaded (no patient data).".into();
            }
            ui.checkbox(&mut self.sync, "Sync OD/OS B-scan");
            ui.checkbox(&mut self.show_thickness, "Thickness map");
            if ui.button("Export PNG (OD frame)").clicked() {
                if let Some(d) = &self.od.dicom {
                    if let Ok(f) = d.frame8_at(self.frame) {
                        let _ = std::fs::write(
                            "vitrea-export.png",
                            vitrea_core::png_gray(d.cols(), d.rows(), &f, d.samples()),
                        );
                        self.status = "Wrote vitrea-export.png".into();
                    }
                }
            }
            if ui.button("Anonymise OD").clicked() {
                if let Some(d) = &self.od.dicom {
                    let _ = std::fs::write("vitrea-anon.dcm", vitrea_core::anonymise(d));
                    self.status = "Wrote vitrea-anon.dcm (PHI removed, decoded uncompressed)".into();
                }
            }
        });
        let maxf = self.max_frames();
        if maxf > 1 {
            let mut frame = self.frame as i32;
            let resp = ui.add(
                egui::Slider::new(&mut frame, 0..=(maxf - 1) as i32)
                    .text(format!("B-scan {} / {}", self.frame + 1, maxf)),
            );
            if resp.changed() {
                self.frame = frame.max(0) as usize;
                if self.sync {
                    let ctx = ui.ctx().clone();
                    self.refresh(&ctx);
                } else {
                    let ctx = ui.ctx().clone();
                    self.od.show_frame(&ctx, self.frame);
                }
            }
        }
        ui.label(&self.status);
        ui.columns(2, |cols| {
            self.eye_ui(&mut cols[0], "OD (right)", true);
            self.eye_ui(&mut cols[1], "OS (left)", false);
        });
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "Vitrea",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::<App>::default())),
    )
}

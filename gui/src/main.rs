use eframe::egui;
struct App { path:String, status:String, meta:String, tex:Option<egui::TextureHandle>, dicom:Option<vitrea_core::Dicom> }
impl Default for App { fn default()->Self { Self{ path:String::new(), status:"Open a DICOM OCT/fundus file, or load synthetic demo. No diagnosis.".into(), meta:String::new(), tex:None, dicom:None } } }
impl App {
 fn load_bytes(&mut self, ctx:&egui::Context, data:&[u8]) {
  match vitrea_core::parse(data) {
   Ok(d) => {
    self.meta = format!("{} {}x{} {}-bit frames={}\n{}\n{}", d.modality(), d.cols(), d.rows(), d.bits(), d.frames(), d.text(0x0008,0x0070), d.text(0x0008,0x103E));
    if let Ok(f)=d.frame8() {
     let img = if d.samples()>=3 { egui::ColorImage::from_rgb([d.cols(),d.rows()],&f) } else { egui::ColorImage::from_gray([d.cols(),d.rows()],&f) };
     self.tex = Some(ctx.load_texture("eye", img, egui::TextureOptions::LINEAR));
    }
    self.status="Loaded.".into(); self.dicom=Some(d);
   }
   Err(e) => self.status=format!("Error: {e}"),
  }
 }
}
impl eframe::App for App {
 fn ui(&mut self, ui:&mut egui::Ui, _f:&mut eframe::Frame) {
  ui.heading("Vitrea - eye-data viewer/converter");
  ui.label("Vendor-neutral DICOM OCT/fundus. Offline. No diagnosis.");
  let mut open=false; let mut demo=false;
  ui.horizontal(|ui| {
   ui.label("DICOM path:"); ui.text_edit_singleline(&mut self.path);
   if ui.button("Open").clicked() { open=true; }
   if ui.button("Synthetic demo").clicked() { demo=true; }
  });
  if open { match std::fs::read(&self.path) { Ok(d)=>{let ctx=ui.ctx().clone(); self.load_bytes(&ctx,&d);} Err(e)=>self.status=e.to_string() } }
  if demo { let d=vitrea_core::synthetic_oct(256,512); let ctx=ui.ctx().clone(); self.load_bytes(&ctx,&d); }
  let (mut png,mut anon,mut json)=(false,false,false);
  ui.horizontal(|ui| {
   if ui.button("Export PNG").clicked() { png=true; }
   if ui.button("Anonymise + save DICOM").clicked() { anon=true; }
   if ui.button("Export metadata JSON").clicked() { json=true; }
  });
  if let Some(d)=&self.dicom {
   if png { if let Ok(f)=d.frame8() { let _=std::fs::write("vitrea-export.png", vitrea_core::png_gray(d.cols(),d.rows(),&f,d.samples())); self.status="Wrote vitrea-export.png".into(); } }
   if anon { let _=std::fs::write("vitrea-anon.dcm", vitrea_core::anonymise(d)); self.status="Wrote vitrea-anon.dcm (PHI removed)".into(); }
   if json { let _=std::fs::write("vitrea-metadata.json", d.metadata_json()); self.status="Wrote vitrea-metadata.json".into(); }
  }
  ui.label(&self.status); ui.label(&self.meta);
  if let Some(t)=&self.tex { let s=t.size_vec2(); let sc=(ui.available_width()/s.x).min(1.5); ui.image((t.id(), egui::vec2(s.x*sc,s.y*sc))); }
 }
}
fn main()->eframe::Result { eframe::run_native("Vitrea", eframe::NativeOptions::default(), Box::new(|_|Ok(Box::<App>::default()))) }

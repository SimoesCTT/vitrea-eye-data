
use std::process::ExitCode;
fn load(p:&str)->Result<vitrea_core::Dicom,String>{let d=std::fs::read(p).map_err(|e|e.to_string())?;vitrea_core::parse(&d).map_err(|e|e.to_string())}
fn main()->ExitCode{
 let a:Vec<String>=std::env::args().collect();
 let cmd=a.get(1).map(|s|s.as_str()).unwrap_or("help");
 let r:Result<(),String>=(||{match cmd{
  "info"=>{let d=load(a.get(2).ok_or("usage: vitrea info file.dcm")?)?;
    println!("Modality: {}  {}x{}  {}-bit  samples={} frames={}",d.modality(),d.cols(),d.rows(),d.bits(),d.samples(),d.frames());
    println!("Manufacturer: {}  Laterality: {}",d.text(0x0008,0x0070),d.text(0x0020,0x0062));
    println!("Series: {}",d.text(0x0008,0x103E));
    for (k,v) in d.stats().map_err(|e|e.to_string())?{println!("{k}: {v:.2}");}}
  "metadata"=>{let d=load(a.get(2).ok_or("usage")?)?;
    if a.iter().any(|x|x=="--csv"){print!("{}",d.metadata_csv());}else{print!("{}",d.metadata_json());}}
  "export-png"=>{let d=load(a.get(2).ok_or("usage: vitrea export-png in.dcm out.png")?)?;
    let f=d.frame8().map_err(|e|e.to_string())?;
    std::fs::write(a.get(3).ok_or("out.png")?,vitrea_core::png_gray(d.cols(),d.rows(),&f,d.samples())).map_err(|e|e.to_string())?;
    println!("wrote {}",a[3]);}
  "anonymise"|"anonymize"=>{let d=load(a.get(2).ok_or("usage: vitrea anonymise in.dcm out.dcm")?)?;
    std::fs::write(a.get(3).ok_or("out.dcm")?,vitrea_core::anonymise(&d)).map_err(|e|e.to_string())?;
    println!("wrote anonymised {}",a[3]);}
  "batch"=>{ // vitrea batch <dir> <outdir>: png+json+anon per .dcm
    let (dir,out)=(a.get(2).ok_or("dir")?,a.get(3).ok_or("outdir")?);
    std::fs::create_dir_all(out).map_err(|e|e.to_string())?;let mut n=0;
    for e in std::fs::read_dir(dir).map_err(|e|e.to_string())?{let e=e.map_err(|e|e.to_string())?;let p=e.path();
      if p.extension().map(|x|x.to_ascii_lowercase()=="dcm").unwrap_or(false){
        let d=load(p.to_str().unwrap())?;let stem=p.file_stem().unwrap().to_string_lossy();
        let f=d.frame8().map_err(|e|e.to_string())?;
        std::fs::write(format!("{out}/{stem}.png"),vitrea_core::png_gray(d.cols(),d.rows(),&f,d.samples())).map_err(|e|e.to_string())?;
        std::fs::write(format!("{out}/{stem}.json"),d.metadata_json()).map_err(|e|e.to_string())?;
        std::fs::write(format!("{out}/{stem}_anon.dcm"),vitrea_core::anonymise(&d)).map_err(|e|e.to_string())?;
        n+=1;}}
    println!("converted {n} files");}
  "demo"=>{let out=a.get(2).map(|s|s.as_str()).unwrap_or("synthetic-oct.dcm");
    std::fs::write(out,vitrea_core::synthetic_oct(256,512)).map_err(|e|e.to_string())?;
    println!("wrote synthetic OCT (no patient data) {out}");}
  "validate"=>{let d=load(a.last().ok_or("usage")?)?;
    let v=vitrea_core::validate(&d,a.iter().any(|x|x=="--strict"));
    println!("SOP: {} ({})",d.text(0x0008,0x0016),vitrea_core::sop_class_name(&d.text(0x0008,0x0016)).unwrap_or("unknown"));
    println!("Laterality: {}",vitrea_core::laterality_label(&d));
    for e in &v.errors{println!("ERROR: {e}");} for w in &v.warnings{println!("WARN: {w}");}
    if v.errors.is_empty(){println!("valid");}else{return Err("validation failed".into());}}
  "pair"|"longitudinal"=>{let dir=a.get(2).ok_or("dir")?;let mut ds=vec![];let mut names=vec![];
    for e in std::fs::read_dir(dir).map_err(|e|e.to_string())?{let p=e.map_err(|e|e.to_string())?.path();
      if p.extension().map(|x|x.to_ascii_lowercase()=="dcm").unwrap_or(false){ds.push(load(p.to_str().unwrap())?);names.push(p.file_name().unwrap().to_string_lossy().to_string());}}
    if cmd=="pair"{let(r,l,u)=vitrea_core::pair_od_os(&ds);
      println!("OD: {:?}",r.iter().map(|&i|&names[i]).collect::<Vec<_>>());
      println!("OS: {:?}",l.iter().map(|&i|&names[i]).collect::<Vec<_>>());
      println!("unknown laterality: {:?}",u.iter().map(|&i|&names[i]).collect::<Vec<_>>());}
    else{for i in vitrea_core::longitudinal_order(&ds){println!("{} {} {}",ds[i].text(0x0008,0x0020),vitrea_core::laterality_label(&ds[i]),names[i]);}}}
  "export-bundle"=>{let d=load(a.get(2).ok_or("in.dcm")?)?;let out=a.get(3).ok_or("outdir")?;
    std::fs::create_dir_all(out).map_err(|e|e.to_string())?;
    let f=d.frame8().map_err(|e|e.to_string())?;
    std::fs::write(format!("{out}/image.png"),vitrea_core::png_gray(d.cols(),d.rows(),&f,d.samples())).map_err(|e|e.to_string())?;
    std::fs::write(format!("{out}/metadata.json"),d.metadata_json()).map_err(|e|e.to_string())?;
    std::fs::write(format!("{out}/metadata.csv"),d.metadata_csv()).map_err(|e|e.to_string())?;
    std::fs::write(format!("{out}/anonymised.dcm"),vitrea_core::anonymise(&d)).map_err(|e|e.to_string())?;
    std::fs::write(format!("{out}/annotations.json"),vitrea_core::annotations_json(&[],vitrea_core::spacing_mm(&d))).map_err(|e|e.to_string())?;
    std::fs::write(format!("{out}/README.txt"),format!("Anti-lock-in export bundle (PNG+JSON+CSV+anonymised DICOM).\n{}\n",vitrea_core::REGULATORY_NOTICE)).map_err(|e|e.to_string())?;
    println!("wrote bundle {out}");}
  "version"|"--version"=>println!("Vitrea 1.1.0 - vendor-neutral ophthalmic DICOM viewer/converter. No diagnosis."),
  _=>println!("Vitrea 1.1.0\n  vitrea validate [--strict] file.dcm\n  vitrea pair dir\n  vitrea longitudinal dir\n  vitrea export-bundle in.dcm outdir\n  vitrea info file.dcm\n  vitrea metadata file.dcm [--csv]\n  vitrea export-png in.dcm out.png\n  vitrea anonymise in.dcm out.dcm\n  vitrea batch dir outdir\n  vitrea demo [out.dcm]"),
 }Ok(())})();
 match r{Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("error: {e}");ExitCode::FAILURE}}
}

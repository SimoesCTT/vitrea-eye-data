//! Vitrea core: vendor-neutral ophthalmic DICOM viewer/converter.
//! No diagnosis. Viewing, metadata, anonymisation and export only.
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct Element { pub group: u16, pub elem: u16, pub vr: String, pub value: Vec<u8> }
impl Element {
    pub fn tag(&self) -> (u16,u16) { (self.group,self.elem) }
    pub fn text(&self) -> String { String::from_utf8_lossy(&self.value).trim_end_matches(['\0',' ']).trim().to_string() }
    pub fn u16v(&self) -> Option<u16> { self.value.get(0..2).map(|b| u16::from_le_bytes([b[0],b[1]])) }
}
#[derive(Debug, Clone)]
pub struct Dicom { pub elements: Vec<Element>, pub transfer_syntax: String }
#[derive(Debug)]
pub struct Error(pub String);
impl fmt::Display for Error { fn fmt(&self,f:&mut fmt::Formatter)->fmt::Result{write!(f,"{}",self.0)} }
impl std::error::Error for Error {}
fn err<T>(s:&str)->Result<T,Error>{Err(Error(s.into()))}

pub fn tag_name(g:u16,e:u16)->&'static str{match(g,e){
(0x0008,0x0016)=>"SOPClassUID",(0x0008,0x0018)=>"SOPInstanceUID",(0x0008,0x0020)=>"StudyDate",
(0x0008,0x0030)=>"StudyTime",(0x0008,0x0050)=>"AccessionNumber",(0x0008,0x0060)=>"Modality",
(0x0008,0x0070)=>"Manufacturer",(0x0008,0x0080)=>"InstitutionName",(0x0008,0x0090)=>"ReferringPhysicianName",
(0x0008,0x1030)=>"StudyDescription",(0x0008,0x103E)=>"SeriesDescription",
(0x0010,0x0010)=>"PatientName",(0x0010,0x0020)=>"PatientID",(0x0010,0x0030)=>"PatientBirthDate",
(0x0010,0x0040)=>"PatientSex",(0x0010,0x1010)=>"PatientAge",
(0x0018,0x1150)=>"ExposureTime",(0x0020,0x000D)=>"StudyInstanceUID",(0x0020,0x000E)=>"SeriesInstanceUID",
(0x0020,0x0010)=>"StudyID",(0x0020,0x0011)=>"SeriesNumber",(0x0020,0x0013)=>"InstanceNumber",
(0x0020,0x0062)=>"ImageLaterality",(0x0028,0x0002)=>"SamplesPerPixel",(0x0028,0x0004)=>"PhotometricInterpretation",
(0x0028,0x0008)=>"NumberOfFrames",(0x0028,0x0010)=>"Rows",(0x0028,0x0011)=>"Columns",
(0x0028,0x0030)=>"PixelSpacing",(0x0028,0x0100)=>"BitsAllocated",(0x0028,0x0101)=>"BitsStored",
(0x0028,0x0103)=>"PixelRepresentation",(0x0028,0x1050)=>"WindowCenter",(0x0028,0x1051)=>"WindowWidth",
(0x7FE0,0x0010)=>"PixelData",_=>""}}

const LONG_VRS:[&str;10]=["OB","OW","OF","SQ","UC","UR","UT","UN","OD","OL"];
fn parse_elements(data:&[u8], mut pos:usize, end:usize, explicit:bool, out:&mut Vec<Element>)->Result<usize,Error>{
 while pos+8<=end {
  let g=u16::from_le_bytes([data[pos],data[pos+1]]);
  let e=u16::from_le_bytes([data[pos+2],data[pos+3]]);
  if g==0xFFFE { // item/delimitation: skip header+length
    if pos+8>end {break;}
    let len=u32::from_le_bytes([data[pos+4],data[pos+5],data[pos+6],data[pos+7]]) as usize;
    pos+=8; if len!=0xFFFFFFFF { pos=pos.saturating_add(len).min(end); } continue;
  }
  let (vr, vlen, hdr) = if explicit {
    if pos+8>end {break;}
    let vr=String::from_utf8_lossy(&data[pos+4..pos+6]).to_string();
    if LONG_VRS.contains(&vr.as_str()) {
      if pos+12>end {break;}
      (vr, u32::from_le_bytes([data[pos+8],data[pos+9],data[pos+10],data[pos+11]]) as usize, 12)
    } else { (vr, u16::from_le_bytes([data[pos+6],data[pos+7]]) as usize, 8) }
  } else {
    if pos+8>end {break;}
    ("UN".to_string(), u32::from_le_bytes([data[pos+4],data[pos+5],data[pos+6],data[pos+7]]) as usize, 8)
  };
  let vstart=pos+hdr;
  if vlen==0xFFFFFFFF { // undefined length sequence / encapsulated pixel data: scan to delimitation
    if (g,e)==(0x7FE0,0x0010) { return err("encapsulated/compressed PixelData not supported in v1 (uncompressed only)"); }
    // find sequence delimitation (FFFE,E0DD)
    let mut p=vstart; let mut found=None;
    while p+8<=end { if data[p..p+4]==[0xFE,0xFF,0xDD,0xE0] { found=Some(p); break; } p+=1; }
    let p=found.ok_or_else(||Error("unterminated sequence".into()))?;
    pos=p+8; continue;
  }
  if vstart+vlen>end { return err("truncated DICOM element"); }
  if vr!="SQ" { out.push(Element{group:g,elem:e,vr,value:data[vstart..vstart+vlen].to_vec()}); }
  else { // parse sequence items' elements flattened (read-only view)
    let _=parse_elements(data,vstart,vstart+vlen,explicit,out);
  }
  pos=vstart+vlen;
 }
 Ok(pos)
}

pub fn parse(data:&[u8])->Result<Dicom,Error>{
 if data.len()<132 || &data[128..132]!=b"DICM" { return err("not a DICOM Part 10 file (missing DICM)"); }
 let mut meta=Vec::new();
 let after_meta=parse_elements(data,132,data.len(),true,&mut meta)?;
 let _=after_meta;
 // meta group length tells dataset start; find (0002,0000)
 let mut ds_start=132usize;
 for el in &meta { if el.tag()==(0x0002,0x0000) {
   let gl=u32::from_le_bytes([el.value[0],el.value[1],el.value[2],el.value[3]]) as usize;
   // element itself is 12 bytes (explicit UL)
   ds_start=132+12+gl; } }
 let ts=meta.iter().find(|e|e.tag()==(0x0002,0x0010)).map(|e|e.text()).unwrap_or_default();
 let explicit = ts!="1.2.840.10008.1.2"; // implicit VR LE
 if ts=="1.2.840.10008.1.2.2" { return err("Explicit VR Big Endian not supported"); }
 let mut elements=meta;
 parse_elements(data,ds_start,data.len(),explicit,&mut elements)?;
 Ok(Dicom{elements,transfer_syntax:ts})
}
impl Dicom {
 pub fn get(&self,g:u16,e:u16)->Option<&Element>{self.elements.iter().find(|x|x.tag()==(g,e))}
 pub fn text(&self,g:u16,e:u16)->String{self.get(g,e).map(|x|x.text()).unwrap_or_default()}
 pub fn rows(&self)->usize{self.get(0x0028,0x0010).and_then(|x|x.u16v()).unwrap_or(0) as usize}
 pub fn cols(&self)->usize{self.get(0x0028,0x0011).and_then(|x|x.u16v()).unwrap_or(0) as usize}
 pub fn bits(&self)->usize{self.get(0x0028,0x0100).and_then(|x|x.u16v()).unwrap_or(8) as usize}
 pub fn samples(&self)->usize{self.get(0x0028,0x0002).and_then(|x|x.u16v()).unwrap_or(1) as usize}
 pub fn frames(&self)->usize{self.text(0x0028,0x0008).parse().unwrap_or(1)}
 pub fn modality(&self)->String{let m=self.text(0x0008,0x0060); if m.is_empty(){"unknown".into()}else{m}}
 /// 8-bit grayscale/RGB pixels of frame 0, windowed for 16-bit.
 pub fn frame8(&self)->Result<Vec<u8>,Error>{
  let px=self.get(0x7FE0,0x0010).ok_or_else(||Error("no PixelData".into()))?;
  let (r,c,s,b)=(self.rows(),self.cols(),self.samples(),self.bits());
  if r==0||c==0 {return err("missing Rows/Columns");}
  let n=r*c*s;
  if b==8 { if px.value.len()<n {return err("PixelData too short");} return Ok(px.value[..n].to_vec()); }
  if b==16 {
    if px.value.len()<n*2 {return err("PixelData too short");}
    let vals:Vec<i32>=(0..n).map(|i|u16::from_le_bytes([px.value[2*i],px.value[2*i+1]]) as i32).collect();
    let (mut lo,mut hi)=(*vals.iter().min().unwrap_or(&0),*vals.iter().max().unwrap_or(&255));
    if let (Ok(wc),Ok(ww))=(self.text(0x0028,0x1050).parse::<f64>(),self.text(0x0028,0x1051).parse::<f64>()) {
      if ww>1.0 { lo=(wc-ww/2.0) as i32; hi=(wc+ww/2.0) as i32; } }
    if hi<=lo {hi=lo+1;}
    let mono=self.text(0x0028,0x0004).contains("MONOCHROME1");
    return Ok(vals.iter().map(|v|{let mut x=((v-lo)*255/(hi-lo)).clamp(0,255) as u8; if mono{x=255-x;} x}).collect());
  }
  err("only 8/16-bit uncompressed PixelData supported")
 }
 pub fn stats(&self)->Result<BTreeMap<String,f64>,Error>{
  let f=self.frame8()?; let n=f.len() as f64;
  let mean=f.iter().map(|&x|x as f64).sum::<f64>()/n;
  let var=f.iter().map(|&x|(x as f64-mean).powi(2)).sum::<f64>()/n;
  let mut m=BTreeMap::new();
  m.insert("mean".into(),mean); m.insert("stddev".into(),var.sqrt());
  m.insert("min".into(),*f.iter().min().unwrap_or(&0) as f64);
  m.insert("max".into(),*f.iter().max().unwrap_or(&0) as f64);
  Ok(m)
 }
 pub fn metadata_json(&self)->String{
  let mut s=String::from("{\n");
  let mut first=true;
  for el in &self.elements { if el.tag()==(0x7FE0,0x0010){continue;}
    if !first{s.push_str(",\n");} first=false;
    let name=tag_name(el.group,el.elem);
    let key=if name.is_empty(){format!("({:04X},{:04X})",el.group,el.elem)}else{name.to_string()};
    s.push_str(&format!("  {:?}: {:?}",key,el.text()));
  }
  s.push_str("\n}\n"); s
 }
 pub fn metadata_csv(&self)->String{
  let mut s=String::from("tag,name,vr,value\n");
  for el in &self.elements { if el.tag()==(0x7FE0,0x0010){continue;}
    s.push_str(&format!("\"({:04X},{:04X})\",{},{},\"{}\"\n",el.group,el.elem,tag_name(el.group,el.elem),el.vr,el.text().replace('"',"\"\"")));
  } s
 }
}

const PHI:[(u16,u16);14]=[(0x0010,0x0010),(0x0010,0x0020),(0x0010,0x0030),(0x0010,0x0040),(0x0010,0x1010),
(0x0008,0x0050),(0x0008,0x0080),(0x0008,0x0090),(0x0008,0x0020),(0x0008,0x0030),(0x0020,0x0010),
(0x0010,0x1000),(0x0010,0x1001),(0x0010,0x1040)];
fn write_el(out:&mut Vec<u8>,g:u16,e:u16,vr:&str,val:&[u8]){
 out.extend_from_slice(&g.to_le_bytes()); out.extend_from_slice(&e.to_le_bytes());
 out.extend_from_slice(vr.as_bytes());
 if LONG_VRS.contains(&vr){ out.extend_from_slice(&[0,0]); out.extend_from_slice(&(val.len() as u32).to_le_bytes()); }
 else { out.extend_from_slice(&(val.len() as u16).to_le_bytes()); }
 out.extend_from_slice(val);
}
/// Rewrite as Explicit VR LE DICOM with PHI removed/replaced. UIDs re-rooted by hash.
pub fn anonymise(d:&Dicom)->Vec<u8>{
 let mut meta=Vec::new();
 write_el(&mut meta,0x0002,0x0001,"OB",&[0,1]);
 write_el(&mut meta,0x0002,0x0002,"UI",pad_uid(&d.text(0x0008,0x0016)).as_bytes());
 write_el(&mut meta,0x0002,0x0003,"UI",pad_uid(&rehash_uid(&d.text(0x0008,0x0018))).as_bytes());
 write_el(&mut meta,0x0002,0x0010,"UI",b"1.2.840.10008.1.2.1\0");
 write_el(&mut meta,0x0002,0x0012,"UI",b"1.2.826.0.1.3680043.10.543\0");
 let mut out=vec![0u8;128]; out.extend_from_slice(b"DICM");
 write_el(&mut out,0x0002,0x0000,"UL",&(meta.len() as u32).to_le_bytes());
 out.extend_from_slice(&meta);
 for el in &d.elements {
  if el.group==0x0002 {continue;}
  if PHI.contains(&el.tag()) {
    match el.tag(){ (0x0010,0x0010)=>write_el(&mut out,0x0010,0x0010,"PN",b"ANONYMOUS"),
                    (0x0010,0x0020)=>write_el(&mut out,0x0010,0x0020,"LO",b"ANON0001"),
                    _=>{} }
    continue;
  }
  let vr=if el.vr=="UN" && el.tag()==(0x7FE0,0x0010) {"OW"} else if el.vr.len()==2 {&el.vr} else {"UN"};
  if vr=="UI" && el.tag()!=(0x0008,0x0016) { write_el(&mut out,el.group,el.elem,"UI",pad_uid(&rehash_uid(&el.text())).as_bytes()); }
  else { write_el(&mut out,el.group,el.elem,vr,&el.value); }
 }
 out
}
fn pad_uid(s:&str)->String{let mut s=s.trim_end_matches('\0').to_string(); if s.len()%2==1{s.push('\0');} s}
pub fn rehash_uid(s:&str)->String{
 let mut h1:u64=0xcbf29ce484222325; let mut h2:u64=0x84222325cbf29ce4;
 for b in s.bytes(){h1^=b as u64;h1=h1.wrapping_mul(0x100000001b3);h2^=(b as u64).rotate_left(17);h2=h2.wrapping_mul(0x100000001b3);}
 format!("1.2.826.0.1.3680043.10.543.{}.{}",h1%1000000000,h2%1000000000)
}
// PNG (stored zlib blocks, std only)
fn crc32(data:&[u8])->u32{let mut c=0xFFFFFFFFu32;for &b in data{c^=b as u32;for _ in 0..8{c=if c&1!=0{0xEDB88320^(c>>1)}else{c>>1};}}!c}
fn adler(data:&[u8])->u32{let(mut a,mut b)=(1u32,0u32);for &x in data{a=(a+x as u32)%65521;b=(b+a)%65521;}(b<<16)|a}
fn chunk(out:&mut Vec<u8>,typ:&[u8;4],data:&[u8]){
 out.extend_from_slice(&(data.len() as u32).to_be_bytes()); out.extend_from_slice(typ);
 out.extend_from_slice(data);
 let mut crc_in=typ.to_vec(); crc_in.extend_from_slice(data);
 out.extend_from_slice(&crc32(&crc_in).to_be_bytes());
}
pub fn png_gray(width:usize,height:usize,pixels:&[u8],samples:usize)->Vec<u8>{
 let mut raw=Vec::new();
 for y in 0..height{raw.push(0);raw.extend_from_slice(&pixels[y*width*samples..(y+1)*width*samples]);}
 let mut z=vec![0x78,0x01];
 let mut i=0; while i<raw.len(){let n=(raw.len()-i).min(65535);z.push(if i+n>=raw.len(){1}else{0});
  z.extend_from_slice(&(n as u16).to_le_bytes());z.extend_from_slice(&(!(n as u16)).to_le_bytes());
  z.extend_from_slice(&raw[i..i+n]);i+=n;}
 z.extend_from_slice(&adler(&raw).to_be_bytes());
 let mut out=b"\x89PNG\r\n\x1a\n".to_vec();
 let mut ihdr=Vec::new();ihdr.extend_from_slice(&(width as u32).to_be_bytes());
 ihdr.extend_from_slice(&(height as u32).to_be_bytes());
 ihdr.extend_from_slice(&[8,if samples>=3{2}else{0},0,0,0]);
 chunk(&mut out,b"IHDR",&ihdr); chunk(&mut out,b"IDAT",&z); chunk(&mut out,b"IEND",&[]);
 out
}
/// Synthetic OCT-like DICOM for demo/tests (no patient data).
pub fn synthetic_oct(rows:usize,cols:usize)->Vec<u8>{
 let mut px=vec![0u8;rows*cols*2];
 for y in 0..rows{for x in 0..cols{
  let layer=((y as f64-rows as f64*0.45-18.0*((x as f64/cols as f64)*6.28).sin()).abs());
  let v=if layer<3.0{60000}else if layer<14.0{32000}else if y>rows*3/4{9000}else{2500};
  let i=(y*cols+x)*2;px[i]=(v&0xff) as u8;px[i+1]=(v>>8) as u8;}}
 let mut meta=Vec::new();
 write_el(&mut meta,0x0002,0x0001,"OB",&[0,1]);
 write_el(&mut meta,0x0002,0x0002,"UI",b"1.2.840.10008.5.1.4.1.1.77.1.5.4\0"); // Ophthalmic Tomography
 write_el(&mut meta,0x0002,0x0003,"UI",b"1.2.826.0.1.3680043.10.543.1.1\0");
 write_el(&mut meta,0x0002,0x0010,"UI",b"1.2.840.10008.1.2.1\0");
 let mut out=vec![0u8;128];out.extend_from_slice(b"DICM");
 write_el(&mut out,0x0002,0x0000,"UL",&(meta.len() as u32).to_le_bytes());out.extend_from_slice(&meta);
 write_el(&mut out,0x0008,0x0016,"UI",b"1.2.840.10008.5.1.4.1.1.77.1.5.4\0");
 write_el(&mut out,0x0008,0x0018,"UI",b"1.2.826.0.1.3680043.10.543.1.1\0");
 write_el(&mut out,0x0008,0x0060,"CS",b"OPT ");
 write_el(&mut out,0x0008,0x0070,"LO",b"SyntheticDemo");
 write_el(&mut out,0x0008,0x103E,"LO",b"Synthetic OCT B-scan (no patient)");
 write_el(&mut out,0x0010,0x0010,"PN",b"DEMO^PATIENT");
 write_el(&mut out,0x0010,0x0020,"LO",b"DEMO001");
 write_el(&mut out,0x0020,0x0062,"CS",b"R ");
 write_el(&mut out,0x0028,0x0002,"US",&1u16.to_le_bytes());
 write_el(&mut out,0x0028,0x0004,"CS",b"MONOCHROME2 ");
 write_el(&mut out,0x0028,0x0010,"US",&(rows as u16).to_le_bytes());
 write_el(&mut out,0x0028,0x0011,"US",&(cols as u16).to_le_bytes());
 write_el(&mut out,0x0028,0x0100,"US",&16u16.to_le_bytes());
 write_el(&mut out,0x0028,0x0101,"US",&16u16.to_le_bytes());
 write_el(&mut out,0x0028,0x0103,"US",&0u16.to_le_bytes());
 write_el(&mut out,0x7FE0,0x0010,"OW",&px);
 out
}

// ---- Grok-advice hardening v1.1 ----
pub fn sop_class_name(uid:&str)->Option<&'static str>{match uid.trim_end_matches('\0'){
 "1.2.840.10008.5.1.4.1.1.77.1.5.1"=>Some("Ophthalmic Photography 8-bit"),
 "1.2.840.10008.5.1.4.1.1.77.1.5.2"=>Some("Ophthalmic Photography 16-bit"),
 "1.2.840.10008.5.1.4.1.1.77.1.5.4"=>Some("Ophthalmic Tomography (OCT)"),
 "1.2.840.10008.5.1.4.1.1.77.1.5.5"=>Some("Ophthalmic Visual Field"),
 "1.2.840.10008.5.1.4.1.1.78.7"=>Some("Ophthalmic Axial Measurements (biometry)"),
 "1.2.840.10008.5.1.4.1.1.78.8"=>Some("Ophthalmic Keratometry"),
 "1.2.840.10008.5.1.4.1.1.7"=>Some("Secondary Capture"),
 _=>None}}
#[derive(Debug,Clone)]
pub struct Validation{pub errors:Vec<String>,pub warnings:Vec<String>}
pub fn validate(d:&Dicom,strict:bool)->Validation{
 let mut v=Validation{errors:vec![],warnings:vec![]};
 let sop=d.text(0x0008,0x0016);
 match sop_class_name(&sop){Some(_)=>{},None=>{
   if strict{v.errors.push(format!("unsupported/unknown SOP Class {sop} (strict OP/OPT/VF/biometry only)"));}
   else{v.warnings.push(format!("unknown SOP Class {sop}"));}}}
 let lat=d.text(0x0020,0x0062);
 if !["R","L","B",""].contains(&lat.trim()){v.warnings.push(format!("unusual ImageLaterality '{lat}' (expect R/L = OD/OS)"));}
 if lat.trim().is_empty(){v.warnings.push("missing ImageLaterality - OD/OS unknown, do not assume".into());}
 // spacing pitfall: never invent mm
 let sp=d.text(0x0028,0x0030);
 if sp.is_empty(){v.warnings.push("missing PixelSpacing - measurements in pixels only, NOT mm".into());}
 else{let parts:Vec<f64>=sp.split('\\').filter_map(|x|x.trim().parse().ok()).collect();
   if parts.len()!=2||parts.iter().any(|x|*x<=0.0||*x>10.0){v.warnings.push(format!("suspicious PixelSpacing '{sp}' - verify before mm measurements"));}}
 if d.rows()==0||d.cols()==0{v.errors.push("missing Rows/Columns".into());}
 if d.get(0x7FE0,0x0010).is_none() && !sop.contains("78."){v.warnings.push("no PixelData (measurements-only object?)".into());}
 if d.frames()>1{v.warnings.push(format!("{} frames - v1 exports frame 1; use batch/longitudinal for series",d.frames()));}
 v
}
pub fn laterality_label(d:&Dicom)->&'static str{match d.text(0x0020,0x0062).trim(){"R"=>"OD (right)","L"=>"OS (left)","B"=>"both",_=>"unknown"}}
/// Pair OD/OS from a set: returns (od_indices, os_indices, unknown)
pub fn pair_od_os(ds:&[Dicom])->(Vec<usize>,Vec<usize>,Vec<usize>){
 let(mut r,mut l,mut u)=(vec![],vec![],vec![]);
 for(i,d)in ds.iter().enumerate(){match d.text(0x0020,0x0062).trim(){"R"=>r.push(i),"L"=>l.push(i),_=>u.push(i)}}
 (r,l,u)}
/// Longitudinal order indices by StudyDate+time, undated last (never invent dates).
pub fn longitudinal_order(ds:&[Dicom])->Vec<usize>{
 let mut idx:Vec<usize>=(0..ds.len()).collect();
 idx.sort_by_key(|&i|{let d=&ds[i];let date=d.text(0x0008,0x0020);
   if date.is_empty(){"99999999".to_string()}else{format!("{}{}",date,d.text(0x0008,0x0030))}});
 idx}
#[derive(Debug,Clone)]
pub struct Annotation{pub x:f64,pub y:f64,pub label:String}
pub fn annotations_json(anns:&[Annotation],spacing_mm:Option<(f64,f64)>)->String{
 let mut s=String::from("{\"annotations\":[");
 for(i,a)in anns.iter().enumerate(){if i>0{s.push(',');}
  s.push_str(&format!("{{\"x_px\":{},\"y_px\":{},\"label\":{:?}}}",a.x,a.y,a.label));}
 s.push_str("],\"spacing_mm\":");
 match spacing_mm{Some((r,c))=>s.push_str(&format!("[{r},{c}]")),None=>s.push_str("null")}
 s.push_str(",\"note\":\"manual user annotations only; no diagnosis\"}\n");s}
pub fn spacing_mm(d:&Dicom)->Option<(f64,f64)>{
 let sp=d.text(0x0028,0x0030);let p:Vec<f64>=sp.split('\\').filter_map(|x|x.trim().parse().ok()).collect();
 if p.len()==2&&p.iter().all(|x|*x>0.0&&*x<=10.0){Some((p[0],p[1]))}else{None}}
/// Distance between two pixel points: mm only if spacing present+valid.
pub fn measure_distance(d:&Dicom,a:(f64,f64),b:(f64,f64))->(f64,Option<f64>){
 let dx=b.0-a.0;let dy=b.1-a.1;let px=(dx*dx+dy*dy).sqrt();
 let mm=spacing_mm(d).map(|(r,c)|((dx*c).powi(2)+(dy*r).powi(2)).sqrt());
 (px,mm)}
pub const REGULATORY_NOTICE:&str="Vitrea is a viewer/converter for research, teaching, migration and record portability. No diagnosis, screening or treatment claim. Not a medical device. Verify anonymisation and measurements against your own policy and source data.";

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
pub struct Dicom { pub elements: Vec<Element>, pub transfer_syntax: String, pub encapsulated_frames: Vec<Vec<u8>> }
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
(0x0028,0x0006)=>"PlanarConfiguration",(0x0028,0x0008)=>"NumberOfFrames",(0x0018,0x0050)=>"SliceThickness",(0x0018,0x0088)=>"SpacingBetweenSlices",(0x0028,0x0010)=>"Rows",(0x0028,0x0011)=>"Columns",
(0x0028,0x0030)=>"PixelSpacing",(0x0028,0x0100)=>"BitsAllocated",(0x0028,0x0101)=>"BitsStored",
(0x0028,0x0103)=>"PixelRepresentation",(0x0028,0x1050)=>"WindowCenter",(0x0028,0x1051)=>"WindowWidth",
(0x7FE0,0x0010)=>"PixelData",_=>""}}

const LONG_VRS:[&str;10]=["OB","OW","OF","SQ","UC","UR","UT","UN","OD","OL"];
fn parse_elements(data:&[u8], mut pos:usize, end:usize, explicit:bool, out:&mut Vec<Element>, encap:&mut Vec<Vec<u8>>)->Result<usize,Error>{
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
    if (g,e)==(0x7FE0,0x0010) {
      // Encapsulated PixelData: Basic Offset Table item, then fragments,
      // terminated by Sequence Delimitation Item (FFFE,E0DD).
      let mut p=vstart; let mut items:Vec<(usize,Vec<u8>)>=Vec::new();
      loop {
        if p+8>end { return err("unterminated encapsulated PixelData"); }
        let ig=u16::from_le_bytes([data[p],data[p+1]]); let ie=u16::from_le_bytes([data[p+2],data[p+3]]);
        let ilen=u32::from_le_bytes([data[p+4],data[p+5],data[p+6],data[p+7]]) as usize;
        if (ig,ie)==(0xFFFE,0xE0DD) { p+=8; break; }
        if (ig,ie)!=(0xFFFE,0xE000) { return err("bad item tag in encapsulated PixelData"); }
        if ilen==0xFFFFFFFF || p+8+ilen>end { return err("bad fragment length in encapsulated PixelData"); }
        items.push((p, data[p+8..p+8+ilen].to_vec())); p+=8+ilen;
      }
      if items.is_empty() { return err("encapsulated PixelData with no items"); }
      let bot=&items[0].1; let frags=&items[1..];
      if frags.is_empty() { return err("encapsulated PixelData with no fragments"); }
      let first_frag_pos=frags[0].0;
      let offsets:Vec<usize>=(0..bot.len()/4).map(|i|u32::from_le_bytes([bot[4*i],bot[4*i+1],bot[4*i+2],bot[4*i+3]]) as usize).collect();
      if !offsets.is_empty() {
        for (fi,&off) in offsets.iter().enumerate() {
          let next=offsets.get(fi+1).copied().unwrap_or(usize::MAX);
          let mut frame=Vec::new();
          for (fpos,fdata) in frags { let rel=fpos-first_frag_pos; if rel>=off && rel<next { frame.extend_from_slice(fdata); } }
          if frame.is_empty() { return err("Basic Offset Table points at no fragment"); }
          encap.push(frame);
        }
      } else {
        // No BOT: grouping decided later in frame_raw (needs NumberOfFrames).
        for (_,fdata) in frags { encap.push(fdata.clone()); }
      }
      out.push(Element{group:g,elem:e,vr:"OB".into(),value:Vec::new()});
      pos=p; continue;
    }
    // find sequence delimitation (FFFE,E0DD)
    let mut p=vstart; let mut found=None;
    while p+8<=end { if data[p..p+4]==[0xFE,0xFF,0xDD,0xE0] { found=Some(p); break; } p+=1; }
    let p=found.ok_or_else(||Error("unterminated sequence".into()))?;
    pos=p+8; continue;
  }
  if vstart+vlen>end { return err("truncated DICOM element"); }
  if vr!="SQ" { out.push(Element{group:g,elem:e,vr,value:data[vstart..vstart+vlen].to_vec()}); }
  else { // parse sequence items' elements flattened (read-only view)
    let mut dummy=Vec::new(); let _=parse_elements(data,vstart,vstart+vlen,explicit,out,&mut dummy);
  }
  pos=vstart+vlen;
 }
 Ok(pos)
}

pub fn parse(data:&[u8])->Result<Dicom,Error>{
 if data.len()<132 || &data[128..132]!=b"DICM" { return err("not a DICOM Part 10 file (missing DICM)"); }
 let mut meta=Vec::new();
 let mut encap_dummy=Vec::new(); let after_meta=parse_elements(data,132,data.len(),true,&mut meta,&mut encap_dummy)?;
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
 let mut elements=meta; let mut encapsulated_frames=Vec::new();
 parse_elements(data,ds_start,data.len(),explicit,&mut elements,&mut encapsulated_frames)?;
 Ok(Dicom{elements,transfer_syntax:ts,encapsulated_frames})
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
 pub fn planar(&self)->usize{self.get(0x0028,0x0006).and_then(|x|x.u16v()).unwrap_or(0) as usize}
 pub fn is_encapsulated(&self)->bool{!self.encapsulated_frames.is_empty()}
 pub fn transfer_syntax_name(&self)->&'static str{transfer_syntax_name(&self.transfer_syntax)}
 /// Compressed byte stream for one frame (encapsulated only), grouping
 /// fragments when the Basic Offset Table was empty.
 fn compressed_frame(&self,idx:usize)->Result<Vec<u8>,Error>{
  let frags=&self.encapsulated_frames; let nframes=self.frames().max(1);
  if frags.len()==nframes { return frags.get(idx).cloned().ok_or_else(||Error("frame index out of range".into())); }
  if nframes==1 { return Ok(frags.concat()); }
  // JPEG fragments: a new frame starts at SOI (FFD8).
  if is_jpeg_ts(&self.transfer_syntax) {
    let mut frames:Vec<Vec<u8>>=Vec::new();
    for f in frags { if f.starts_with(&[0xFF,0xD8]) || frames.is_empty() { frames.push(f.clone()); } else { frames.last_mut().unwrap().extend_from_slice(f); } }
    if frames.len()==nframes { return frames.get(idx).cloned().ok_or_else(||Error("frame index out of range".into())); }
  }
  err("cannot split encapsulated fragments into frames (empty Basic Offset Table, fragment count != frame count)")
 }
 /// Native (decoded, interleaved) pixel bytes for one frame.
 pub fn frame_raw(&self,idx:usize)->Result<Vec<u8>,Error>{
  let (r,c,samp,b)=(self.rows(),self.cols(),self.samples(),self.bits());
  if r==0||c==0 {return err("missing Rows/Columns");}
  if idx>=self.frames().max(1) {return err("frame index out of range");}
  if self.is_encapsulated() {
    let data=self.compressed_frame(idx)?;
    if self.transfer_syntax=="1.2.840.10008.1.2.5" { return decode_rle(&data,r,c,samp,b); }
    if is_jpeg_ts(&self.transfer_syntax) { return decode_jpeg(&data,r,c,samp,b); }
    return Err(Error(format!("unsupported compressed transfer syntax {} ({})",self.transfer_syntax,self.transfer_syntax_name())));
  }
  let px=self.get(0x7FE0,0x0010).ok_or_else(||Error("no PixelData".into()))?;
  let bytes=if b>8{2}else{1}; let n=r*c*samp*bytes;
  let start=idx*n;
  if px.value.len()<start+n {return err("PixelData too short for frame");}
  let raw=&px.value[start..start+n];
  if samp>=3 && self.planar()==1 {
    // planar (RRR..GGG..BBB..) -> interleaved
    let plane=r*c*bytes; let mut out=vec![0u8;n];
    for i in 0..r*c { for s in 0..samp { for k in 0..bytes { out[(i*samp+s)*bytes+k]=raw[s*plane+i*bytes+k]; } } }
    return Ok(out);
  }
  Ok(raw.to_vec())
 }
 /// 8-bit grayscale/RGB pixels of one frame, windowed for >8-bit.
 pub fn frame8_at(&self,idx:usize)->Result<Vec<u8>,Error>{
  let raw=self.frame_raw(idx)?;
  let (r,c,samp,b)=(self.rows(),self.cols(),self.samples(),self.bits());
  let n=r*c*samp;
  if b<=8 { if raw.len()<n {return err("PixelData too short");} 
    let mono=self.text(0x0028,0x0004).contains("MONOCHROME1");
    return Ok(raw[..n].iter().map(|&x|if mono&&samp==1{255-x}else{x}).collect()); }
  if raw.len()<n*2 {return err("PixelData too short");}
  let vals:Vec<i32>=(0..n).map(|i|u16::from_le_bytes([raw[2*i],raw[2*i+1]]) as i32).collect();
  let (mut lo,mut hi)=(*vals.iter().min().unwrap_or(&0),*vals.iter().max().unwrap_or(&255));
  if let (Ok(wc),Ok(ww))=(self.text(0x0028,0x1050).parse::<f64>(),self.text(0x0028,0x1051).parse::<f64>()) {
    if ww>1.0 { lo=(wc-ww/2.0) as i32; hi=(wc+ww/2.0) as i32; } }
  if hi<=lo {hi=lo+1;}
  let mono=self.text(0x0028,0x0004).contains("MONOCHROME1");
  Ok(vals.iter().map(|v|{let mut x=((v-lo)*255/(hi-lo)).clamp(0,255) as u8; if mono&&samp==1{x=255-x;} x}).collect())
 }
 pub fn frame8(&self)->Result<Vec<u8>,Error>{self.frame8_at(0)}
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
  if el.tag()==(0x7FE0,0x0010) {
    // Always write decoded native pixels (Explicit VR LE): compressed
    // input becomes uncompressed, no fragment/BOT PHI can survive.
    let mut all=Vec::new();
    for i in 0..d.frames().max(1) { if let Ok(f)=d.frame_raw(i){ all.extend_from_slice(&f); } }
    if all.len()%2==1 { all.push(0); }
    write_el(&mut out,0x7FE0,0x0010,"OW",&all); continue;
  }
  if el.tag()==(0x0028,0x0006) { write_el(&mut out,0x0028,0x0006,"US",&0u16.to_le_bytes()); continue; }
  let vr=if el.vr.len()==2 {&el.vr} else {"UN"};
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
 if d.is_encapsulated() && !is_supported_ts(&d.transfer_syntax){v.errors.push(format!("unsupported compressed transfer syntax {} ({})",d.transfer_syntax,d.transfer_syntax_name()));}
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

// ---- v1.2: compressed PixelData (JPEG / RLE), volume, thickness ----
pub fn transfer_syntax_name(uid:&str)->&'static str{match uid.trim_end_matches('\0'){
 "1.2.840.10008.1.2"=>"Implicit VR Little Endian",
 "1.2.840.10008.1.2.1"=>"Explicit VR Little Endian",
 "1.2.840.10008.1.2.2"=>"Explicit VR Big Endian",
 "1.2.840.10008.1.2.4.50"=>"JPEG Baseline (Process 1)",
 "1.2.840.10008.1.2.4.51"=>"JPEG Extended (Process 2 & 4)",
 "1.2.840.10008.1.2.4.57"=>"JPEG Lossless, Non-Hierarchical (Process 14)",
 "1.2.840.10008.1.2.4.70"=>"JPEG Lossless, Non-Hierarchical, First-Order Prediction (Process 14 [Selection Value 1])",
 "1.2.840.10008.1.2.4.80"=>"JPEG-LS Lossless",
 "1.2.840.10008.1.2.4.81"=>"JPEG-LS Lossy (Near-Lossless)",
 "1.2.840.10008.1.2.4.90"=>"JPEG 2000 Lossless",
 "1.2.840.10008.1.2.4.91"=>"JPEG 2000 Lossy",
 "1.2.840.10008.1.2.5"=>"RLE Lossless",
 _=>"unknown transfer syntax"}}
pub fn is_jpeg_ts(uid:&str)->bool{matches!(uid.trim_end_matches('\0'),
 "1.2.840.10008.1.2.4.50"|"1.2.840.10008.1.2.4.51"|"1.2.840.10008.1.2.4.57"|"1.2.840.10008.1.2.4.70")}
pub fn is_supported_ts(uid:&str)->bool{let u=uid.trim_end_matches('\0');
 u.is_empty()||u=="1.2.840.10008.1.2"||u=="1.2.840.10008.1.2.1"||u=="1.2.840.10008.1.2.5"||is_jpeg_ts(u)}

/// DICOM RLE Lossless decode (PS3.5 Annex G): 64-byte header of segment
/// offsets, then PackBits segments, one per byte-plane (MSB first per sample).
pub fn decode_rle(data:&[u8],rows:usize,cols:usize,samples:usize,bits:usize)->Result<Vec<u8>,Error>{
 if data.len()<64 {return err("RLE frame too short for 64-byte header");}
 let nseg=u32::from_le_bytes([data[0],data[1],data[2],data[3]]) as usize;
 let bytes=if bits>8{2}else{1};
 let expect=samples*bytes;
 if nseg!=expect {return Err(Error(format!("RLE segment count {nseg} != samples*bytes {expect}")));}
 let plane=rows*cols;
 let mut planes:Vec<Vec<u8>>=Vec::new();
 for s in 0..nseg {
   let off=u32::from_le_bytes([data[4+4*s],data[5+4*s],data[6+4*s],data[7+4*s]]) as usize;
   let end=if s+1<nseg {u32::from_le_bytes([data[8+4*s],data[9+4*s],data[10+4*s],data[11+4*s]]) as usize} else {data.len()};
   if off>=data.len()||end>data.len()||end<off {return err("RLE segment offset out of range");}
   planes.push(packbits_decode(&data[off..end],plane)?);
 }
 let mut out=vec![0u8;plane*samples*bytes];
 for i in 0..plane { for s in 0..samples { for k in 0..bytes {
   // segment order: sample-major, most-significant byte first
   let seg=s*bytes+(bytes-1-k);
   out[(i*samples+s)*bytes+k]=planes[seg][i];
 } } }
 Ok(out)
}
fn packbits_decode(data:&[u8],expect:usize)->Result<Vec<u8>,Error>{
 let mut out=Vec::with_capacity(expect); let mut i=0;
 while i<data.len() && out.len()<expect {
   let n=data[i] as i8; i+=1;
   if n>=0 { let cnt=n as usize+1; if i+cnt>data.len(){return err("RLE literal run overruns segment");}
     out.extend_from_slice(&data[i..i+cnt]); i+=cnt; }
   else if n!=-128 { let cnt=(1i16-n as i16) as usize; if i>=data.len(){return err("RLE repeat run missing byte");}
     let b=data[i]; i+=1; out.extend(std::iter::repeat(b).take(cnt)); }
 }
 if out.len()<expect {return err("RLE segment decoded too short");}
 out.truncate(expect); Ok(out)
}
fn packbits_encode(data:&[u8])->Vec<u8>{
 let mut out=Vec::new(); let mut i=0;
 while i<data.len() {
   let mut run=1; while i+run<data.len()&&data[i+run]==data[i]&&run<128 {run+=1;}
   if run>=3 { out.push((1i16-run as i16) as u8); out.push(data[i]); i+=run; }
   else { let start=i; i+=1;
     while i<data.len()&&i-start<128 { let mut r=1; while i+r<data.len()&&data[i+r]==data[i]&&r<3{r+=1;} if r>=3{break;} i+=1; }
     out.push((i-start-1) as u8); out.extend_from_slice(&data[start..i]); }
 }
 if out.len()%2==1 {out.push(0x80);} // pad to even (PackBits no-op)
 out
}
/// DICOM RLE encode of native interleaved pixels (synthetic/demo + tests).
pub fn encode_rle(raw:&[u8],rows:usize,cols:usize,samples:usize,bits:usize)->Vec<u8>{
 let bytes=if bits>8{2}else{1}; let plane=rows*cols; let nseg=samples*bytes;
 let mut segs=Vec::new();
 for s in 0..samples { for kb in 0..bytes { let k=bytes-1-kb;
   let p:Vec<u8>=(0..plane).map(|i|raw[(i*samples+s)*bytes+k]).collect();
   segs.push(packbits_encode(&p)); } }
 let mut out=vec![0u8;64];
 out[0..4].copy_from_slice(&(nseg as u32).to_le_bytes());
 let mut off=64usize;
 for (i,seg) in segs.iter().enumerate(){ out[4+4*i..8+4*i].copy_from_slice(&(off as u32).to_le_bytes()); off+=seg.len(); }
 for seg in &segs { out.extend_from_slice(seg); }
 out
}

/// JPEG decode: baseline/extended/progressive + 8-bit lossless via zune-jpeg
/// (pure Rust); >8-bit predictive lossless (SOF3, the usual OCT case) via
/// the in-tree decoder below. JPEG-LS / JPEG 2000 are NOT JPEG and are
/// reported unsupported rather than mis-decoded.
pub fn decode_jpeg(data:&[u8],rows:usize,cols:usize,samples:usize,bits:usize)->Result<Vec<u8>,Error>{
 if bits>8 {
   if let Some(r)=decode_jpeg_lossless_huffman(data,rows,cols,samples,bits) { return r; }
   return err("JPEG >8-bit frame is not predictive-lossless SOF3 (extended 12-bit DCT not supported)");
 }
 let mut dec=zune_jpeg::JpegDecoder::new(std::io::Cursor::new(data));
 let px=dec.decode().map_err(|e|Error(format!("JPEG decode failed: {e:?}")))?;
 let info=dec.info().ok_or_else(||Error("JPEG: no image info".into()))?;
 if info.width as usize!=cols||info.height as usize!=rows {
   return Err(Error(format!("JPEG dimensions {}x{} != DICOM {}x{}",info.width,info.height,cols,rows)));}
 let expect=rows*cols*samples;
 if px.len()<expect {return Err(Error(format!("JPEG decoded {} bytes, expected {expect}",px.len())));}
 Ok(px[..expect].to_vec())
}

// -- Predictive lossless JPEG (SOF3, Huffman), 2..16-bit, 1 or 3 components --
struct HuffTable{counts:[u16;16],symbols:Vec<u8>}
impl HuffTable{
 fn decode(&self,br:&mut BitReader)->Option<u8>{
  let (mut code,mut first,mut index)=(0i32,0i32,0usize);
  for len in 0..16 { code=(code<<1)|br.bit()? as i32; let cnt=self.counts[len] as i32;
    if code-first<cnt { return self.symbols.get(index+(code-first) as usize).copied(); }
    index+=cnt as usize; first=(first+cnt)<<1; }
  None }
}
struct BitReader<'a>{data:&'a [u8],pos:usize,acc:u32,nbits:u32}
impl<'a> BitReader<'a>{
 fn new(data:&'a [u8],pos:usize)->Self{Self{data,pos,acc:0,nbits:0}}
 fn bit(&mut self)->Option<u32>{
  if self.nbits==0 {
    if self.pos>=self.data.len(){return None;}
    let b=self.data[self.pos]; self.pos+=1;
    if b==0xFF { // byte stuffing FF00; any other marker ends scan data
      if self.pos<self.data.len()&&self.data[self.pos]==0x00 {self.pos+=1;}
      else {self.pos-=1; return None;} }
    self.acc=b as u32; self.nbits=8;
  }
  self.nbits-=1; Some((self.acc>>self.nbits)&1) }
 fn bits(&mut self,n:u32)->Option<u32>{let mut v=0u32; for _ in 0..n{v=(v<<1)|self.bit()?;} Some(v)}
 fn align(&mut self){self.nbits=0;}
}
fn receive_extend(br:&mut BitReader,cat:u32)->Option<i32>{
 if cat==0 {return Some(0);}
 let v=br.bits(cat)? as i32;
 if v < (1<<(cat-1)) { Some(v-(1<<cat)+1) } else { Some(v) }
}
/// Returns None if the stream is not SOF3 Huffman (caller decides error).
pub fn decode_jpeg_lossless_huffman(data:&[u8],rows:usize,cols:usize,samples:usize,bits:usize)->Option<Result<Vec<u8>,Error>>{
 if data.len()<2||data[0]!=0xFF||data[1]!=0xD8 {return Some(err("JPEG frame missing SOI"));}
 let mut pos=2usize;
 let mut tables:std::collections::HashMap<u8,HuffTable>=std::collections::HashMap::new();
 let mut restart_interval=0usize;
 let (mut precision,mut height,mut width,mut comps)=(0usize,0usize,0usize,Vec::<u8>::new());
 let mut is_sof3=false;
 loop {
  if pos+4>data.len()||data[pos]!=0xFF {return Some(err("JPEG: bad marker"));}
  let marker=data[pos+1];
  if marker==0xD9 {return Some(err("JPEG: EOI before scan"));}
  if (0xD0..=0xD7).contains(&marker)||marker==0x01 {pos+=2;continue;}
  let len=((data[pos+2] as usize)<<8)|(data[pos+3] as usize);
  if len<2||pos+2+len>data.len() {return Some(err("JPEG: truncated segment"));}
  let seg=&data[pos+4..pos+2+len];
  match marker {
   0xC3=>{ is_sof3=true; if seg.len()<6{return Some(err("JPEG SOF3 short"));}
     precision=seg[0] as usize; height=((seg[1] as usize)<<8)|seg[2] as usize;
     width=((seg[3] as usize)<<8)|seg[4] as usize;
     let nc=seg[5] as usize; comps.clear();
     for i in 0..nc { if 6+3*i<seg.len(){comps.push(seg[6+3*i]);} } }
   0xC0..=0xCF if marker!=0xC4&&marker!=0xC8&&marker!=0xCC=>{ return None; } // DCT etc: not SOF3
   0xC4=>{ let mut i=0; while i<seg.len(){ let class_id=seg[i]; i+=1;
       if i+16>seg.len(){return Some(err("JPEG DHT short"));}
       let mut counts=[0u16;16]; let mut total=0usize;
       for k in 0..16{counts[k]=seg[i+k] as u16; total+=counts[k] as usize;} i+=16;
       if i+total>seg.len(){return Some(err("JPEG DHT symbols short"));}
       tables.insert(class_id,HuffTable{counts,symbols:seg[i..i+total].to_vec()}); i+=total; } }
   0xDD=>{ if seg.len()>=2{restart_interval=((seg[0] as usize)<<8)|seg[1] as usize;} }
   0xDA=>{ // SOS
     if !is_sof3 {return None;}
     if seg.is_empty(){return Some(err("JPEG SOS short"));}
     let ns=seg[0] as usize;
     if ns!=samples||comps.len()!=samples {return Some(Err(Error(format!("JPEG lossless components {ns} != DICOM samples {samples}"))));}
     if width!=cols||height!=rows {return Some(Err(Error(format!("JPEG dimensions {width}x{height} != DICOM {cols}x{rows}"))));}
     if precision!=bits {return Some(Err(Error(format!("JPEG precision {precision} != DICOM BitsAllocated {bits}"))));}
     let mut scan_tables=Vec::new();
     for i in 0..ns { if 1+2*i+1>=seg.len(){return Some(err("JPEG SOS short"));}
       scan_tables.push(seg[1+2*i+1]>>4); } // DC table selector (lossless uses DC only)
     let tail=&seg[1+2*ns..];
     if tail.len()<3{return Some(err("JPEG SOS parameters short"));}
     let predictor=tail[0] as i32; let point_transform=(tail[2]&0x0F) as u32;
     if !(1..=7).contains(&predictor){return Some(err("JPEG lossless predictor out of range"));}
     let scan_start=pos+2+len;
     return Some(decode_lossless_scan(data,scan_start,rows,cols,samples,bits,predictor,point_transform,restart_interval,&scan_tables,&tables));
   }
   _=>{}
  }
  pos+=2+len;
 }
}
#[allow(clippy::too_many_arguments)]
fn decode_lossless_scan(data:&[u8],start:usize,rows:usize,cols:usize,samples:usize,bits:usize,
 predictor:i32,point_transform:u32,restart_interval:usize,scan_tables:&[u8],
 tables:&std::collections::HashMap<u8,HuffTable>)->Result<Vec<u8>,Error>{
 let maxval=((1i64<<bits)-1) as i32;
 let init=1i32<<(bits-1-point_transform as usize);
 let mut img=vec![0i32;rows*cols*samples];
 let mut br=BitReader::new(data,start);
 let mut since_restart=0usize; let mut rst_expected=0xD0u8;
 for y in 0..rows { for x in 0..cols {
   if restart_interval>0 && since_restart==restart_interval {
     br.align();
     // skip to restart marker
     while br.pos+1<data.len() && !(data[br.pos]==0xFF&&data[br.pos+1]==rst_expected) {br.pos+=1;}
     if br.pos+1>=data.len(){return err("JPEG lossless: restart marker not found");}
     br.pos+=2; rst_expected=0xD0+((rst_expected-0xD0+1)%8); since_restart=0;
   }
   for s in 0..samples {
     let table=tables.get(&scan_tables[s]).ok_or_else(||Error("JPEG lossless: missing Huffman table".into()))?;
     let cat=table.decode(&mut br).ok_or_else(||Error("JPEG lossless: entropy decode failed".into()))? as u32;
     if cat>16 {return err("JPEG lossless: bad difference category");}
     let diff=receive_extend(&mut br,cat).ok_or_else(||Error("JPEG lossless: truncated scan".into()))?;
     let idx=(y*cols+x)*samples+s;
     let left=if x>0{img[idx-samples]}else{init};
     let up=if y>0{img[idx-cols*samples]}else{left};
     let upleft=if x>0&&y>0{img[idx-cols*samples-samples]}else{up};
     let pred=if x==0&&y==0{init}
       else if y==0{left} else if x==0{up}
       else {match predictor{1=>left,2=>up,3=>upleft,4=>left+up-upleft,
         5=>left+((up-upleft)>>1),6=>up+((left-upleft)>>1),7=>(left+up)>>1,_=>left}};
     img[idx]=(pred+diff).clamp(0,maxval);
   }
   since_restart+=1;
 } }
 let mut out=Vec::with_capacity(img.len()*2);
 for v in img { let v=(v<<(point_transform as usize)).clamp(0,maxval) as u16; out.extend_from_slice(&v.to_le_bytes()); }
 Ok(out)
}
/// Encode 16-bit grayscale as predictive lossless JPEG (predictor 1).
/// Synthetic/demo + tests; not a general JPEG encoder.
pub fn encode_jpeg_lossless_gray16(px:&[u16],rows:usize,cols:usize)->Vec<u8>{
 let mut out=vec![0xFF,0xD8];
 // DHT: one DC table, 17 category symbols all 5-bit codes 0..=16
 out.extend_from_slice(&[0xFF,0xC4,0x00,0x24,0x00]);
 let mut counts=[0u8;16]; counts[4]=17; out.extend_from_slice(&counts);
 out.extend_from_slice(&(0u8..=16).collect::<Vec<_>>());
 // SOF3
 out.extend_from_slice(&[0xFF,0xC3,0x00,0x0B,16]);
 out.extend_from_slice(&(rows as u16).to_be_bytes());
 out.extend_from_slice(&(cols as u16).to_be_bytes());
 out.extend_from_slice(&[1,1,0x11,0]);
 // SOS predictor 1, point transform 0
 out.extend_from_slice(&[0xFF,0xDA,0x00,0x08,1,1,0x00,1,0,0]);
 let mut acc:u32=0; let mut nbits:u32=0;
 let mut push_bits=|out:&mut Vec<u8>,val:u32,n:u32,acc:&mut u32,nbits:&mut u32|{
   *acc=(*acc<<n)|(val&((1u32<<n)-1)); *nbits+=n;
   while *nbits>=8 { *nbits-=8; let b=(*acc>>*nbits) as u8; out.push(b); if b==0xFF{out.push(0);} }
 };
 for y in 0..rows { for x in 0..cols {
   let v=px[y*cols+x] as i32;
   let pred=if x==0&&y==0{1<<15}else if x==0{px[(y-1)*cols] as i32}else{px[y*cols+x-1] as i32};
   let diff=v-pred;
   let cat=if diff==0{0}else{32-(diff.unsigned_abs()).leading_zeros()};
   push_bits(&mut out,cat,5,&mut acc,&mut nbits);
   if cat>0 { let enc=if diff>0{diff as u32}else{(diff+(1<<cat)-1) as u32};
     push_bits(&mut out,enc,cat,&mut acc,&mut nbits); }
 } }
 if nbits>0 { let b=((acc<<(8-nbits))|((1u32<<(8-nbits))-1)) as u8; out.push(b); if b==0xFF{out.push(0);} }
 out.extend_from_slice(&[0xFF,0xD9]);
 out
}

/// Wrap compressed frames as encapsulated DICOM (synthetic/demo + tests).
pub fn encapsulated_dicom(transfer_syntax:&str,frames:&[Vec<u8>],rows:usize,cols:usize,samples:usize,bits:usize,photometric:&str,laterality:&str)->Vec<u8>{
 let mut meta=Vec::new();
 write_el(&mut meta,0x0002,0x0001,"OB",&[0,1]);
 write_el(&mut meta,0x0002,0x0002,"UI",b"1.2.840.10008.5.1.4.1.1.77.1.5.4\0");
 write_el(&mut meta,0x0002,0x0003,"UI",b"1.2.826.0.1.3680043.10.543.2.1\0");
 let mut ts=transfer_syntax.as_bytes().to_vec(); if ts.len()%2==1{ts.push(0);}
 write_el(&mut meta,0x0002,0x0010,"UI",&ts);
 let mut out=vec![0u8;128];out.extend_from_slice(b"DICM");
 write_el(&mut out,0x0002,0x0000,"UL",&(meta.len() as u32).to_le_bytes());out.extend_from_slice(&meta);
 write_el(&mut out,0x0008,0x0016,"UI",b"1.2.840.10008.5.1.4.1.1.77.1.5.4\0");
 write_el(&mut out,0x0008,0x0018,"UI",b"1.2.826.0.1.3680043.10.543.2.1\0");
 write_el(&mut out,0x0008,0x0060,"CS",b"OPT ");
 write_el(&mut out,0x0008,0x0070,"LO",b"SyntheticDemo");
 write_el(&mut out,0x0010,0x0010,"PN",b"DEMO^PATIENT");
 write_el(&mut out,0x0010,0x0020,"LO",b"DEMO001");
 write_el(&mut out,0x0020,0x0062,"CS",format!("{laterality} ").as_bytes());
 write_el(&mut out,0x0028,0x0002,"US",&(samples as u16).to_le_bytes());
 write_el(&mut out,0x0028,0x0004,"CS",format!("{photometric} ").as_bytes());
 if frames.len()>1 { write_el(&mut out,0x0028,0x0008,"IS",frames.len().to_string().as_bytes()); }
 write_el(&mut out,0x0028,0x0010,"US",&(rows as u16).to_le_bytes());
 write_el(&mut out,0x0028,0x0011,"US",&(cols as u16).to_le_bytes());
 write_el(&mut out,0x0028,0x0030,"DS",b"0.0039\\0.0117");
 write_el(&mut out,0x0028,0x0100,"US",&(bits as u16).to_le_bytes());
 write_el(&mut out,0x0028,0x0101,"US",&(bits as u16).to_le_bytes());
 write_el(&mut out,0x0028,0x0103,"US",&0u16.to_le_bytes());
 // encapsulated PixelData with Basic Offset Table
 out.extend_from_slice(&0x7FE0u16.to_le_bytes()); out.extend_from_slice(&0x0010u16.to_le_bytes());
 out.extend_from_slice(b"OB"); out.extend_from_slice(&[0,0]);
 out.extend_from_slice(&0xFFFFFFFFu32.to_le_bytes());
 let mut bot=Vec::new(); let mut off=0usize;
 for f in frames { bot.extend_from_slice(&(off as u32).to_le_bytes()); off+=8+f.len()+(f.len()%2); }
 out.extend_from_slice(&0xFFFEu16.to_le_bytes()); out.extend_from_slice(&0xE000u16.to_le_bytes());
 out.extend_from_slice(&(bot.len() as u32).to_le_bytes()); out.extend_from_slice(&bot);
 for f in frames {
   out.extend_from_slice(&0xFFFEu16.to_le_bytes()); out.extend_from_slice(&0xE000u16.to_le_bytes());
   let mut ff=f.clone(); if ff.len()%2==1{ff.push(0);}
   out.extend_from_slice(&(ff.len() as u32).to_le_bytes()); out.extend_from_slice(&ff);
 }
 out.extend_from_slice(&0xFFFEu16.to_le_bytes()); out.extend_from_slice(&0xE0DDu16.to_le_bytes());
 out.extend_from_slice(&0u32.to_le_bytes());
 out
}

/// Synthetic multi-frame OCT volume (no patient data). Signal-band thickness
/// varies smoothly with frame/column so thickness maps are checkable.
pub fn synthetic_oct_volume(frames:usize,rows:usize,cols:usize,laterality:&str)->Vec<u8>{
 let mut px=Vec::with_capacity(frames*rows*cols*2);
 for fr in 0..frames { for y in 0..rows { for x in 0..cols {
   let cx=(x as f64/cols as f64-0.5)*2.0; let cf=if frames>1{(fr as f64/(frames-1) as f64-0.5)*2.0}else{0.0};
   let top=rows as f64*0.35+6.0*(cx*3.0).sin()+4.0*cf;
   let thick=rows as f64*(0.16+0.05*(1.0-cx*cx)*(1.0-cf*cf));
   let yf=y as f64;
   let v=if yf>=top&&yf<top+thick{42000}else if yf>=top+thick&&yf<top+thick+3.0{60000}else{2000};
   px.extend_from_slice(&(v as u16).to_le_bytes());
 } } }
 let mut meta=Vec::new();
 write_el(&mut meta,0x0002,0x0001,"OB",&[0,1]);
 write_el(&mut meta,0x0002,0x0002,"UI",b"1.2.840.10008.5.1.4.1.1.77.1.5.4\0");
 write_el(&mut meta,0x0002,0x0003,"UI",b"1.2.826.0.1.3680043.10.543.3.1\0");
 write_el(&mut meta,0x0002,0x0010,"UI",b"1.2.840.10008.1.2.1\0");
 let mut out=vec![0u8;128];out.extend_from_slice(b"DICM");
 write_el(&mut out,0x0002,0x0000,"UL",&(meta.len() as u32).to_le_bytes());out.extend_from_slice(&meta);
 write_el(&mut out,0x0008,0x0016,"UI",b"1.2.840.10008.5.1.4.1.1.77.1.5.4\0");
 write_el(&mut out,0x0008,0x0018,"UI",b"1.2.826.0.1.3680043.10.543.3.1\0");
 write_el(&mut out,0x0008,0x0060,"CS",b"OPT ");
 write_el(&mut out,0x0008,0x0070,"LO",b"SyntheticDemo");
 write_el(&mut out,0x0008,0x103E,"LO",b"Synthetic OCT volume (no patient)");
 write_el(&mut out,0x0010,0x0010,"PN",b"DEMO^PATIENT");
 write_el(&mut out,0x0010,0x0020,"LO",b"DEMO001");
 write_el(&mut out,0x0020,0x0062,"CS",format!("{laterality} ").as_bytes());
 write_el(&mut out,0x0028,0x0002,"US",&1u16.to_le_bytes());
 write_el(&mut out,0x0028,0x0004,"CS",b"MONOCHROME2 ");
 write_el(&mut out,0x0028,0x0008,"IS",frames.to_string().as_bytes());
 write_el(&mut out,0x0028,0x0010,"US",&(rows as u16).to_le_bytes());
 write_el(&mut out,0x0028,0x0011,"US",&(cols as u16).to_le_bytes());
 write_el(&mut out,0x0028,0x0030,"DS",b"0.0039\\0.0117");
 write_el(&mut out,0x0018,0x0088,"DS",b"0.0469");
 write_el(&mut out,0x0028,0x0100,"US",&16u16.to_le_bytes());
 write_el(&mut out,0x0028,0x0101,"US",&16u16.to_le_bytes());
 write_el(&mut out,0x0028,0x0103,"US",&0u16.to_le_bytes());
 write_el(&mut out,0x7FE0,0x0010,"OW",&px);
 out
}

impl Dicom {
 /// En-face mean projection: image cols x frames (B-scan index vertical).
 pub fn enface_projection(&self)->Result<(usize,usize,Vec<u8>),Error>{
  let (r,c)=(self.rows(),self.cols()); let nf=self.frames().max(1);
  let mut out=vec![0u8;c*nf];
  for fr in 0..nf { let f=self.frame8_at(fr)?;
    for x in 0..c { let mut sum=0u32; for y in 0..r { sum+=f[(y*c+x)*self.samples()] as u32; }
      out[fr*c+x]=(sum/r.max(1) as u32) as u8; } }
  Ok((c,nf,out))
 }
 /// Orthogonal (x-z) slice at one A-scan column: image frames x rows.
 pub fn orthogonal_slice(&self,col:usize)->Result<(usize,usize,Vec<u8>),Error>{
  let (r,c)=(self.rows(),self.cols()); let nf=self.frames().max(1);
  if col>=c {return err("column out of range");}
  let mut out=vec![0u8;nf*r];
  for fr in 0..nf { let f=self.frame8_at(fr)?;
    for y in 0..r { out[y*nf+fr]=f[(y*c+col)*self.samples()]; } }
  Ok((nf,r,out))
 }
 /// Signal-band thickness per A-scan column of one B-scan, in pixels.
 /// Simple threshold estimate of the bright band extent. This is NOT
 /// retinal layer segmentation and makes no diagnostic claim.
 pub fn signal_band_thickness_px(&self,frame:usize)->Result<Vec<Option<f32>>,Error>{
  let (r,c)=(self.rows(),self.cols()); let f=self.frame8_at(frame)?; let samp=self.samples();
  let mut out=Vec::with_capacity(c);
  for x in 0..c {
    let col:Vec<f32>=(0..r).map(|y|f[(y*c+x)*samp] as f32).collect();
    // 5-tap smoothing
    let sm:Vec<f32>=(0..r).map(|y|{let mut s=0.0;let mut n=0.0;
      for k in -2i32..=2 {let yy=y as i32+k; if yy>=0&&(yy as usize)<r{s+=col[yy as usize];n+=1.0;}} s/n}).collect();
    let (mut lo,mut hi)=(f32::MAX,f32::MIN);
    for &v in &sm {lo=lo.min(v);hi=hi.max(v);}
    if hi-lo<20.0 {out.push(None);continue;}
    let thr=lo+0.35*(hi-lo);
    let first=sm.iter().position(|&v|v>=thr);
    let last=sm.iter().rposition(|&v|v>=thr);
    match (first,last){(Some(a),Some(b)) if b>a=>out.push(Some((b-a+1) as f32)),_=>out.push(None)}
  }
  Ok(out)
 }
 /// Thickness map over the volume: values[frame][col] in pixels, plus an
 /// 8-bit image (cols x frames) scaled to the map maximum.
 pub fn thickness_map(&self)->Result<(Vec<Vec<Option<f32>>>,usize,usize,Vec<u8>),Error>{
  let nf=self.frames().max(1); let c=self.cols();
  let mut vals=Vec::with_capacity(nf); let mut maxv=0f32;
  for fr in 0..nf { let t=self.signal_band_thickness_px(fr)?;
    for v in t.iter().flatten(){maxv=maxv.max(*v);} vals.push(t); }
  let mut img=vec![0u8;c*nf];
  if maxv>0.0 { for fr in 0..nf { for x in 0..c {
    if let Some(v)=vals[fr][x]{img[fr*c+x]=(v/maxv*255.0) as u8;} } } }
  Ok((vals,c,nf,img))
 }
 pub fn thickness_csv(&self)->Result<String,Error>{
  let (vals,_,_,_)=self.thickness_map()?;
  let row_mm=spacing_mm(self).map(|(r,_)|r);
  let mut s=String::from("# Vitrea signal-band thickness estimate (threshold band extent). NOT retinal segmentation. No diagnosis.\n");
  s.push_str(if row_mm.is_some(){"frame,column,thickness_px,thickness_um\n"}else{"frame,column,thickness_px\n"});
  for (fr,row) in vals.iter().enumerate(){ for (x,v) in row.iter().enumerate(){
    if let Some(v)=v { match row_mm{Some(mm)=>s.push_str(&format!("{fr},{x},{v:.1},{:.1}\n",v*mm as f32*1000.0)),
      None=>s.push_str(&format!("{fr},{x},{v:.1}\n"))} } } }
  Ok(s)
 }
 pub fn volume_json(&self)->Result<String,Error>{
  let (vals,_,_,_)=self.thickness_map()?;
  let flat:Vec<f32>=vals.iter().flat_map(|r|r.iter().flatten().copied()).collect();
  let (mean,min,max)=if flat.is_empty(){(0.0,0.0,0.0)}else{
    (flat.iter().sum::<f32>()/flat.len() as f32,
     flat.iter().cloned().fold(f32::MAX,f32::min),
     flat.iter().cloned().fold(f32::MIN,f32::max))};
  Ok(format!("{{\"frames\":{},\"rows\":{},\"cols\":{},\"laterality\":{:?},\"transfer_syntax\":{:?},\"transfer_syntax_name\":{:?},\"signal_band_thickness_px\":{{\"mean\":{mean:.2},\"min\":{min:.2},\"max\":{max:.2},\"columns_measured\":{}}},\"note\":\"signal-band thickness estimate only; not retinal segmentation; no diagnosis\"}}\n",
    self.frames().max(1),self.rows(),self.cols(),laterality_label(self),
    self.transfer_syntax,self.transfer_syntax_name(),flat.len()))
 }
}


#[test] fn synthetic_roundtrip(){let d=vitrea_core::parse(&vitrea_core::synthetic_oct(64,128)).unwrap();
 assert_eq!(d.modality(),"OPT");assert_eq!((d.rows(),d.cols()),(64,128));
 assert_eq!(d.frame8().unwrap().len(),64*128);}
#[test] fn anonymise_removes_phi(){let d=vitrea_core::parse(&vitrea_core::synthetic_oct(32,32)).unwrap();
 let a=vitrea_core::parse(&vitrea_core::anonymise(&d)).unwrap();
 assert_eq!(a.text(0x0010,0x0010),"ANONYMOUS");assert_eq!(a.text(0x0010,0x0020),"ANON0001");
 assert_eq!(a.frame8().unwrap().len(),32*32);}
#[test] fn png_header(){let p=vitrea_core::png_gray(2,2,&[0,80,160,255],1);
 assert_eq!(&p[1..4],b"PNG");}
#[test] fn rejects_non_dicom(){assert!(vitrea_core::parse(b"hello world hello").is_err());}
#[test] fn metadata_exports(){let d=vitrea_core::parse(&vitrea_core::synthetic_oct(16,16)).unwrap();
 assert!(d.metadata_json().contains("Modality"));assert!(d.metadata_csv().contains("PixelSpacing")||d.metadata_csv().contains("Modality"));}
#[test] fn strict_validation(){let d=vitrea_core::parse(&vitrea_core::synthetic_oct(16,16)).unwrap();
 let v=vitrea_core::validate(&d,true);assert!(v.errors.is_empty(),"{:?}",v.errors);
 assert!(v.warnings.iter().any(|w|w.contains("PixelSpacing")));}
#[test] fn od_os_and_longitudinal(){let d=vitrea_core::parse(&vitrea_core::synthetic_oct(8,8)).unwrap();
 let (r,l,u)=vitrea_core::pair_od_os(&[d.clone()]);assert_eq!((r.len(),l.len(),u.len()),(1,0,0));
 assert_eq!(vitrea_core::longitudinal_order(&[d]),vec![0]);}
#[test] fn measure_no_spacing_no_mm(){let d=vitrea_core::parse(&vitrea_core::synthetic_oct(8,8)).unwrap();
 let (px,mm)=vitrea_core::measure_distance(&d,(0.0,0.0),(3.0,4.0));assert_eq!(px,5.0);assert!(mm.is_none());}

#[test] fn rle_roundtrip_16bit_multiframe(){
 let vol=vitrea_core::parse(&vitrea_core::synthetic_oct_volume(3,32,48,"R")).unwrap();
 let frames:Vec<Vec<u8>>=(0..3).map(|i|vitrea_core::encode_rle(&vol.frame_raw(i).unwrap(),32,48,1,16)).collect();
 let dcm=vitrea_core::encapsulated_dicom("1.2.840.10008.1.2.5",&frames,32,48,1,16,"MONOCHROME2","R");
 let d=vitrea_core::parse(&dcm).unwrap();
 assert_eq!(d.frames(),3); assert!(d.is_encapsulated());
 for i in 0..3 { assert_eq!(d.frame_raw(i).unwrap(),vol.frame_raw(i).unwrap()); }
 // anonymise decodes to uncompressed and stays readable
 let a=vitrea_core::parse(&vitrea_core::anonymise(&d)).unwrap();
 assert_eq!(a.text(0x0010,0x0010),"ANONYMOUS"); assert_eq!(a.frame_raw(2).unwrap(),vol.frame_raw(2).unwrap());
}
#[test] fn jpeg_lossless_16bit_roundtrip(){
 let px:Vec<u16>=(0..64*48).map(|i|((i*37)%60000) as u16).collect();
 let jpg=vitrea_core::encode_jpeg_lossless_gray16(&px,48,64);
 let dcm=vitrea_core::encapsulated_dicom("1.2.840.10008.1.2.4.70",&[jpg],48,64,1,16,"MONOCHROME2","L");
 let d=vitrea_core::parse(&dcm).unwrap();
 let raw=d.frame_raw(0).unwrap();
 let got:Vec<u16>=(0..px.len()).map(|i|u16::from_le_bytes([raw[2*i],raw[2*i+1]])).collect();
 assert_eq!(got,px);
}
#[test] fn jpeg_baseline_8bit_decodes(){
 let jpg:Vec<u8>=vec![255,216,255,224,0,16,74,70,73,70,0,1,1,0,0,1,0,1,0,0,255,219,0,67,0,3,2,2,2,2,2,3,2,2,2,3,3,3,3,4,6,4,4,4,4,4,8,6,6,5,6,9,8,10,10,9,8,9,9,10,12,15,12,10,11,14,11,9,9,13,17,13,14,15,16,16,17,16,10,12,18,19,18,16,19,15,16,16,16,255,192,0,11,8,0,24,0,32,1,1,17,0,255,196,0,31,0,0,1,5,1,1,1,1,1,1,0,0,0,0,0,0,0,0,1,2,3,4,5,6,7,8,9,10,11,255,196,0,181,16,0,2,1,3,3,2,4,3,5,5,4,4,0,0,1,125,1,2,3,0,4,17,5,18,33,49,65,6,19,81,97,7,34,113,20,50,129,145,161,8,35,66,177,193,21,82,209,240,36,51,98,114,130,9,10,22,23,24,25,26,37,38,39,40,41,42,52,53,54,55,56,57,58,67,68,69,70,71,72,73,74,83,84,85,86,87,88,89,90,99,100,101,102,103,104,105,106,115,116,117,118,119,120,121,122,131,132,133,134,135,136,137,138,146,147,148,149,150,151,152,153,154,162,163,164,165,166,167,168,169,170,178,179,180,181,182,183,184,185,186,194,195,196,197,198,199,200,201,202,210,211,212,213,214,215,216,217,218,225,226,227,228,229,230,231,232,233,234,241,242,243,244,245,246,247,248,249,250,255,218,0,8,1,1,0,0,63,0,252,244,240,70,155,254,175,229,244,175,160,60,17,166,255,0,171,249,125,43,232,15,4,105,191,234,254,95,74,250,3,193,26,111,250,191,151,210,191,42,188,17,166,255,0,171,249,125,43,232,15,4,105,191,234,254,95,74,250,3,193,26,111,250,191,151,210,190,128,240,70,155,254,175,229,244,175,202,175,4,105,191,234,254,95,74,250,3,193,26,111,250,191,151,210,190,128,240,70,155,254,175,229,244,175,160,60,17,166,255,0,171,249,125,43,255,217];
 let dcm=vitrea_core::encapsulated_dicom("1.2.840.10008.1.2.4.50",&[jpg],24,32,1,8,"MONOCHROME2","R");
 let d=vitrea_core::parse(&dcm).unwrap();
 let f=d.frame8().unwrap(); assert_eq!(f.len(),32*24);
 // gradient increases with x (lossy: check broad trend, not exact pixels)
 let left:f64=(0..24).map(|y|f[y*32+2] as f64).sum::<f64>()/24.0;
 let right:f64=(0..24).map(|y|f[y*32+29] as f64).sum::<f64>()/24.0;
 assert!(right>left+40.0,"left {left} right {right}");
}
#[test] fn volume_bscan_thickness_enface(){
 let d=vitrea_core::parse(&vitrea_core::synthetic_oct_volume(5,64,80,"L")).unwrap();
 assert_eq!(d.frames(),5);
 assert_eq!(d.frame8_at(4).unwrap().len(),64*80);
 assert!(d.frame8_at(5).is_err());
 let (vals,w,h,img)=d.thickness_map().unwrap();
 assert_eq!((w,h,img.len()),(80,5,400));
 let centre=vals[2][40].unwrap(); let edge=vals[2][2].unwrap();
 assert!(centre>edge,"centre {centre} edge {edge}"); // synthetic foveal thickening
 let (ew,eh,enface)=d.enface_projection().unwrap(); assert_eq!((ew,eh,enface.len()),(80,5,400));
 let (ow,oh,orth)=d.orthogonal_slice(40).unwrap(); assert_eq!((ow,oh,orth.len()),(5,64,320));
 let csv=d.thickness_csv().unwrap(); assert!(csv.contains("thickness_um")); assert!(csv.contains("NOT retinal"));
 assert!(d.volume_json().unwrap().contains("\"frames\":5"));
}
#[test] fn unsupported_jpeg2000_reported_not_misdecoded(){
 let dcm=vitrea_core::encapsulated_dicom("1.2.840.10008.1.2.4.90",&[vec![0,1,2,3]],8,8,1,16,"MONOCHROME2","R");
 let d=vitrea_core::parse(&dcm).unwrap();
 let e=d.frame_raw(0).unwrap_err().to_string(); assert!(e.contains("JPEG 2000"),"{e}");
 let v=vitrea_core::validate(&d,false); assert!(!v.errors.is_empty());
}

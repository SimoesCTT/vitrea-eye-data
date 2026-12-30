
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

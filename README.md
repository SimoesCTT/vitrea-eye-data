# Vitrea — vendor-neutral ophthalmic eye-data viewer/converter

Offline Rust GUI + CLI + Android. Open DICOM OCT / fundus / visual-field
files from any vendor, view, inspect metadata, anonymise, and batch-export
PNG / JSON / CSV / anonymised DICOM. Your data, freed from vendor lock-in.

**No diagnosis.** Vitrea is a viewer/converter for research, teaching,
migration and record portability. It makes no diagnostic, screening or
treatment claim and is not a medical device.

## Features (v1.0.0)
- DICOM Part 10 parser (Explicit/Implicit VR Little Endian, uncompressed
  8/16-bit PixelData, MONOCHROME1/2 windowing, RGB fundus)
- GUI image view, metadata, one-click PNG / JSON / anonymised DICOM export
- CLI: `info`, `metadata [--csv]`, `export-png`, `anonymise`, `batch`, `demo`
- Anonymisation: patient name/ID/birthdate/sex/age, accession, institution,
  referring physician, dates and study ID removed/replaced; UIDs re-rooted
  by hash. Always verify anonymisation against your own policy before sharing.
- Android app: open DICOM via file picker, view image + metadata, offline,
  no internet permission.
- Synthetic OCT demo generator (no patient data) for evaluation.

## Limits (honest)
Compressed/encapsulated PixelData (JPEG/JPEG2000/RLE), proprietary vendor
formats (.OPT, .e2e, .fda etc.) and Big Endian are not supported in v1.
Documented DICOM only — no reverse-engineered proprietary parsers.

## Price
US$99 personal / US$499 clinic-research, one-time download on Payhip.
No refunds. Support amexsimoes@gmail.com

Source-Available Licence 1.0 — see LICENSE. Linux distributions may not
package/redistribute without written permission.

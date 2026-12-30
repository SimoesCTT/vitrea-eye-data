# Vitrea — vendor-neutral ophthalmic eye-data viewer/converter

Offline Rust GUI + CLI + Android. Open DICOM OCT / fundus / visual-field
files from any vendor, view, inspect metadata, anonymise, and batch-export
PNG / JSON / CSV / anonymised DICOM. Your data, freed from vendor lock-in.

**No diagnosis.** Vitrea is a viewer/converter for research, teaching,
migration and record portability. It makes no diagnostic, screening or
treatment claim and is not a medical device.

## Features (v1.2.0)
- DICOM Part 10 parser (Explicit/Implicit VR Little Endian, uncompressed
  8/16-bit PixelData, MONOCHROME1/2 windowing, RGB fundus)
- Compressed PixelData (v1.2): JPEG Baseline/Extended/progressive and
  8-bit lossless (zune-jpeg, pure Rust), predictive lossless JPEG SOF3
  up to 16-bit (in-tree decoder — the usual OCT lossless case), and
  DICOM RLE Lossless. Encapsulated fragments with Basic Offset Table;
  anonymised export is always decoded uncompressed DICOM.
- Multi-frame OCT volume (v1.2): B-scan browser (`frames`,
  `export-frame`, `export-volume` = all B-scans + en-face mean projection
  + orthogonal centre slice + thickness map/CSV + volume.json),
  signal-band thickness estimate per A-scan column (px, and µm only when
  PixelSpacing is present and sane). NOT retinal layer segmentation.
- Synced OD/OS GUI (v1.2): side-by-side right/left eyes, one B-scan
  slider drives both, thickness-map panel per eye.
- GUI image view, metadata, one-click PNG / JSON / anonymised DICOM export
- CLI: `info`, `metadata [--csv]`, `export-png`, `anonymise`, `batch`, `demo`,
  `demo-volume`, `demo-rle`, `demo-jpeg-lossless`, `frames`, `export-frame`,
  `export-volume`, `thickness`, `validate`, `pair`, `longitudinal`,
  `export-bundle`
- Anonymisation: patient name/ID/birthdate/sex/age, accession, institution,
  referring physician, dates and study ID removed/replaced; UIDs re-rooted
  by hash. Always verify anonymisation against your own policy before sharing.
- Android app: open DICOM via file picker, B-scan slider for multi-frame
  uncompressed volumes, view image + metadata, offline, no internet
  permission. (Compressed JPEG/RLE decoding is desktop/CLI in v1.2.)
- Synthetic OCT demo generator (no patient data) for evaluation.

## Limits (honest)
JPEG-LS and JPEG 2000 are different codecs from JPEG and are not
supported yet — such files are reported by name, never mis-decoded.
Extended 12-bit DCT JPEG, proprietary vendor formats (.OPT, .e2e, .fda
etc.) and Big Endian are not supported. Documented DICOM only — no
reverse-engineered proprietary parsers. Thickness is a threshold
signal-band estimate, not retinal segmentation.

## Price
US$99 personal / US$499 clinic-research, one-time download on Payhip.
No refunds. Support amexsimoes@gmail.com

Source-Available Licence 1.0 — see LICENSE. Linux distributions may not
package/redistribute without written permission.

## v1.1 hardening (Grok review)
- Strict SOP validation: Ophthalmic Photography, Tomography (OCT), Visual
  Field, Axial Measurements/Keratometry biometry (`vitrea validate --strict`)
- OD/OS pairing synced by ImageLaterality (`vitrea pair dir`) - unknown
  laterality is reported, never assumed
- Longitudinal ordering by study date (`vitrea longitudinal dir`), undated last
- Manual annotations JSON sidecar; distance in mm ONLY when PixelSpacing
  present and sane, otherwise pixels only (spacing pitfall)
- Anti-lock-in export bundle: PNG + JSON + CSV + anonymised DICOM + README
- Pitfalls stated: spacing, ID anonymisation verify-yourself,
  regulatory no-diagnosis notice in every bundle

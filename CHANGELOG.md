# Changelog

All notable changes to this project are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/), and the
project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Python API (`jixelli.metadata` and top-level `read_metadata`,
  `read_metadata_path`, `rewrite_metadata`, `rewrite_metadata_path`,
  `strip_metadata`, `strip_metadata_path`, `has_foreign_icc`,
  `has_foreign_icc_path`, `create_sidecar`) wrapping `metagambar`, with
  `Metadata`, `Tag`, `Diagnostic`, `Rational`, `TagSelector`, `Edit`
  (including `Edit.clear_all()` and `Edit.clear_except(...)`), `EditPlan`,
  `ReadOptions`, `WriteOptions`, `WriteReport`, `WriteResult`, enums
  (`MetadataGroup`, `MetadataByteOrder`, `SidecarFormat`, `EditOutcome`,
  `KeepIcc`), `preserve_timestamps` on `rewrite_path`/`strip_path`, and
  `MetadataError` exception subclasses.
- `metagambar` adds `Edit::ClearAll` and `Edit::ClearExcept(Vec<TagSelector>)`
  to strip all writable metadata across JPEG, TIFF, PNG/APNG, GIF, WebP,
  JP2, JXL, HEIF/AVIF, FLIF, Netpbm, and sidecars while optionally retaining
  selected blocks or tags.
- `metagambar` closes out Milestone 2 format variant and alias parity with
  ExifTool 13.64: WebP `VP8 ` and `VP8L` dimensions yield priority to `VP8X`,
  `File:Comment` takes `Priority => 0` across JPEG, GIF, Netpbm and J2C `CME`
  segments (handling J2C Latin and binary registration codes), JPEG XL
  preserves non-zero 4-byte EXIF offset prefixes when rewriting `Exif` boxes,
  `metagambar` recognizes `.mpo` path aliases as `MPO`, sidecar reads build EXIF
  and IPTC composites, and EXIF optics composites match ExifTool's `ToFloat`
  and Euclidean diagonal rounding (`BPG` composites match without exclusions).
- `metagambar` aligns TIFF directory and carrier metadata precedence with
  ExifTool 13.64: reads, replaces and deletes multi-directory `ICC_Profile`
  entries (`0x8773`) and numbered Photoshop `0x040f` profiles, reads and edits
  Photoshop IRB `0x0424` XMP resources in classic TIFF, applies XMP `Avoid`
  and `PRIORITY` read precedence rules, and resolves XMP/ICC precedence
  after extracting trailing MIE blocks.
- `metagambar` supports `-Trailer:All=` deletion on classic TIFF, preserves
  empty IPTC entries in AFCP and FotoStation when all datasets are deleted,
  keeps unpadded PhotoMechanic trailers untouched on no-op edits, refuses
  rewriting files where another trailer follows OnePlus (matching ExifTool),
  reads Vivo `HDRImage` alongside `JSONInfo`, and reads additional Samsung
  trailer tags (`EmbeddedVideoOffsetSize`, `SamsungMotionPhotoVersion`,
  `MotionPhotoAutoPlayVideo`, and unknown `SamsungTrailer_0xXXXX` entries).
- `metagambar` reads `jumb` and Brotli-compressed `jumb` JUMBF boxes in
  JPEG 2000 and JPEG XL containers, and preserves them when rewriting
  other metadata.
- `metagambar` streams coded SlimHEIF payloads when editing metadata,
  including images larger than the metadata budget.
- `metagambar` writes SlimHEIF header orientation alongside the EXIF copy
  on unqualified edits. `Group::Mini` selects the header alone.
- `metagambar` reports unreadable compressed HEIF metadata and
  preserves its bytes when rewriting the other metadata in item-based
  HEIF and SlimHEIF.
- `metagambar` matches ExifTool's directory collision handling when
  reading EXIF and XMP items in HEIF.
- `metagambar` reads and edits XMP and IPTC copies in later classic TIFF
  directories. The main IPTC block and the last matching XMP value follow
  ExifTool's read precedence. Multiple IPTC resources in a Photoshop
  block are numbered and edited independently in TIFF and JPEG.
- `metagambar` edits FotoStation and PhotoMechanic soft-edit fields and
  removes AFCP, FotoStation, PhotoMechanic and Vivo trailers in JPEG and
  TIFF. Displaced AFCP offsets are recovered on read and repaired on write.
- `metagambar` reads pixel aspect ratio and clean aperture from HEIF and
  AVIF image properties.
- `metagambar` reads every group of an MIE trailer as the reference does:
  document, location, GPS, image, preview, thumbnail, audio, video, camera,
  lens and flash groups, unknown groups and tags, units, localized strings,
  every MIE number and string format, compressed groups and stacked
  documents. The main group's type is folded into `MIMEType`, and MIE values
  feed the `Aperture`, `ShutterSpeed`, `LightValue` and `GPSPosition`
  composites with the reference's precedence.
- `Diagnostic::location` names the group the reference files a warning
  under, such as `MIE-Doc`.
- `metagambar` writes MIE tags in JPEG and TIFF trailers as the reference
  does: `Group::Mie` tags and unqualified MIE names are set, shifted,
  edited by list item and removed in every group of every stacked
  document, with units, languages and the reference's string encodings.
  Missing groups are created and emptied ones dropped, and `MIE:All`
  removal drops the trailer. Stacked MIE documents, which were refused,
  are rewritten.
- `metagambar` reads Google trailer payloads from the depth-map device
  container as well as the photo container, names depth and confidence maps
  and other items as the reference does, and warns about unhandled types.
  Item lengths and padding are matched to items as the reference matches
  them.
- `metagambar` reads Word documents in compound files: the FIB header, the
  document properties, comment authors and save history, each embedded
  document under its own document number as the reference numbers them.
  FLA and Scene7 VNT `Contents` streams, VNT embedded images and their
  positions, and Revit `BasicFileInfo` set the file type as the reference
  does.
- `metagambar` restores original metadata group names when reading ExifTool
  RDF/XML exports.
- `metagambar` associates HEIF and AVIF item properties with their image
  subdocuments, including auxiliary image type and spatial extent.
- `metagambar` exposes EXIF and XMP items belonging to secondary HEIF and
  AVIF images as subdocuments.
- `metagambar` reads and removes JUMBF chunks in PNG, APNG and WebP.
- `metagambar` reads nested JUMBF metadata from GIF and SVG and can remove the
  JUMBF application extension from GIF.
- `metagambar` reads MIDI control fields and extracts embedded MIDI songs
  from GIF application extensions.
- `metagambar` reads JUMBF and C2PA metadata from JPEG APP11, including
  fragmented boxes, nested manifests, JSON and CBOR fields, and embedded
  binary data. `ReadOptions::extract_jumbf_blocks` exposes the assembled box.
- `metagambar` reads the uncommon JPEG APP segments ExifTool reads: AVI1
  and Ocad (APP0), the APP2 URN, previews split over APP2 or APP3 to APP5,
  JPS (which makes the file type JPS), Scalado, NITF, Toshiba's EPPIM
  PrintIM, SPIFF, the PhotoStudio Unicode comment, Apple's AROT gain curve,
  JPEG-HDR, Ducky, Adobe_CM, Adobe (APP14) and GraphicConverter's quality.
- `metagambar` reads CIPA stereo still image (Stim, APP3) and Media
  Jukebox (APP9) segments in JPEG.
- `metagambar` writes empty XMP structures and the fields of structures
  without a namespace (`mwg-rs` region extensions, `ImageRegion`,
  `Pantry`) as ExifTool does, picking those fields from any XMP tag of
  the name, and drops base64 XMP numbers too short for their type.
- `metagambar` reads the FlashPix streams a JPEG carries in APP2 and
  APP4 `FPXR` segments, and the FlashPix image property sets (image info,
  contents, extension list, data objects, transforms, operations, global
  info, subimage header, screen nail) in FPX files, with ExifTool's
  warnings and its `PreviewImage` from the screen nail or Fuji preview.
- `metagambar` builds ExifTool's derived optics composites
  (`ScaleFactor35efl`, `FocalLength35efl`, `CircleOfConfusion`, `DOF`,
  `FOV`, `HyperfocalDistance`, `LightValue`), the GPS composites
  `GPSDateTime`, `GPSDestLatitude` and `GPSDestLongitude`, and the XMP
  composites (`Flash` and the GPS reference letters), and lists all
  composites in ExifTool's order. `GPSAltitude` is cut to tenths and
  GPS coordinates take N/S/E/W from their sign, as in ExifTool.

- `metagambar` reads damaged EXIF as ExifTool does: a bad entry, offset or
  directory is skipped with ExifTool's warning instead of losing the whole
  block, a repeated warning is reported once with ` [xN]`, and garbage
  before the `Exif` header of APP1 is accepted. Writes still refuse
  damaged EXIF.

- `metagambar` names and converts every tag of ExifTool's EXIF and GPS
  tables, generated from them: the remaining print conversions (lookups,
  bit fields, `LensInfo`, `Flash`, `GPSAltitude` and more), the Windows XP
  tags, `Copyright` with its editor's notice, the formats ExifTool forces on
  some tags, and absolute file offsets for every offset tag. It also reads
  the PrintIM block (`PrintIMVersion`, and its numbered values with unknown
  tags) and an interop directory linked from IFD0 or IFD1.

- `metagambar` takes `Edit::add_items` and `Edit::remove_items` for XMP
  lists and single values, including the XMP copy of an IPTC name, as
  ExifTool's `-TAG+=VALUE` and `-TAG-=VALUE` do.

- `metagambar` shifts single XMP numbers and dates with `Edit::add_items`,
  and XMP dates with `Edit::remove_items`, as ExifTool's `-TAG+=` and
  `-TAG-=` do.

- `metagambar` extracts every MPF image of a JPEG, as ExifTool does with
  `-b`: the first large thumbnail is `PreviewImage`, the others `MPImage2`,
  `MPImage3`, ... An image outside the file is skipped, and MPF images now
  count against `max_metadata_bytes` like other metadata.

- `metagambar` joins JPEG ICC profile chunks as ExifTool does: sets with a
  missing or zero count are still read, with ExifTool's warnings, and a
  set whose chunks disagree on the total is refused.

- `metagambar` reads the OnePlus JPEG trailer (`JSONInfo`, `Device`, and
  `OnePlusTrailerLen` with unknown tags) and finds the trailers before it.
  Writes copy it, and every trailer before it, unchanged, as ExifTool does.

- `metagambar` applies the remaining XMP conversions as ExifTool does: GPS
  coordinates in degrees with N/S/E/W (IPTC Extension, DJI, Google Device),
  Unix and PDF dates, the Nikon `ast` base64 numbers, `ColorSpace`,
  `ExposureCompensation`, `FNumber`, Apple pixel formats and the HDR gain
  map version. These were read as raw values before.

- `metagambar` applies EXIF, ICC profile and XMP edits to the `Meta` group
  of an MIE trailer behind a JPEG or TIFF too, creating the blocks it
  lacks, as ExifTool does. Before, only IPTC was written there.

- `metagambar` writes whole XMP structures as one value (`Value::Struct`, or
  a list of them for a list of structures): a set replaces the structures,
  an added item goes after the last one, and a removed item deletes the
  structures whose fields all match, as ExifTool does. Unknown fields are
  skipped with ExifTool's warning; empty structures are refused.

- `metagambar` writes flattened XMP structure fields such as `CreatorCity`
  or `HistoryAction` inside their structures, and repairs wrong list types
  and tag ID case at each structure level, as ExifTool does. A name whose
  XMP namespaces are all avoided is written in each of them.

- `metagambar` shifts the alternative of a lang-alt XMP tag in the edited
  language, and an explicit `-x-default` alternative is edited alone, as in
  ExifTool. Without a language, the shift replaces the whole tag.

- `metagambar` takes `Edit::add_items` and `Edit::remove_items` for EXIF:
  numbers and dates shift, GPS coordinates and APEX values shift in degrees
  and f-numbers as ExifTool does, and `-=` deletes or replaces a matching
  value.

- `metagambar` compresses PNG and FLIF metadata with pure-Rust deflate
  instead of the system zlib. The bytes can differ from ExifTool's; the
  inflated content is the same.

- `metagambar` reads and writes the IPTC in JPEG and TIFF MIE trailers,
  compressed or not. An IPTC edit adds it to an MIE trailer, creating the
  `Meta` group if needed, as ExifTool does.

- `metagambar` adds and removes single IPTC list items with
  `Edit::add_items` and `Edit::remove_items`, matching ExifTool's
  `-TAG+=VALUE` and `-TAG-=VALUE`.

- `metagambar` reads ICC chromaticities, coding-independent color points,
  colorant tables and metadata dictionaries. Unknown ICC elements are
  available with `ReadOptions::unknown_tags`.

- `metagambar` accepts IPTC display labels on writes and resolves `now`
  in IPTC date and time fields.
- `metagambar` can set or remove Photoshop's IPTC digest in JPEG and TIFF
  files. Set `IPTCDigest` to `new` or `old` to hash the edited or original
  IPTC block.

- `metagambar` reads Panasonic, Olympus, Sigma, Kodak and Minolta MakerNotes
  in JPEGs, including Olympus text metadata and nested directories.
- `metagambar` reads Pentax MakerNotes in JPEGs, including K10D exposure,
  lens, battery and shutter count information.
- `metagambar` reads Nikon MakerNotes in JPEGs, including encrypted lens and
  white-balance data in the D2Hs and the preview directories in the D2Hs and D70.
- `metagambar` reads Sony JPEG MakerNotes from early Cyber-shot cameras and
  extracts the text blocks in SONY PIC notes.
- `metagambar` reads DNG files: the DNG tags, the reduced-resolution
  previews, and the camera's maker notes that the DNG converter kept. It
  writes EXIF, XMP, IPTC and ICC metadata in DNG files that carry only maker
  notes as private data.
- `metagambar` reads Canon CR3 files: the EXIF, GPS and Canon maker notes
  in Canon's box, the compressor version, the thumbnail, and the XMP.
  The movie and track structure is not read yet.
- `metagambar` reads Canon CRW files: the CIFF records and the Canon maker
  note tables inside them, and the XMP in a CanonVRD trailer. Canon EV
  values (FlashExposureComp and others) are now converted as ExifTool
  does, and Aperture, ShutterSpeed and ImageSize also come from maker-note
  tags when EXIF lacks them.
- `metagambar` reads Minolta MRW files: the EXIF and maker notes, and the
  raw image dimensions, white balance and image settings segments.
- `metagambar` reads FujiFilm RAF files: the RAF header and raw image
  directories, the EXIF in the JPEG preview, and the preview itself. EXIF
  Make, Model and Copyright drop trailing blanks as ExifTool does, and the
  FujiFilm serial number and white balance fine tune are printed.
- `metagambar` reads Panasonic RW2 files, their raw-specific tags and the
  metadata of the embedded JPEG preview; RW2 writes are refused for now.
  EXIF prints GainControl, SubjectDistanceRange, SensitivityType and
  FocalLengthIn35mmFormat as ExifTool does and trims trailing blanks from
  Software.
- `metagambar` reads Phase One IIQ files and their maker notes, EXIF
  `Rating`, and rebuilds uncompressed thumbnails and previews as
  ThumbnailTIFF and PreviewTIFF.
- `metagambar` reads Nikon NEF files, including Nikon Capture data, and
  builds the SubSec date composites and Nikon's AutoFocus and LensSpec. EXIF
  CFAPattern is decoded and UserComment drops trailing blanks as ExifTool
  does.
- `metagambar` reads and writes Canon CR2 files, numbers the IFDs after IFD1
  as IFD2, IFD3 and so on, names TIFF-based RAW files by their extension, and
  keeps unknown data after the TIFF structure when it rewrites a TIFF.
- `metagambar` reads Canon custom functions and the EOS 20D and 350D file
  number.
- The `metagambar` Rust crate reads JPEG and EXIF metadata and edits standard
  EXIF tags in JPEG files.
- `metagambar` reads Photoshop resources and IPTC from JPEG APP13, including
  `CurrentIPTCDigest` and the stale-digest warning.
- `metagambar` sets and removes IPTC datasets in JPEG files, creating the
  APP13 segment when needed, and builds the IPTC date/time composites.
- `metagambar` reads ICC profiles from JPEG APP2, including the header,
  measurement and viewing conditions and localized descriptions.
- `metagambar` embeds, replaces and deletes the `ICC_Profile` block in JPEG
  files, and `WriteReport::warnings` reports write warnings such as the ICC
  deletion warning.
- `metagambar` reads XMP from JPEG APP1, including UTF-16 packets, extended
  XMP, lists and structures (`Value::Struct`), and `Tag::location` names the
  family 1 group such as `XMP-dc`.
- `metagambar` sets and removes XMP properties in JPEG files, including lists,
  lang-alt languages and extended XMP, and `WriteOptions::xmp_toolkit` sets
  the toolkit name it writes.
- `metagambar` reads and rewrites XMP sidecar files through `read` and
  `rewrite`, and `create_sidecar` writes a new one.
- `metagambar` reads TIFF and BigTIFF files, with the XMP, IPTC, Photoshop
  resources and ICC profile stored in IFD0, and prints `SubfileType`,
  `PhotometricInterpretation`, `PlanarConfiguration` and `Predictor`.
- `metagambar` edits EXIF and XMP tags in TIFF files, writing the directories and
  then the image strips or tiles the way ExifTool lays them out.
- `metagambar` edits IPTC datasets and embeds, replaces or deletes the ICC
  profile in TIFF IFD0.
- `metagambar` reads WebP headers and edits embedded EXIF, XMP and ICC profiles
  while copying image chunks verbatim.
- `metagambar` reads PNG and APNG metadata and edits PNG text, EXIF, XMP,
  IPTC and ICC blocks without re-encoding image data.
- `metagambar` reads metadata from BMP, DIB, ICO, CUR and PCX images.
- `metagambar` edits PNG density, modification time, gamma, sRGB intent and ICC profile names.
- `metagambar` rewrites legacy EXIF, APP1, XMP and ICC raw profiles in PNG.
- `metagambar` reads headers in Digital Picture Exchange files and embedded metadata in ImageMagick MIFF.
- `metagambar` reads PaintShop Pro image, creator and EXIF blocks.
- `metagambar` reads WordPerfect Graphics records and physical dimensions.
- `metagambar` reads XISF headers and extracts their XML and inline data.
- `metagambar` reads the image properties and embedded metadata of GIMP XCF files.
- `metagambar` reads typed OpenEXR header attributes and embedded EXIF and XMP.
- `metagambar` reads BPG, PGF and Radiance HDR metadata, including embedded BPG and PGF blocks.
- `metagambar` reads and edits JPEG XR metadata, preserving the coded image and alpha streams.
- `metagambar` reads and edits JNG and MNG metadata, preserving coded image chunks.
- `metagambar` reads and edits FLIF EXIF, XMP and ICC metadata.
- `metagambar` reads PBM, PGM and PPM metadata and edits Netpbm comments.
- `metagambar` reads GIF metadata and edits comments, XMP and ICC extensions
  while preserving GIF image and animation blocks.
- `metagambar` reads GeoTIFF keys and copies GeoTIFF directory and parameter blocks.
- `metagambar` reads JPEG 2000 resolution and XML tags and edits color specification and XML boxes.
- `metagambar` reads JPEG 2000 and JPEG XL codestream headers, edits metadata
  in both boxed formats, and can wrap a JPEG XL codestream when requested.
- `metagambar` reads AVIF HDR content light levels.
- `metagambar` reads HEIF and AVIF item metadata, edits HEIF EXIF and XMP
  items, and rewrites EXIF, XMP and ICC blocks in SlimHEIF.
- `metagambar` reads and edits EXIF, EXV and ICC sidecars. The new
  `create_sidecar_as` API selects the metadata-only output format.
- `metagambar` reads SVG and INX metadata and preserves the RDF/XML layout
  when editing a standalone RDF packet. SVG and INX writes return a refusal.
- `metagambar` reads UTF-16 and UTF-32 XMP sidecars, recognizes leading XML
  comments, and preserves the UTF-8 BOM when rewriting a wrapperless packet.
- `metagambar` preserves strips and tiles from later TIFF pages when
  rewriting metadata.
- `metagambar` reads HEIF and AVIF codec and color descriptors for the
  primary image item.
- `metagambar` reads ICC, EXIF, XMP and Pascal-string names in Photoshop
  image resources.
- Removing the last XMP property from a Brotli-compressed JPEG XL packet
  writes the empty stream used by ExifTool.
- `metagambar` reads TIFF SubIFD arrays and chains and updates their strip and tile offsets
  when rewriting classic TIFF metadata.
- `metagambar` streams large TIFF image data during metadata rewrites and
  reads BigTIFF directories at 64-bit offsets.
- TIFF IPTC edits also update IPTC stored inside an existing Photoshop resource.
- `metagambar` reads the background, loop count and duration of animated WebP.
- `metagambar` prints floating point values and `Megapixels` the way ExifTool
  does (`%.15g`, and six decimals below 0.001).
- `metagambar` reads an IPTC integer dataset longer than eight bytes as text
  when it is printable, as ExifTool does.
- `metagambar` reads AFCP, FotoStation and PhotoMechanic JPEG trailers, with
  their IPTC as `IPTC2`, `IPTC3`, ..., and writes an AFCP trailer again at its
  new offset when the header changes size.
- `metagambar` edits IPTC in AFCP and FotoStation JPEG trailers, reads AFCP
  thumbnails and previews, and can delete JPEG trailer data with `Trailer:All`.
- `metagambar` reads Vivo JPEG trailer JSON and HDR previews.
- `metagambar` reads Samsung JPEG trailer media, repairs QDIO audio offsets,
  and follows compound trailer boundaries through MIE and Canon VRD blocks.
- `metagambar` reads Google JPEG trailer payloads described by XMP and reports
  truncated or missing gain-map images.
- `metagambar` removes the JPEG MPF index with `MPF:All` and preserves the
  secondary image bytes.
- `metagambar` reads the MPF index from JPEG APP2 as `Group::Mpf`, with the
  first large thumbnail as `PreviewImage`.
- `metagambar` copies data after the JPEG end-of-image marker instead of
  refusing the edit, and refuses only edits that would move a trailer that
  maker notes may point into or change bytes inside an MPF image.
- `metagambar` moves the JPEG MPF image offsets with their images when an
  edit resizes a segment after the MPF index. ExifTool copies the offsets
  unchanged and loses the images; offsets that point outside the file are
  still copied as they are.
- `metagambar` converts XMP `ShutterSpeedValue`, `ApertureValue` and
  `MaxApertureValue` from APEX units and prints exposure times as fractions.

### Fixed

- `metagambar` reports PSP as the file type for PaintShop Pro filename
  aliases, matching ExifTool.
- `metagambar` preserves ExifTool's word alignment after odd-length JPEG XR
  image data during metadata edits.
- `metagambar` uses the shortest valid header for JPEG XL codestream boxes
  during metadata edits, as ExifTool does.
- `metagambar` rejects edits to fragmented JPX files even when the requested
  tag is absent, matching ExifTool.
- `metagambar` upgrades GIF87a when adding metadata and repacks existing GIF
  comments on writes, matching ExifTool.
- `metagambar` reports late text and EXIF chunks as PNG during APNG rewrites,
  matching ExifTool's write diagnostics.
- `metagambar` prints unlisted values of XMP lookups whose ExifTool
  conversion passes them through (`ApproximateFocusDistance` and the
  `exif:Flash` booleans) as themselves instead of `Unknown (...)`.
- `metagambar` reads an IFD1 thumbnail stored past the EXIF segment from
  the file, keeps every byte of a JPEG comment (it no longer stops at a
  NUL) and prints invalid UTF-8 in it as `?`, as ExifTool does.
- `metagambar` prints an ICC header signature that ExifTool's lookup does
  not list (CMM type, platform, manufacturer, creator, class) as
  `Unknown (...)`, and an empty one as an empty string, as ExifTool does.
- `metagambar` reads QuickTime JPEG previews from PICT opcodes when
  `ReadOptions::unknown_tags` is enabled, including version 2 files with
  a 512-byte header.
- `metagambar` reads TIFF trailer metadata, edits IPTC in AFCP and FotoStation
  trailers, and relocates absolute trailer offsets when the TIFF grows or shrinks.
- `metagambar` decodes compound-document strings using the declared Windows,
  DOS or Mac code page when ExifTool supports it.
- `metagambar` can return nested XISF metadata alongside flattened tags.
- `metagambar` can read all parts of a multipart OpenEXR image and reports
  which part each tag came from. OpenEXR position, exposure and time-zone
  display values now match ExifTool for the covered attributes.
- `metagambar` edits IPTC inside PNG and APNG raw Photoshop profiles and
  preserves the other Photoshop resources.
- `metagambar` shifts single-value IPTC numbers, dates and times with item edits.
- `metagambar` displays PLUS media summary codes with their usage descriptions.
- `metagambar` reads color, pixel aspect ratio, gamma and field order from
  QuickTime Image File sample descriptions.
- `metagambar` edits IPTC and IPTC digests in each modern Photoshop APP13
  record in a JPEG and preserves any legacy Photoshop APP13 records.
- `metagambar` edits repeated metadata boxes in JPEG 2000 and JPEG XL.
  Repeated JPEG XL EXIF can be cleared and replaced in one edit.
- `metagambar` edits repeated WebP EXIF, XMP and ICC metadata and calculates
  the RIFF length from the chunks actually written.
- `metagambar` edits repeated FLIF and GIF metadata blocks independently.
  Repeated FLIF EXIF can be cleared, and GIF XMP with a NUL in the rewritten
  packet is refused as in ExifTool.
- `metagambar` writes PNG files with repeated XMP, IPTC or ICC chunks
  instead of refusing them, editing each chunk as ExifTool does. Repeated
  EXIF chunks can be cleared; other EXIF edits on them are still refused,
  as ExifTool fails on them too.
- `metagambar` no longer writes the EXIF copy of a PNG text name back into
  EXIF that the same edits clear.
- `metagambar` edits the EXIF, IPTC and XMP copies of a PNG text name
  given without a group, such as `Artist` or `Title`, as ExifTool does,
  instead of changing only the PNG text chunk.
- `metagambar` edits the XMP copy of a name without a group, such as
  `Make`, inside a legacy `Raw profile type xmp` PNG chunk, as ExifTool does.
- `metagambar` writes JPEG files with more than one EXIF segment instead of
  refusing them, editing every segment as ExifTool does. A delete of a tag
  that only a later segment held was reported absent before.
- `metagambar` reads and writes multi-segment EXIF in JPEG: a continuation
  segment is joined to the one before it instead of failing to parse, and
  EXIF over 64 KiB is split over several segments instead of failing with
  `ExifTooLarge`, whose message now names the 4 GiB TIFF offset limit.
- `metagambar` removes EXIF directories that a delete leaves with only
  mandatory tags, as ExifTool does, instead of keeping, for example, an
  IFD0 that holds nothing but `YCbCrPositioning`.
- `metagambar` decodes JIS-encoded EXIF `UserComment` and GPS text, guesses
  the byte order of UTF-16 comments without a byte order mark, and reads a
  comment with an unknown encoding header as text with ExifTool's
  `Invalid EXIF text encoding` warning instead of binary data.
- `metagambar` edits the existing XMP copy of a name given without a group
  when EXIF or IPTC takes the edit, as ExifTool does: `Artist=new` also
  changes an existing `XMP-tiff:Artist`, and a delete removes every copy.
  `Rating` and `RatingPercent` are now created in XMP; EXIF only gets them
  when it already has the tag.
- `metagambar` names unknown XMP tags as the reference does, keeping only
  ASCII word characters, and leaves empty items in lang-alt lists where an
  entry lacks that language.
- `metagambar` warns when an XMP resource value is not a valid URI and is
  written as a literal.
- `metagambar` resolves XMP `rdf:nodeID` blank nodes into the properties
  that reference them, when reading and when rewriting.
- `metagambar` reads XMP namespaces whose URI differs from the standard one
  only by version, warns when it fixes a URI's trailing slash, and writes the
  fixed URI instead of refusing the edit.
- `metagambar` joins XMP `LensSpecification` and `YCbCrSubSampling` lists
  before converting them, and prints XMP lens information as `24-70mm f/2.8`.
- `metagambar` names fields from other namespaces in the XMP `Pantry`,
  `ImageRegion` and region `Extensions` structures with their group, as
  `XMP-tiff:Orientation`, and converts them like the top-level tag.
- `metagambar` names the group of a repaired XMP tag as the reference does,
  `XMP-iptcCore` rather than `XMP-Iptc4xmpCore`.
- `metagambar` decodes XMP properties declared as base64 and exposes binary
  values as bytes.
- `metagambar` honors IPTC's UTF-8 charset declaration and uses Windows-1252
  by default for IPTC text.
- `metagambar` clears ExifIFD in TIFF images while preserving the image
  directories, GPS metadata, and raster bytes.
- `metagambar` reports unknown IPTC datasets from recognized records when
  `ReadOptions::unknown_tags` is enabled.
- `metagambar` uses the local time zone when writing IPTC times without
  an explicit offset. Set `WriteOptions::iptc_time_offset_minutes` for
  deterministic writes with a fixed offset.
- `metagambar` repairs incorrect property casing and RDF list types when
  editing simple XMP properties, and reports the repair in write warnings.

### Build

- **JXL**: Bump jixel to 0.5.15

## [0.0.5] - 2026-12-01

### Added

- **JPEG `threads`:** `encode_jpeg` / `JpegOptions` and `optimize_jpeg` / `JpegOptimizeOptions`
  now accept `threads` (`None` or `0` for auto, `1` for serial) to cap worker threads used when
  `progressive_search` evaluates scan scripts in parallel, producing bit-identical output faster
  on multi-core CPUs.

### Build

- **JPEG**: Bump jpegli-redux to 0.2.0 pin.
  This version has way more speed-up for some stuff which should encode faster (around 1.3-1.6x)

## [0.0.4] - 2026-11-30

### Added

- **JPEG `yuv`:** with RGB input, jpegli writes an RGB JPEG (component ids R, G, B) at
  `quality=100` on its own. `yuv=True` keeps YCbCr there, like cjpegli's `--yuv`. It cannot
  be combined with `rgb=True`.

### Changed

- **JPEG XL `progressive`:** it is now the shortcut for cjxl's `-p`: `qprogressive_ac`,
  `progressive_dc`, `group_order="center_first"` and `patches=False`, each of which still
  yields to an explicit value. The old meaning (shift-split AC passes, or the Squeeze
  transform for lossless) is the new `qprogressive_ac` option, so
  `progressive=True` now also writes a progressive DC frame and center-first groups.
- **jpegli:** Re-pin to commit `4f4283de4c8a9fa18069017cf5e0b96a7534d78a`

### Added

- **AVIF encoding (`libaom`):**
  - `quality` follows libavif 1.4.2: its `tune=iq` lookup table by default (60 is
    quantizer 30) and the linear map for other tunes, so the same quality gives
    the same size and score as `avifenc` (within about 1% on one photo).
  - `tiling` picks an automatic tile layout: `none` (default, best compression),
    `libavif` (what avifenc does by default) or `libaom` (libaom's auto tiles).
  - `encode_libaom(...)` and `LibaomOptions` encode through the vendored libaom
    v3.15.3 (`jixelli.__build_info__["libaom"]` reports the version). Colour
    conversion (BT.601, BT.709, BT.2020 or identity, full range) and the AVIF
    container are done in Rust (colour conversion through yuvutils-rs), with alpha, ICC, Exif, orientation and light
    level.
  - 8, 10 and 12-bit input in 4:2:0, 4:2:2 and 4:4:4 with `quality`, `speed`,
    `tune` (default `iq`, as in libavif; also `ssimulacra2`) and the main
    libaom tuning controls.
  - `LibaomError` is raised on encoder failure; unknown options raise
    `TypeError` and out-of-range values raise `ValueError`.
  - Building on x86-64 needs nasm.
- **AVIF encoding (`maroontree`):**
  - `encode_maroontree(...)` and `MaroontreeOptions` write AVIF from gray,
    gray+alpha, RGB and RGBA buffers at 8, 10 or 12 bits, with alpha, ICC,
    Exif, orientation, light level and colour signalling.
  - `codec="av2"` writes an experimental AV2 bitstream; the AV1-only options
    raise `ValueError` with it.
  - `MaroontreeError` is raised on encoder failure; unknown options raise
    `TypeError` and out-of-range values raise `ValueError`.
  - maroontree is pinned to a git revision.
  - Documentation in `docs/options.md`, `docs/formats.md`, `docs/quickstart.md`
    and `docs/how-it-works.md`.

## [0.0.3] - 2026-11-29

### Added

- **Lossless optimizers:**
  - `optimize_png(data, options=None, **overrides)` re-compresses an existing
    PNG with oxipng and returns the original when it cannot shrink. Every
    oxipng knob is available: `level`, `filters`, `interlace`,
    `optimize_alpha`, the four reductions, `idat_recoding`, `scale_16`,
    `strip`, `deflate` (`libdeflater` or `zopfli`), `compression`,
    `zopfli_iterations`, `fast_evaluation`, `timeout`,
    `max_decompressed_size` and `fix_errors`.
  - `optimize_jpeg(data, options=None, **overrides)` is the `jpegtran
    -optimize` equivalent: the quantized coefficients of an existing JPEG are
    rewritten with optimized Huffman tables and the smallest progressive
    script, so the decoded pixels do not change. Options cover
    `progressive_search`, `progressive_level`, `scan_script`,
    `optimize_huffman`, `restart_interval` and per-category marker copying
    (`keep_icc`, `keep_exif`, `keep_xmp`, `keep_comments`). Arithmetic-coded,
    12-bit and CMYK files are rejected.

## [0.0.2] - 2026-11-29

### Added

- **Metrics (`ssimu2-lite`):**
  - `ssimulacra2(reference, distorted, width, height, format=...)` scores two
    decoded RGB images (8-bit, 16-bit, or float) on the same scale `jixel`
    tunes for with `arbiter="ssimulacra2"`.
  - Documentation guide under `docs/metrics.md`.
- **JPEG encoding (`jhm17`):**
  - Pure-Rust JPEG encoder with rate-distortion optimized quantization,
    optional decoder-feedback polish (`greedy`, `trellis`, `trellis_greedy`),
    arithmetic coding (SOF9/SOF10), and standard/optimized/spectral
    progressive layouts.
  - Nine quantization table presets, per-component step tuning, adaptive
    chroma scaling, restart markers, and the usual JPEG marker set (ICC,
    Exif, custom APP segments, DPI).
  - `encode_jhm17(...)` and `Jhm17Options` with measured defaults: quality 90,
    the optimized progressive script, the improved detection model tables
    and RDO on.
  - `jixelli.pillow.encode_jhm17(image, ...)` derives the 8-bit layout from the
    image mode, and `format_from_image(image, jhm17=True)` reports it.
  - Documentation in `docs/options.md`, `docs/formats.md` and
    `docs/how-it-works.md`.
- **JPEG progressive scripts (`jpegli`):**
  - `scan_script` accepts a custom scan list (`(components, ss, se, ah, al)`
    tuples) and validates it before the encoder sees it.
  - `progressive_search` (`bool`, default `False`) runs mozjpeg's progressive
    scan-script search over the quantized DCT coefficients in the C++ bridge
    and keeps the smallest output, preserving identical pixels.

- **The JPEG encoder no longer reads uninitialised jpegli state.**
  jpegli-redux allocates its master struct without a constructor, so
  `chroma_subsampling_set_by_cli` held allocator garbage and
  `jpegli_set_distance` read it as a `bool` (undefined behaviour, caught by
  UBSan). The bridge now initialises the flag, and the quality-100 RGB switch
  resets the sampling factors to 1x1 instead of depending on that garbage
  value.

### Fixed

- **Automatic JPEG chroma subsampling is deterministic again.** jpegli-redux
  reads an uninitialised `chroma_subsampling_set_by_cli` flag, so the auto
  path could pick 4:2:0 or 4:4:4 per call (Windows was failing the pixel
  equality check in the scan-script search test). The bridge now always sets
  the sampling factors itself: 4:2:0 at distance 1.9 and above, 4:4:4 below.

### Changed

- **x86-64 builds use the AVX2 baseline** (Haswell, 2013+) through
  `.cargo/config.toml` (`-C target-feature=+avx2,+bmi1,+bmi2,+popcnt`).
  Wheels and local x86-64 builds therefore require AVX2; `jixel` and
  `ssimu2-lite` still dispatch their SIMD paths at runtime. `fma` stays out of
  the baseline because `jixel` 0.5.14 does not compile with it as a global
  target feature.
- **The `adobe_marker` option is gone.** The bridge now derives the APP14
  marker from the final colour space exactly like jpegli: CMYK, YCCK and
  RGB output write it, YCbCr and grayscale do not. `app_markers` still
  suppresses it because the caller owns the segment list.
- **jhm17 defaults now follow the q90-q100 measurements**: automatic chroma
  subsampling switches at quality 98 (4:2:0 up to q98, 4:4:4 above), and the
  quantization table switches at q98 too (improved detection tables below,
  `psnr_hvs` above, about 10% smaller at the same SSIMULACRA2).

## [0.0.1] - 2026-11-29

Initial release.

### Added

- **JPEG XL encoding (`jixel`):**
  - 24 interleaved pixel layouts: RGB, RGBA, grayscale, and gray-alpha at 8, 10,
    12, and 16 bits, `float32`, and half-float (`f16`), plus 8/16-bit CMYK.
  - Lossy VarDCT, modular lossless, near-lossless, and `encode_fast_lossless`
    modes, with quality specified via `quality` or butteraugli `distance`.
  - All seven `jixel` effort tiers (`ultra_fast` to `extra_slow`), progressive
    encoding, and coding tools (patches, glyph templates, splines, dots,
    ink/vector layers, crop frames, and learned rate modelling).
  - EXIF, XMP, and ICC metadata support with optional Brotli (`brob`) box
    compression, HDR signalling, film grain / photon noise synthesis, and
    ISO 21496-1 HDR gain maps (`jhgm`).
  - Lossless JPEG-to-JPEG XL transcoding (`transcode_jpeg_lossless`) with
    optional byte-exact reconstruction data.
- **JPEG encoding (`jpegli-redux`):**
  - 21 input layouts matching `libjpeg-turbo` colour spaces at 8-bit, 16-bit,
    and `float32` (alpha channels are accepted and dropped).
  - Rate control by libjpeg `quality`, butteraugli `distance`, `target_size` in
    bytes, or `psnr_target` search.
  - Chroma subsampling (`444`, `440`, `422`, `420`, or `auto`), high-quality RGB
    output, progressive scan levels, Huffman optimization, adaptive quantization,
    sharp YUV, Wasserstein quantization, and Annex K tables.
  - ICC profiles, CICP transfer function detection, custom `APPn` segments,
    DPI/density units, restart intervals, and JFIF/Adobe markers.
- **Python package & Pillow integration:**
  - Dict-based native extension (`jixelli._jixelli`) paired with a typed Python
    layer (`JxlOptions`, `JpegOptions`, `FastLosslessOptions`, `TranscodeOptions`,
    `GainMap`, `GainMapMetadata`, `StrEnum` choices, structured `EncodeError`
    subclasses, and `.pyi` stubs).
  - Optional `jixelli[pillow]` extra (`jixelli.pillow`) that infers pixel
    formats from `PIL.Image.Image` modes while keeping Pillow and NumPy imports
    lazy.
  - Zero-copy reads on read-only buffers (`bytes`, read-only NumPy arrays),
    single-copy handling for writable buffers, and GIL release during encoding
    for safe multithreading.
- **Wheels, documentation & CI:**
  - Prebuilt wheels (`cp312-abi3`, `cp314-cp314t`, `cp315-abi3.abi3t`) for
    Linux (`manylinux_2_28` and `musllinux_1_2`), macOS `arm64`, and Windows
    `x64`.
  - README and documentation guides under `docs/` (`quickstart`, `options`,
    `formats`, `metadata`, `how-it-works`, `releasing`).
  - Pytest suite (with optional `djxl` round-trip verification), `ruff` and
    `pyrefly` checks, and GitHub Actions CI and release workflows.

### Notes

- `jfif` defaults to `True`, unlike `cjpegli` which only writes the JFIF marker
  when requested.
- JPEG XYB (`cjpegli --xyb`) is not supported because `jpegli-redux` never
  writes the XYB ICC profile.
- No source distribution (`sdist`) is published because the vendored encoders
  live in git submodules.

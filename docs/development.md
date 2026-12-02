# Development and technical background

This document covers architecture, recognition limitations and local regression
tests. Run shell examples from the project root. See the [README](../README.md)
for usage and [Builds and releases](releases.md) for artifacts and publishing.
Language files and user preferences are described in [Localization](localization.md).

## CI runtime

Image and template matching require optimized dependencies. The workflow uses
the `ci` profile with `opt-level = 2` for tests and builds. Project code keeps
debug assertions and overflow checks enabled; dependencies use release settings
for those checks. Reduced debug information and disabled incremental compilation
limit build and cache size. Run the same checks locally with:

```sh
cargo test --profile ci --locked
cargo build --profile ci --locked
```

All Rust tests and binaries are checked on Linux, Windows x86_64 and ARM64, and
macOS Apple Silicon. Formatting, Clippy, Python tests and the benchmark without
desktop features run once in a separate Linux job. Dependencies are cached per
job/platform, including failed runs. A new profile initially needs a new cache.

The matrix separates test compilation from execution, with limits of 30 and
10 minutes respectively and a 45-minute job limit. A new run cancels older runs
for the same Git ref. Successful regular builds upload development artifacts
for 14 days. Release tags reuse CI and prepare publication in a separate workflow.

## Public-domain regression example

The [BWV 1013 Partita](../examples/public-domain/README.md) is a public clef
recognition regression. Its treble clefs are narrower than the original Bravura
template. Matching considers additional widths and heights. If normal matching
fails, a larger crop and staff-line cleanup preserve thin clef contours better.
Quality thresholds and treble/bass discrimination remain unchanged.

`cargo test --locked public_bach_partita` checks all 64 clefs across five pages,
and checks that the first staff's clef and common-time symbol do not become
notes or rests while the first real sixteenth note is retained. No private scans
are required. See [Screenshots](../assets/screenshots/README.md) for captures.

## Architecture

- `src/model.rs`: notes, rests, measure boundaries, measure-scoped accidentals,
  staff key signatures, part assignments, lyrics, slurs/ties/wedges and the
  versioned project format.
- `src/score_structure.rs`: bracketed system grouping, persistent part proposals,
  positioned lyric alignment and safe lyric references when notes are deleted.
- `src/pdf_text.rs`: native positioned Unicode extraction using the PDF
  rasterizer's crop, rotation and scale transform.
- `src/rhythm.rs`: sums note values per measure and compares them with the active
  time signature for validity overlays in the scan and preview.
- `src/recognition.rs`: conservative deskewing, binarization and connected
  components with `imageproc`, staff/ledger-line checks, barlines, stem/beam
  analysis, dots and a generated demo image.
- `src/symbols.rs`: notehead templates and cavity checks, scaled template
  matching for staff attributes, flags and rests with `imageproc`. SMuFL templates
  are generated from the bundled Bravura font using `ab_glyph`.
- `src/app.rs`: native `eframe/egui` UI, background processing, image overlay,
  inspector, undo/redo and local project files.
- `src/app/dialogs.rs`: asynchronous native file and confirmation dialogs,
  attached to the main window, with continuations polled by the UI.
- `src/app/problems.rs`: cached export diagnostics and navigation to corrections.
- `src/i18n.rs` and `locales/*.json`: embedded translations, locale resolution,
  English fallback and named-placeholder substitution.
- `src/settings.rs`: per-user language/theme preferences, atomic persistence
  and the Settings window.
- `src/spans.rs`: geometric proposals for crescendo/decrescendo wedges and
  slurs/ties based on image contours and note pairs.
- `src/preview.rs`: optional staff-based preview of the current model with
  Bravura symbols, scrolling and note/rest selection; transparent accidental
  glyphs and shared slur/tie/wedge drawing for preview and scan overlay.
- `src/document_import.rs`: page discovery and page-by-page PDF/TIFF/image import;
  PDF rasterization with `hayro` at up to 300 dpi on white. Large pages render
  directly at a reduced resolution (at most 10,000 pixels per side and
  64 megapixels) while preserving their aspect ratio.
  PDF pages share one loaded document without rasterizing all pages up front.
- `src/tiff_import.rs`: TIFF image-directory enumeration and selection, with a
  Fax3 fallback using `hayro-ccitt` and `tiff` metadata. Other compression types
  continue to use the `image` decoder, including on later pages.
- `src/image_limits.rs`: shared image limits for normal/Fax3 import and embedded
  project-image restoration.
- `src/main.rs`: desktop entry point.

This separation allows a future Rust-compatible model runner, such as ONNX,
to replace heuristic recognition without rewriting the correction editor.
Model, vocabulary, license and dataset must be evaluated first. No model weights
are currently included.

Native dialogs must not block inside an `eframe` update. On macOS, synchronous
`rfd` dialogs start a nested AppKit event loop that can re-enter `winit` and abort
the process. Use parented async dialogs, retain their futures across frames and
wake the UI when an answer arrives. While a dialog is pending, editing and other
dialog requests stay blocked; background processing and painting continue.
`cargo test --profile ci --locked --bin libreomr app::dialogs::tests` checks
delayed answers, cancellation, discard confirmation, saving and exporting.
For native macOS validation, leave Open and Save panels open, resize them and
move a Finder file over the main window and panel. Check both selection and
cancellation, then repeat with unsaved changes and when closing the window.

`RecognitionOptions::default()` skips lyric proposals and scanned text OCR.
The desktop persists the opt-in as `recognize_lyrics` in user settings; older
settings default to off. Positioned PDF text still supplies source text and part
names. `recognize_with_text` remains an explicit opt-in for library callers.
The separate `recognize_lyrics` pass works on existing note anchors and fills
only unoccupied note/verse/placement slots. The app applies its result as one
undo step without replacing page state or notation corrections. It never
straightens the image again, so existing anchors retain their coordinates.

The unmodified Bravura font comes from
[steinbergmedia/bravura, commit 37b1943](https://github.com/steinbergmedia/bravura/tree/37b194378b710cc40e406ab6c4b07608bb9548ae)
under SIL Open Font License 1.1. Include
[assets/Bravura-LICENSE.txt](../assets/Bravura-LICENSE.txt) when distributing the
font or a package containing it. Templates do not store crops from user scores.

## Manual voices and multiple selection

Notes and rests store a voice number from 1 to 255, defaulting to 1 when an older
project omits the field. The editor supports Ctrl/Cmd toggles and Shift ranges
across the scan, preview and object list. Shared voice/duration edits and
selection deletion create one history entry; note deletion retains lyric
reference cleanup. Measure validity checks every voice separately, and
MusicXML emits voice elements and backs up the cursor between voices in each
measure. Onsets within a voice still follow source position and written values;
missing leading events must be represented by rests. Recognition initially
assigns voice 1, so independent voices require manual assignment.

Regression coverage: `cargo test --profile ci --locked --test staff_voices`
and `cargo test --profile ci --locked --bin libreomr multiselect`.

## Limitations and next steps

The baseline may fail or produce false notes on skewed scans, short staves,
dense beams, chords, damaged/open hollow shapes, text and other symbols.
Separate heads sharing a stem are detected, but full chord/voice assignment is
not reconstructed. The preview displays the model rather than validated
engraving. Spacing is adjusted for readability; eighth through sixty-fourth
notes use flags instead of reconstructed beam groups. Automatic voice assignment,
rhythmic completeness and engraving/line-breaking logic remain incomplete.

Staff detection expects lines spanning at least about 45% of image width.
Clef recognition supports staff starts and conservative inline proposals near
barlines; it can fail with unfamiliar fonts or damaged symbols. Weak/ambiguous
matches remain unknown, though false
classifications are still possible. Preview and MusicXML carry the time signature
forward until another printed or manually inserted signature. Staves form one
continuous part when unassigned; bracketed systems can carry separate parts
across pages. Independent voices sharing a staff are not reconstructed.
An empty key signature is confirmed only when a clear
gap is observed between recognized clef and meter; otherwise it stays unknown.

Five-line percussion staves support the two standard percussion clef shapes
(SMuFL E069/E06A). Matching checks their detached vertical ends to avoid confusing
them with double barlines. Percussion uses treble-relative display coordinates
and exports MusicXML `unpitched` notes. Instrument/MIDI assignments, crossheads
and single-line staves remain unsupported.

`StaffHeader.clef_changes` stores staff-local positions, clefs, source bounds and
review state, defaulting to empty for older projects. Ink components propose
compact inline searches near barlines. Clef shape and its staff anchor must
agree; following key signatures become position-local key changes. Preview,
note insertion, dragging, pitch correction, object previews and MusicXML use the
clef at each note's position. MusicXML switches between `unpitched` and `pitch`
within a row and carries courtesy clefs into subsequent rows. The last clef also
supplies unknown opening clefs when inheriting part headers across pages. Ties
cannot bridge pitched and unpitched notes. The staff inspector's **Clef changes**
section supports manual additions, position/clef edits, review and deletion with
undo/redo; this also handles changes outside the automatic search regions.

A recognized clef with a missing key triggers a key-only retry aligned to the
local staff lines. This preserves the staff geometry, clef, meter and matching
thresholds. Synthetic regressions cover sharp and flat signatures with shifted
line estimates. The optional original-score check uses
`LIBREOMR_IMAGASY_TEST_PDF` and
`cargo test --profile ci --locked external_imagasy_first_page -- --ignored`;
it checks all 23 initial keys, three percussion clefs and the inline treble clef
with four flats in Percussion 1 on page 1. Synthetic tests cover inline
treble/bass/percussion shapes, scaled scans and rejection of notes/double bars.
Export tests cover mixed pitched/unpitched passages in parallel voices. No
private score images are included in the repository.

Rest recognition targets upright, largely isolated standard shapes. Short rests
are also searched up to two staff spacings lower and at several print sizes.
At comparable quality, complete rests with more hooks take precedence over
partial matches with fewer hooks, preserving sixteenth rests. Automatic dotted-rest
recognition and polyphonic rhythmic assignment are not implemented.

Multimeasure rests need a centered long bar, two end strokes and a readable
centered number from 2 to 99 above. Other shapes, missing numbers and automatic
temporal splitting of the rested measures are not implemented. Number recognition
is heuristic and editable. Gaps up to 0.08 staff spacings in the bar are bridged;
larger gaps are rejected. Digits need complete contours; multi-hole shapes also
have cavity-area checks. Template quality thresholds remain unchanged.

Automatic triplets are restricted to rest-free groups of three equal base
values sharing a beam and a visible 3. Bracketed triplets, mixed values, dotted
triplet notes and other tuplets are not assigned automatically. Values shorter
than sixty-fourths and full temporal measure/voice reconstruction are absent.

Wedges and slurs/ties are heuristic and incomplete. Bow fitting checks endpoint
proximity, curvature and continuous contour support, including longer, shallow
curves. Thin connected curves also supply measured endpoints at notehead edges,
including short ties; known crossing barlines are excluded from the curve fit.
Bows between adjacent notes with the same pitch and voice and no intervening
rest are proposed as ties; chord tones at an endpoint do not interrupt them.
An implicit accidental on a tied note carries across barlines and systems,
including in MusicXML. Explicit conflicting accidentals still prevent a tie.
Both printed halves of a continuation can be joined across consecutive systems
of the same part on one page. Automatic matching searches the last/first four
notes, allows short curved fragments and starts after clef/key/time headers,
and requires strong evidence on both halves. Nested, heavily overlapping,
cross-staff and cross-page bows remain unsupported by automatic recognition.

Bows store optional note references and endpoint offsets. Drag a handle onto a
note in the scan or preview, or select start/end notes in the properties editor.
Selecting two notes before adding a bow attaches it to both, including across
systems on the same page. Attached endpoints follow note corrections; deleting
an attached note removes the bow. The flip button changes the curvature and
the side of attached endpoints. Scan and preview split continuations at system
breaks; MusicXML emits one matching start/stop pair. Older coordinate-only bows
remain editable and use geometric fallback anchoring for export. Text such as
`cresc.` or `dim.` is not read. Tie playback and rhythmic merging are not
implemented.

Crescendo/decrescendo wedges share the optional note anchors, drag handles and
multi-system editing. Their drawing stores relative endpoint openings so that
intermediate system fragments remain open at both ends. Continued printed
wedges can be matched across adjacent systems of the same part when both
branches, margin positions, direction, vertical levels and openings agree;
separate complete wedges are not joined. The single-break geometry preserves
the observed openings, while manual spans can cross multiple systems.
MusicXML assigns wedge numbers across systems and places anchored directions
at the exact onset in the anchor's voice, independent of visual offsets. Free
wedges retain interpolation on the rhythmic timeline, including multirests.
Legacy projects without anchors or opening data keep their original shape.

The ignored `concerto_bass_reference_bows` test uses the private root-level
`Concerto_d_Amore_-_BassCf.pdf` to check ties in measures 9–10 and 13–14.
Run `cargo test --profile ci --lib concerto_bass_reference_bows -- --ignored --nocapture`.
Its rendered diagnostics remain under ignored `local/bow-analysis/`. The nearly
staff-line-merged tie in measure 5 is deliberately not a detection requirement.

Regression coverage: `cargo test --profile ci --locked --test bow_anchors`,
`cargo test --profile ci --locked --lib spans::tests` and
`cargo test --profile ci --locked --bin libreomr bow_tests`.

Articulations are searched near the note axis using shape, size and Bravura
templates. Separate fermata components and combined symbols are compared
together. Cleanup checks actual continuous lines to preserve marks near heads.
Stem/slur overlap, close barlines, text and unfamiliar fonts can still cause
missing or false proposals. Each note has one articulation selection, including
combinations. Independent voices sharing a staff are not assigned.

Dynamic letters must be largely isolated above/below the staff, within six
spacings. Connected groups are matched together so `pp` is not reduced to `p`.
Additional text, collisions, damage and other fonts can prevent recognition.
Assignment between staves considers distance to the staff edge, preferring the
usual position below a staff. Proposals remain unreviewed. MusicXML places them
by horizontal position within each exported part; this does not reconstruct
independent rhythmic timing.

Clef changes within a staff are not implemented. Printed meter changes are
searched after detected barlines and at staff starts. Common time, alla breve
and numeric meters with numerators 1–32 and denominators 1, 2, 4, 8, 16 or 32 are
supported. Boundary checks account for narrow double bars next to meter signs;
other digits remain excluded. Anchors are checked even when a meter digit first
resembles a note. Weak clef matches are realigned to local staff lines, and
slightly curved row ends are tracked across multiple lines to retain courtesy
changes at the edge.

The time-change matcher prepares all 1,351 scaled templates once for the 194
supported meters. At each anchor it checks geometry before correlation and
shares valid positions and source energies between templates of equal size.
An integral image rejects empty windows; a conservative block-energy bound
skips correlations that cannot reach the quality threshold. Only nonzero
template pixels participate in the dot product, in the original order.
Candidate positions, quality thresholds and ambiguity checks are
unchanged. A test-only copy of the exhaustive matcher checks identical score
objects against the optimized search. See [Time-change performance](../benchmarks/time-change-performance.md)
for measurements and reproduction commands.

Internal key changes are proposed at detected measure boundaries as compact,
ordered groups with at least two symbols. Flats, sharps and matching leading
cancellation groups are supported, including changes to zero accidentals.
Every symbol must match clef-relative positions without relaxed quality
thresholds. Single symbols, incomplete groups, displaced printing and changes
without a detected boundary may be missed. Ordinary note accidentals must not
become key changes. Changes apply only within their staff; automatic inheritance
into subsequent staves without a printed signature is absent.

Barlines need largely continuous, straight vertical strokes across the full staff
height. Broken, short, skewed or note-adjacent strokes may be missed and are
editable. Repeat classification requires two small aligned dots in the middle
spaces; one dot is insufficient. Stroke widths distinguish equal double bars
from thin/thick final bars. Damaged dots and ambiguous widths may misclassify.
Repeat playback and repeat counts are not implemented.

Segno/coda use Bravura templates, including upright print variants. Voltas need
a long, thin, nearly horizontal roof, a left downstroke and detached labeling.
Digits are matched against music-font templates; other text fonts may need
manual number corrections. Endings continued across line breaks and written
jump instructions such as D.S. al Coda are not reconstructed.

Note accidentals apply within a staff at the exact diatonic pitch and octave,
not to other octaves/staves. Scope resets at each staff start. Measures split
over rows and conflicting simultaneous accidentals in different voices are not
resolved. Double accidentals, parenthesized courtesy signs and tightly displaced
chord accidentals are not specifically supported. Matches may be missed or
misclassified and remain unreviewed. Articulations belong to notes; dynamics
are separate freely movable image objects.

Priorities for further development:

1. Real, licensed test scores and measurable recognition metrics.
2. Dewarping, perspective correction and layout analysis for multicolumn scans.
3. Model-based symbol recognition with uncertain candidates for review.
4. A richer model for clef changes, keys, measures, voices, chords, polyphonic
   rests, semantic note links and rhythmic plausibility.
5. Same-staff polyphonic MusicXML export and MIDI playback. Current part-based
   export does not replace rhythmic/voice reconstruction within a staff.
6. Installable packages for Linux, Windows and macOS.

See [Polyphonic scores and lyrics](polyphonic-scores-and-lyrics.md) for the
SATB sample analysis, model/export gaps and proposed implementation milestones.

## Existing OMR engines

Research recorded on October 14, 2026 found no established, directly usable Rust
OMR engine in crates.io searches for `optical music recognition` and `omr`.
This is not a complete market survey or proof that none exists. `imageproc` and
`ab_glyph` provide image processing and font rasterization, without OMR semantics.

- [Audiveris](https://github.com/Audiveris/audiveris): established OMR with
  interactive correction and MusicXML on Linux, Windows and macOS; Java,
  AGPL-3.0. An optional integration is possible but would not be a pure Rust
  backend and is not implemented here.
- [homr](https://github.com/liebharc/homr): model-based segmentation/transformer
  pipeline producing MusicXML; Python, AGPL-3.0. The project describes image
  positions as approximate. It is not a directly embeddable Rust library.
- [ort](https://github.com/pykeio/ort): Rust ONNX inference interface, normally
  using native ONNX Runtime. It is not an OMR engine and includes no OMR weights.
  A suitable model, license, vocabulary and mapping to editable image positions
  need separate evaluation.

## Optional original-scan regressions

Barline exclusions consider both the horizontal and vertical extent of a symbol.
A dynamic marking below or above a staff therefore does not hide barlines in the
same image columns. This restores the double bar in row seven of the Cassiopeia
baritone reference. A filled-head candidate at a short secondary beam is removed
only when opposing stem traces, a real extended beam and the absence of a normal
head/stem attachment support that classification. The Holy Night octave pair
retains both sixteenth notes without the extra beam-end head masking its second
beam. Synthetic regressions cover both stem directions, three image scales,
non-beamed counterparts and symbol bounds inside/outside the staff. The original
scan tests retain their existing note, duration and barline expectations.

Private/local score scans are not committed. Tests using them are ignored in
normal runs and need the corresponding environment variables. Commands below
use macOS/Linux shell syntax; on Windows set variables in PowerShell.

For the Cassiopeia baritone scan, note-value, accidental and triplet tests check
the original notes, measure-scoped accidental behavior and the second row's
triplets. Repeat/barline checks distinguish the double bar before measure 38
and both repeats. The multirest regression checks the eight-measure rest at 38
without a false note on its digit. Synthetic tests cover counts 2, 3, 5, 7, 8,
9, 12 and 16 at three scales, short/large bar gaps and missing end strokes/digits.
Model/editor tests cover old rests without counts, JSON round trips, invalid
counts and multirest editing with undo/redo at both window sizes.

```sh
LIBREOMR_TEST_IMAGE=/path/to/Cassiopeia-file.tif cargo test external_double_before_38_and_both_repeats -- --ignored
LIBREOMR_TEST_IMAGE=/path/to/Cassiopeia-file.tif cargo test external_multimeasure_rest_at_38_is_not_a_note -- --ignored
LIBREOMR_TEST_IMAGE=/path/to/Cassiopeia-file.tif cargo test external_hairpins_and_bows -- --ignored
```

`external_hairpins_and_bows` checks three wedges, selected bows and four rows
without proposals, rather than complete bow recognition. Synthetic tests cover
all four types at three scales, upper/lower bows, and negatives with staff lines,
beams and diagonal strokes. Tests also cover tie discrimination, old projects,
JSON, invalid geometry, undo/redo and staff previews at both sizes.

The bow near x ≈ 908 in the first row is also covered by this regression.
Tie/slur classification depends on the recognized pitches and accidentals;
recognition proposals still require musical review.

`Cassiopeia_-_BassCf-1.tif` has regressions for the lower eighth rest after two
eighth notes in measure 30, the decrescendo in measure 37 outside the previous
crop, and the three-measure rest at 62 with a small bar gap. Synthetic tests check
displaced eighth rests and both wedge directions five spacings outside the
staff. Wedge search extends six spacings above/below without relaxed contour checks.

```sh
LIBREOMR_BASS_TEST_IMAGE=local/scores/Cassiopeia_-_BassCf-1.tif cargo test external_bass_ -- --ignored
```

In `Atlantic_Avenue_02_Oboe.tif`, treble clefs extend beyond the estimated left
edge. The normal header crop is unchanged; unknown clefs trigger a retry with
0.75 spacings of extra left margin. Finer treble scales close size gaps without
lowering thresholds. Tests require all ten treble clefs, initial 12/8 and two
flats; row one has 17 notes and 14 eighth rests without false header notes. Five
multirests have counts 4, 8, 8, 8 and 8.

False filled heads at beam/stem intersections are removed before duration
analysis when opposing stem interpretations and a long thick beam continuation
support rejection. True eighth notes remain and are not reduced to quarters
by false head masks. The original regression checks three locations and their
real eighths; synthetic tests cover clef overhang/12-8 at multiple scales and
beam continuations versus thin lines and isolated heads.

The oboe scan has four internal key changes: four flats in staff 3, one flat
in staff 5, four in staff 6 and two in staff 8. Change symbols, including
cancellations, are excluded before renewed note analysis so they do not become
heads or ordinary accidentals. Tests check all four changes, positions and
following accidental scope. Neither Cassiopeia page may gain internal changes.
Synthetic tests cover both clefs, three scales, flat/sharp/zero signatures and
negatives with individual signs, wrong ordering and large gaps. These checks
do not prove complete transcription or musical bow linking.

```sh
LIBREOMR_OBOE_TEST_IMAGE=local/scores/Atlantic_Avenue_02_Oboe.tif \
LIBREOMR_SAX_TEST_IMAGE=local/scores/Atlantic_Avenue_10_AltoSax2_Es-1.tif \
cargo test external_atlantic_ -- --ignored
```

Skew in the alto-sax scan previously left only four of seven staves detected;
`a_Little_Concert_Suite_-_BaritoneB-1.tif` lost all eleven. Alignment restores
seven/eleven staves with note proposals. Tests emphasize upper rows and initial
attributes: treble, 12/8 and one sharp for saxophone; treble, 4/4 and one flat
for the suite. Synthetic tests cover both rotation directions at three sizes,
note coordinates, unchanged straight/incomplete pages and pixel-exact loading
of project images. This does not prove full note/voice/bow reconstruction.

For `A_Holy_Night_-_BassCf-1.tif`, tests check all ten 2/4–4/4 changes, including
both courtesy changes at row ends, all twelve bass clefs and no barline before
them. True double bars before changes remain and meter digits must not become
notes. Widely spaced heads sharing a stem prefer the stem direction at the
attachment side, so the upper head of a beamed octave is not followed toward
the lower head and misclassified as a quarter. Tests cover both heads of all
eight sixteenth pairs plus eighths, dotted values, quarters and halves.
Synthetic tests cover both directions and up to four beams at three scales.
False hollow heads between short beams and staff lines are rejected before beam
counting. Staff 5's first measure is checked as 16/16 rather than 17/16, including
chord grouping and MusicXML durations.

```sh
LIBREOMR_HOLY_NIGHT_TEST_IMAGE=local/scores/A_Holy_Night_-_BassCf-1.tif cargo test external_holy_night -- --ignored
```

To run the complete suite including local originals:

```sh
LIBREOMR_TEST_IMAGE=local/scores/Cassiopeia_-_BaritoneBf-1.tif \
LIBREOMR_BASS_TEST_IMAGE=local/scores/Cassiopeia_-_BassCf-1.tif \
LIBREOMR_OBOE_TEST_IMAGE=local/scores/Atlantic_Avenue_02_Oboe.tif \
LIBREOMR_SAX_TEST_IMAGE=local/scores/Atlantic_Avenue_10_AltoSax2_Es-1.tif \
LIBREOMR_SUITE_TEST_IMAGE=local/scores/a_Little_Concert_Suite_-_BaritoneB-1.tif \
LIBREOMR_HOLY_NIGHT_TEST_IMAGE=local/scores/A_Holy_Night_-_BassCf-1.tif \
LIBREOMR_TEST_PDF=local/scores/80er_KULTtour_2_-_Bass2Cf.pdf \
LIBREOMR_KULTTOUR_TEST_PDF=local/scores/80er_KULTtour_2_-_Bass2Cf.pdf \
cargo test --profile ci --locked -- --include-ignored \
  --skip document_import_large_external_pdf_renders_all_pages \
  --skip concerto_bass_reference_bows \
  --skip time_change_benchmark
```

The combined command covers the seven local references listed above. The skipped
oversized-PDF and Concerto tests need additional files; the skipped time-change
benchmark measures performance separately from correctness.

`external_dynamics_and_marcato` checks nine dynamics in the Cassiopeia baritone
scan and the marcato in measure 37, including positions, note exclusion and JSON.
Holy Night additionally checks mf, f, mf and ff in the relevant staves; ff next
to an accent on the next row remains a separate letter group.

```sh
LIBREOMR_TEST_IMAGE=local/scores/Cassiopeia_-_BaritoneBf-1.tif cargo test external_dynamics_and_marcato -- --ignored
```

The six original scans complement synthetic tests and do not prove error-free
recognition of arbitrary scores.

## Other regressions and native rendering

Short-note tests cover 1/32 and 1/64 with isolated flags and slanted beams in
both stem directions. Rest tests cover 1/16, 1/32 and 1/64 at three image scales,
three print sizes and two vertical positions. MusicXML uses 192 divisions per
quarter to represent double-dotted sixty-fourth triplets exactly. Manually
assigned tuplets extend resolution exactly, including septuplets. Model, rhythm,
export and UI tests cover ratios, grace notes without measure duration, independent
head sizes, old projects and undo/redo.

Meter-change tests cover common time, alla breve, 3/4, 6/8, 5/4, 7/8 and 12/8
at three scales, incomplete/displaced signatures, preview selection, project
round trips, undo/redo and MusicXML measure lengths across row breaks. UI tests
also cover long image names at narrow and wide sizes.

Preview tests simulate egui input at 760 × 520 and 1280 × 820, covering glyphs,
note/rest selection, active staff, live edits, undo/redo, visibility and empty
results. Pixel checks verify stem attachments for all eight flags from 1/8 to
1/64, raster size and stem alignment at 1×, 1.5× and 2× density. Additional tests
check stem direction around the middle line in bass/treble clefs and consistent
head/flag/accidental proportions. Bravura outlines are rendered with tiny-skia
as transparent native-resolution masks, avoiding ab_glyph_rasterizer artifacts
at certain fractional sizes. A regression checks actual pixel transparency and
opacity, including the size that triggered the artifact in row one of the
KULTtour PDF. An optional original test switches to row two and back:

```sh
LIBREOMR_TEST_PDF=/path/to/80er_KULTtour_2_-_Bass2Cf.pdf cargo test --locked external_pdf_first_staff_accidentals -- --ignored
```

Native screenshot checks require a graphical session:

```sh
LIBREOMR_SCREENSHOT_TO=target/native-smoke.png cargo run --locked --features ui-screenshot
LIBREOMR_COMPACT_SCREENSHOT=1 LIBREOMR_SCREENSHOT_TO=target/native-compact.png cargo run --locked --features ui-screenshot
LIBREOMR_SCREENSHOT_THEME=dark LIBREOMR_SCREENSHOT_TO=target/native-dark.png cargo run --locked --features ui-screenshot
LIBREOMR_SCREENSHOT_IMAGE=/path/to/scan.tif LIBREOMR_SCREENSHOT_TO=target/original-scan.png cargo run --locked --features ui-screenshot
LIBREOMR_PREVIEW_ACCIDENTALS_SCREENSHOT=1 LIBREOMR_SCREENSHOT_THEME=dark LIBREOMR_SCREENSHOT_TO=target/preview-accidentals.png cargo run --locked --features ui-screenshot
LIBREOMR_PROBLEMS_SCREENSHOT=1 LIBREOMR_SCREENSHOT_TO=target/export-problems.png cargo run --locked --features ui-screenshot
LIBREOMR_SETTINGS_SCREENSHOT=1 LIBREOMR_SCREENSHOT_LANGUAGE=en LIBREOMR_SCREENSHOT_TO=target/settings.png cargo run --locked --features ui-screenshot
```

The screenshot mode uses egui's native framebuffer capture on both wgpu and
OpenGL, then exits after saving the image. `ui-screenshot`
recognizes the demo synchronously before the first image so correction tools and
preview are visible. Captures default to English and can explicitly request
German with `LIBREOMR_SCREENSHOT_LANGUAGE=de`. Native rendering checks complement
interactive file-dialog, mouse and correction testing.

GitHub Actions runs tests, Clippy and builds across platforms. Platform support
depends on the underlying Rust libraries; a local build on one platform alone
does not establish behavior on the others. Interactive GUI acceptance is still
required.

Segno/coda and volta tests cover three scales, open/closed endings, note
exclusion, project round trips, export and selection at both preview sizes.
Original tests check both segnos and both codas in Holy Night. Negatives reject
boxed rehearsal/measure numbers in Cassiopeia and A Little Concert Suite.
Voltas currently have synthetic coverage.

```sh
LIBREOMR_HOLY_NIGHT_TEST_IMAGE=local/scores/A_Holy_Night_-_BassCf-1.tif \
cargo test --locked external_repeat_marks -- --ignored
```

For negatives, also set `LIBREOMR_TEST_IMAGE` and `LIBREOMR_SUITE_TEST_IMAGE`.

PDF/TIFF tests (`cargo test --locked document_import`) use a generated two-page
PDF with different page sizes, crop and rotation; multipage TIFFs with varied
bit depth, transparency and compression; BigTIFF; both byte orders; and multipage
Fax3. Further tests cover discovery during analysis, tab/queue order, per-page
retries, project round trips and combined export after reordering tabs.

On page 2 of `80er_KULTtour_2_-_Bass2Cf.pdf`, the estimated left edge fell inside
the bass clef. After normal clef searches fail, the nearby edge is retried using
at least four of five staff lines with vertical tolerance. Search extends at
most three spacings and preserves note-recognition geometry. Synthetic tests
cover strongly clipped bass/treble clefs at three scales. The optional PDF test
checks all 43 row starts across four pages, including changes between three
flats and one flat:

```sh
LIBREOMR_KULTTOUR_TEST_PDF=local/scores/80er_KULTtour_2_-_Bass2Cf.pdf \
cargo test --release --locked --no-default-features external_kulttour_headers_on_all_pages -- --ignored
```

Scans without positioned PDF text use `rusto-rs` with its default features
disabled and RTen for inference in Rust. RTen requires Rust 1.94 or newer.
The multilingual PP-OCRv6 Tiny
models and dictionary are embedded from `assets/ocr/`; that directory records
provenance, checksums and the upstream license. Model files are materialized
in a temporary directory during initialization, then removed. No page data
is sent to external services. Native text layers retain their original bounds.
OCR first reads the page, then refines the spaces between staves at higher
resolution. It runs in the import worker and reports progress/errors through
the existing job interface. Neither platform OCR APIs nor external executables
are required. The same implementation is compiled on all supported targets.

Staff detection supplements the full-width projection with agreement between
several local strips, then estimates horizontal boundaries from support across
four staff lines. This recovers gently curved scan rows and excludes isolated
page borders. Global deskew acceptance still uses the full-width projection.
Lyrics can be attached above or below the same note; placement is part of their
identity and survives project serialization, editing, preview and MusicXML.

## Multiple selection and rhythmic voices

Notes and rests store a positive `voice` number (1 to 255); legacy projects
load into voice 1. Rests also support an optional `tuplet` ratio with the same
exact time resolution as notes. Each present voice is summed and checked from
the measure boundary; preceding rests for later entries must be explicit.
Chords group only within a voice. A whole rest alone in a voice follows the
meter even alongside cue notes in another voice. Recognition initially assigns
all notes and rests to voice 1.

MusicXML writes voice numbers on every note/rest and uses `backup` between
voices. Warnings identify the inconsistent voice; tuplet rests receive
`time-modification`. Notehead size remains independent of voice and grace status.

`src/app/selection.rs` handles range/toggle selection and shared edits.
Ctrl/Cmd-click toggles objects; Shift-click selects a range in printed order.
Selection persists per page and resets on undo/redo, deletion or closing details.
Each shared edit creates one undo step; mixed or unchanged properties remain
untouched. Multimeasure rests participate only in voice, review and deletion edits.
New editor labels, voice tooltips and rhythmic diagnostics use the English/German
catalogs so changing language preserves the selection and score data.

Regressions cover parallel voices, chords, measure rests, short/long voices,
note/rest triplets and septuplets, legacy projects, multipage export, selection,
mixed properties and atomic undo/redo. Optional MusicXML schema validation also
covers these export cases:

```sh
LIBREOMR_MUSICXML_SCHEMA=/path/to/musicxml.xsd cargo test --profile ci --locked musicxml
cargo test --profile ci --locked app::selection
```

In polyphonic measures, odd voices have upward stems and even voices downward
stems; rests are offset accordingly. Single-voice measures retain pitch-based
stem direction, including in the isolated object preview. Spacing, flags, rest
dots and hit areas follow the displayed geometry. Stems sharing a notehead can
be selected independently. Scan labels do not add voice numbers.

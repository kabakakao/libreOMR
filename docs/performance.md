# Large-score performance

## Recognition

Rest recognition checks empty regions, surrounding ink and the existing symbol
exclusions before comparing pixels. Summed-area tables make the empty-region and
border checks constant time. The search keeps every previous template size,
confidence threshold and candidate order. Accepted correlations retain the
original row-ordered floating-point arithmetic.

Test-only dense references check accepted scores and candidate order, including
gray pixels, clipped borders and the original empty-window behavior.

Raw notehead candidates are reused within a page when later passes exclude key,
time, navigation or dynamic symbols. Those passes still recompute accidentals,
durations, rests and the exclusions. The cache is local to one recognition call,
holds only candidate coordinates/types and does not retain extra page images.
Source resolution, supported symbols and recognition options are unchanged.

A local release-build comparison on Windows ARM64 used page 1 of the 44-page
Imagasy score (6517 × 9819 pixels, 26 staves). Recognition took 174.6 seconds
before these optimizations, 100.7 seconds with rest-window filtering, and 82.1
seconds with notehead reuse as well. The complete serialized score was byte for
byte identical in all three runs. These are single-page measurements on one
machine, excluding import, rendering, deskewing, GUI work and export; they do not
measure the complete 44-page document. The separate percussion and key-signature
corrections intentionally change recognition results and are not part of this
exact-output comparison.

A run including the opening-clef and initial-key corrections took 86.7 seconds on the
same page. It recovered the eight missing initial keys and the three percussion
clefs; the score snapshot consequently differs from the original output.

Measure a page or a consecutive page range without the desktop UI:

```sh
cargo run --release --locked --example profile_recognition -- INPUT OUTPUT_DIR 1 1
```

The third and fourth arguments are the first page (one based) and page count.
An optional fifth argument selects one or two staff workers, as described below.
The example
records import, rasterization, deskewing, recognition stages and individual staff
steps in `timings.json`, and writes full `page-N.json` score snapshots for exact
before/after comparisons. Recognition uses the default options, with lyric OCR
disabled. Timings exclude writing those snapshots and do not measure GUI work or
MusicXML export.

## Exact window energies for noteheads and rests

Notehead and ordinary-rest correlation reuse an integer summed-area table of
squared source pixels. It replaces the existing occupancy/intensity table,
retaining the same u64 buffer size per normalized image. A zero energy window
is empty for every grayscale input, including faint nonzero pixels.

Each u8 square is exactly representable in f32. When the nonnegative integer
total is at most 2^24, every partial sum is also exact, so converting the
integer total produces the original row-ordered f32 bits. Larger totals use
the unchanged row-ordered pixel accumulation. In particular, the optimization
does not replace large f32 sums with differently rounded integer totals.
Dot-product order, template energies, normalization, thresholds, coordinates
and candidate selection are unchanged. This works in populated staves and
does not depend on skipping rows containing only rests.

Independent sum tests cover the exactness boundary and a deliberately different
rounded integer total above it, dense binary and gray windows, crop edges,
empty windows and integral totals above u32::MAX. Existing dense-matcher
references compare accepted scores, ties, coordinates and candidate order.

A Windows ARM64 release comparison kept two staff workers and ran before,
after, after, before for each input, with no concurrent builds, tests or
recognition jobs:

| Input | Before runs | After runs | Before mean | After mean |
| --- | --- | --- | --- | --- |
| Imagasy page 1, 26 staves, 102 notes, 108 rests | 34.063 / 33.748 s | 27.942 / 27.290 s | 33.906 s | 27.616 s |
| Synthetic dense page, 16 staves, 384 notes, no rests | 7.331 / 7.349 s | 6.631 / 6.534 s | 7.340 s | 6.582 s |

Recognition took about 19% less time on Imagasy's first page, saving 6.3
seconds in the mean, and about 10% less time on the dense fixture. Every
staff of the dense fixture contains notes, so the existing empty-staff
articulation shortcut is unused. On Imagasy, the initial header/note/rest
stage fell from a mean 18.304 seconds to 12.477 seconds. Summed rest worker
durations fell from 15.879 to 8.368 seconds and raw-head durations from
11.329 to 7.533 seconds; individual worker durations overlap and are not
page wall time.

All eight complete score snapshots, MusicXML files and diagnostic lists
were byte-identical to their pre-change reference. An earlier two-staff,
48-note/no-rest fixture took about one second per run and showed overlapping
timings (means 1.160 versus 1.154 seconds). It was too short to establish a
whole-page gain, so the larger fixture repeats those same rows eight times.
These are two measurements per version/input, excluding import, rasterization,
deskewing, export and GUI work; they do not measure all 44 pages or establish
the same speed ratio for every score.

Reproduce the dense input and profile it with:

```sh
cargo run --release --locked --example dense_note_fixture -- dense-notes.png
cargo run --release --locked --example profile_recognition -- dense-notes.png dense-output 1 1 2
```

Local comparison data is in `target/recognition-perf/window-energy-comparison.json`
and `target/recognition-perf/dense-large-window-energy-comparison.json` when
benchmark artifacts are available.
The native GUI stayed responsive during a separate 45-second recognition
probe: 1,138 window messages, with a longest response of 252.2 ms after
startup, and no error log or stderr output.

## General symbol correlation

Header, key, accidental, meter and other symbol searches use the same normalized
correlation through `HeaderImage`. Each cropped search region now prepares one
integer squared-energy table for all template variants. It uses the exact f32
conversion bound and original-accumulation fallback described above. Template
products skip zero coefficients while keeping every nonzero term in row order.

Scores are consumed directly in template/y/x order rather than allocating a
complete floating-point score image for each variant. Zero scores are still
visited, since the original best-match scan can select a zero-quality candidate
when stronger candidates fail its geometry predicate. Blank-crop behavior,
strict best-score comparisons, tie order, predicate calls, coordinate mapping,
templates and acceptance thresholds remain unchanged.

The energy table and sparse coefficients are local to the current cropped
search and are dropped when it returns. There is no retained full-page table,
new thread pool or change to UI rendering/progress.

An independent imageproc reference compares every score bit and its scan order
on blank, dense binary and gray images, including zero templates, equal-size
templates and windows above the f32 exactness bound. A preserved best-match
scan checks clipped searches, equal matches, rejected leading candidates,
fully rejected searches and zero-quality fallbacks for clefs, digits,
accidentals and dynamic glyphs.

Release measurements on the same Windows ARM64 machine, with two staff workers
and no concurrent OMR job or build, compare the version immediately before this
change with the streaming matcher. The original PDF uses one balanced A-B-B-A
series; the dense fixture uses two such series because its first series had
larger timing variation. All runs are included in these means:

| Recognition input | Before | After | Reduction |
| --- | ---: | ---: | ---: |
| Original 44-page PDF, page 1 only; two runs per version | 26.190 s | 24.694 s | 5.7% |
| Dense fixture, 16 populated staves, 384 notes and no rests; four runs per version | 6.114 s | 4.839 s | 20.9% |

On the original page, key-change detection falls from 2.057 to 1.602 s and the
later note/symbol reconciliation from 1.079 to 0.500 s. The dense fixture's
initial header/note/rest stage falls from 4.992 to 3.665 s. These are elapsed
stage times, not sums of overlapping worker durations. The first dense series
alone measured 17.1% less time and its repeat 24.6%; the table includes both.

All twelve runs reproduce their respective prior score JSON, MusicXML and
diagnostic files byte for byte: 102 notes, 108 rests and 411 diagnostics on the
original page; 384 notes, no rests and 400 diagnostics on the dense fixture.
No complete 44-page speed run was performed. Raw local reports are
`target/recognition-perf/symbol-correlation-comparison.json`,
`dense-symbol-correlation-comparison.json`, `dense-symbol-correlation-repeat.json`
and the combined `dense-symbol-correlation-all.json` in the same directory.

Validation: 203 library tests passed (11 manual/data-dependent tests ignored),
all-target/all-feature Clippy passed with warnings denied, and formatting and
diff checks passed. The native GUI remained alive during a 45-second recognition
probe with 1,132 window messages, a longest response of 283.9 ms after startup,
and no error log or stderr output.

## Staff workers and detailed profiling

Opening headers are recognized with at most two scoped workers. All header
workers finish before system-wide meter completion and shared symbol exclusions
are calculated. The initial rest, notehead and note-classification pass then
uses the same worker limit, with no overlap between the two phases.
Workers borrow the same binary page and staff geometry. They have
separate temporary search buffers; no full-page image is cloned for a worker.
Results are assembled in source staff order before the dependent stages run.
Staff-local contour, bow and hairpin searches later reuse the same worker limit.
Cross-system bow and wedge connections wait for every staff's ordered results.
Progress callbacks stay on the calling thread, and a bounded channel limits
queued results. Single-staff pages and machines reporting one available CPU
use the serial path. Later symbol rechecks and document recognition remain
sequential.

Opening headers and the initial note/rest pass have separate progress steps.
Reusing a single step for both staff counters previously made each page's
fraction jump backwards when the second counter restarted. Notation now has
13 steps, or 15 with lyric recognition; both GUI and CLI use this shared
progress sequence. Staff fractions use the number of completed worker tasks,
and only valid one-based staff counts are emitted. Regression checks cover
monotonic progress for one/two workers, multiple staves, empty/single-staff
pages, and scanned/existing-text lyric paths. The profiler now reports
`Detect staff headers` and `Detect notes and rests` separately; older reports
combine them as `Detect clefs, notes and rests`.

Validation of the progress correction: all 204 library tests passed (11 ignored),
with Clippy, formatting and diff checks passing. The original PDF's first page
emitted 195 nondecreasing progress events ending at 100%, with byte-identical
score JSON. The new Windows release binary's CLI emitted 65 nondecreasing
percentage updates from 0 to 100 on the dense fixture, wrote MusicXML, and
returned exit code 0.

### Staff-local span image preparation

Contour and hairpin masks now calculate source-row coordinates and staff-line
membership once per normalized image row. Source-pixel crossing checks are only
needed for pixels below the original threshold on a staff line; the earlier
loop also evaluated them for white pixels and rows away from staff lines.
Open-wedge masks likewise share their row's original line-exclusion predicate.

All three masks retain the original crop, Triangle resize, coordinate/rounding
expressions, strict comparisons and thresholds (180 for contours, 220 for
hairpins and open wedges). Crossings still read the full immutable source.
This changes neither the masks nor the later component extraction, fitting,
attachment, cross-system connections or candidate order. There is no retained
cache, additional image buffer, new worker or UI/progress change.

Independent copies of the original per-pixel loops compare every output byte
on white, black, gray and crossing-stroke source images. Cases cover every u8
input value, both thresholds, fractional staff spacings/scales, clipped source
coordinates and exact open-wedge line boundaries.

A balanced release comparison (two runs per version, no concurrent recognition
job/build/test) measured the original page at 23.868 s before and 23.648 s after.
Its span stage fell from 3.454 to 3.293 s. On the dense fixture, whole-page means
were 4.518 and 4.539 s, while the span stage fell from 0.631 to 0.590 s. The
component gain is about 5–6%; the small whole-page changes do not demonstrate
a substantial overall speedup. All eight score JSON, MusicXML and diagnostic
files were byte-identical to their prior references. The baseline profiler
predates the progress-display correction; its recognition algorithms are the
same, and the span-stage label is unchanged. Raw local reports are
`target/recognition-perf/span-preparation-comparison.json` and
`dense-span-preparation-comparison.json`.

### Staff-local articulation searches

Articulation proposals now use the same bounded, ordered staff-worker helper
as headers, notes and spans. Every worker reads the complete immutable score
and normalized binary page, including neighboring notes and symbol exclusions.
It can only assign a proposal to a note whose staff index matches its own.
Per-staff component/candidate iteration, nearest-note choices, strict rank
comparisons and tie order are unchanged. Only compact final proposals are
collected, in staff order, and applied after all workers finish.

This phase uses at most two workers, capped by available CPUs and the caller's
worker setting. It does not overlap another recognition phase or copy the full
page/score for each worker. Two staff-local crop/component buffers can coexist;
single-worker and single-CPU execution retains the serial path. Progress/UI
callbacks remain on the caller thread.

A multi-staff regression compares complete serialized scores and MusicXML for
one/two workers at three scales, including an empty middle staff, competing
nearby notes, staccato/tenuto marks, and existing manual articulations. Existing
cross-staff exclusions and complete-pipeline equivalence tests still apply.

A balanced Windows ARM64 release comparison used two staff workers, with no
concurrent build, test or OMR job. The original page uses two runs per version;
the dense fixture uses four per version, including a repeated balanced series
to investigate its larger variation. All runs are included in these means:

| Input | Whole page before | Whole page after | Articulation stage before | Articulation stage after |
| --- | ---: | ---: | ---: | ---: |
| Original 44-page PDF, page 1 only | 23.781 s | 22.830 s | 2.367 s | 1.280 s |
| Dense fixture, 16 populated staves, 384 notes, no rests | 4.493 s | 4.572 s | 0.0374 s | 0.0265 s |

The original page takes about 4.0% less total time, saving 0.95 s in the mean;
its articulation stage takes about 46% less time. The dense fixture's
articulation stage is about 29% faster, but its whole-page mean is 1.8% higher.
That short input has variation in other stages, and this comparison does not
establish a whole-page speedup for it. No full 44-page run was measured.

All twelve complete score JSON, MusicXML and diagnostic files are byte-identical
to their respective prior reference (102 notes/108 rests/411 diagnostics on the
original page; 384 notes/no rests/400 diagnostics on the dense fixture).
Raw local reports are `target/recognition-perf/articulation-workers-comparison.json`,
`dense-articulation-workers-comparison.json`, `dense-articulation-workers-repeat.json`
and the combined `dense-articulation-workers-all.json` in the same directory.

All 207 library tests passed (11 manual/data-dependent tests ignored), and
all-target/all-feature Clippy with warnings denied, formatting and diff checks
passed. The new GUI also passed a 45-second recognition probe during the library
tests: 1,048 window messages, maximum response 659.4 ms after startup, with no
error log or stderr output. A second 45-second probe without concurrent work
completed 1,144 window messages, with a maximum response of 241.4 ms after
startup and no error log or stderr output.

### Staff-local span searches

Each staff's curve extraction, ordinary bow candidates, hairpins and duplicate
suppression run as one read-only task, using at most two workers. Local bow
suppression only compares candidates on the same staff. Completed tasks are
gathered in source staff order before cross-system continuation detection,
wedge attachment/connection and the original stable final sort. Within each
staff, candidate order, arithmetic, templates, thresholds and note anchors use
the unchanged algorithms.

This phase starts after the earlier workers finish, without nested pools or
an increase in the existing two-worker limit. Workers borrow the immutable
score and binary source page, and retain only their staff-local work buffers.
The caller's worker setting applies to this phase too; single-staff pages
and single-CPU machines use the serial path. Progress stages and UI rendering
are unchanged.

Regression comparisons require identical full scores and MusicXML for mixed
local bows/hairpins across three staves and three scales. Cross-system bow
fixtures also compare serialized spans from one and two workers, including
anchors and continuation geometry. The complete serial/two-worker recognition
comparison continues to check the full pipeline.

A Windows ARM64 release comparison kept the existing two-worker setting in
both versions and ran before, after, after, before for each input, with no
concurrent recognition jobs, builds or tests:

| Input | Before runs | After runs | Before mean | After mean |
| --- | --- | --- | --- | --- |
| Imagasy page 1, 26 staves, 102 notes, 108 rests | 28.932 / 27.577 s | 26.200 / 25.845 s | 28.254 s | 26.023 s |
| Dense fixture, 16 staves, 384 notes, no rests | 6.673 / 6.838 s | 6.253 / 6.081 s | 6.756 s | 6.167 s |

Whole-page recognition took about 8% less time on Imagasy's first page and
about 9% less time on the dense fixture. The combined slur/tie/wedge stage
fell from a mean 5.771 to 3.671 seconds on Imagasy (about 36% less), and from
1.022 to 0.624 seconds on the dense fixture (about 39% less). Other stages
also varied, so the complete wall-time difference is an observation rather
than an isolated measurement of staff-task scheduling.

All eight complete score snapshots, MusicXML files and diagnostic lists
were byte-identical to their pre-change reference. These are two runs per
version/input, excluding import, rasterization, deskewing, export and GUI work.
They do not measure all 44 pages or establish the same speed ratio for every
score. Local data is in `target/recognition-perf/span-workers-comparison.json`
and `target/recognition-perf/dense-span-workers-comparison.json` when benchmark
artifacts are available.
The native GUI stayed responsive during a separate 45-second recognition
probe covering a complete first-page recognition: 1,134 window messages,
with a longest response of 285.7 ms after startup, and no error log or stderr
output. This checks responsiveness rather than pixel-level UI appearance;
the optimization changes no UI rendering or interaction code.

Compare identical recognition with one and two staff workers:

```sh
cargo run --release --locked --example profile_recognition -- INPUT serial 1 1 1
cargo run --release --locked --example profile_recognition -- INPUT parallel 1 1 2
```

The optional fifth argument selects one or two workers (default two). The
`operations` records in `timings.json` separate opening-header recognition,
rests, raw noteheads, candidate cleanup, note accidentals and note
classification for each staff. Their durations measure individual worker
operations and overlap in parallel runs; use `recognition_ms` and `stages`
for wall-clock comparisons. `staff_steps` records the intervals between
progress callbacks, which are not individual staff durations with two workers.
The library exposes these measurements through `recognize_with_timing` without
changing the existing recognition entry points or their callback requirements.

Regression tests force workers to finish out of order, check the two-worker
limit and callback thread, and reject partial results after a worker failure.
Serial/two-worker comparisons of two-staff fixtures at two scales require
byte-identical full scores and MusicXML.

The initial Windows ARM64 release-build comparison on page 1 of Imagasy
parallelized only the rest/note pass; opening headers still ran serially.
It ran in serial, parallel, parallel, serial order, with no concurrent builds
or tests:

| Staff workers | Run 1 | Run 2 | Mean |
| --- | --- | --- | --- |
| 1 | 75.230 s | 74.271 s | 74.751 s |
| 2 | 55.774 s | 54.882 s | 55.328 s |

Two workers reduced recognition time by about 26%, or 19.4 seconds per run.
The combined opening-header/note/rest stage fell from a mean 48.531 seconds
to 29.249 seconds. The serial operation timings isolate about 25.5 seconds
for raw noteheads and 14.5 seconds for rests; note accidentals take under one
second. These figures identify the costly searches rather than implying that
all note processing has the same cost.

All four runs produced byte-identical full scores, MusicXML and diagnostics
against the pre-parallelization result (102 notes, 108 rests). Measurements
exclude import, rasterization, deskewing, export and GUI work. They cover one
page and two runs per mode on this machine, rather than all 44 pages or other
hardware.

After rest-candidate reuse, a separate comparison parallelized the opening
headers as well. Both versions already used two workers for initial notes/rests.
It ran before, after, after, before on the same first page, without concurrent
recognition jobs, builds or tests:

| Opening headers | Run 1 | Run 2 | Mean |
| --- | --- | --- | --- |
| Serial, previous version | 40.445 s | 39.091 s | 39.768 s |
| Two workers | 35.082 s | 35.564 s | 35.323 s |

Recognition took about 11% less time, saving 4.4 seconds in the mean. The
combined opening-header/note/rest stage fell from 21.751 to 18.246 seconds.
Individual header timings overlap in the new version and must not be summed
as elapsed page time. Every score snapshot, MusicXML file and diagnostic list
was byte-identical to the previous result (102 notes, 108 rests, 411 findings).
These are two runs per version on page 1, excluding import, rasterization,
deskewing, export and GUI work; they do not measure all 44 pages. The comparison
data is in `target/recognition-perf/header-workers-comparison.json` when the
local benchmark artifacts are available.
The native GUI stayed responsive during a separate 20-second recognition
probe: 496 window messages, with a longest response of 280.5 ms after startup,
and no error log or stderr output.

## Reusing rest candidates during symbol rechecks

The initial staff pass keeps ordinary-rest matches before completion checks,
sorting and duplicate suppression. Later key/clef/meter/dynamic/navigation
exclusions filter that original candidate list, then repeat the original
completion and priority rules. This preserves alternatives hidden by a
previously preferred match, including ties and shorter hook patterns that
become available after a longer candidate is excluded.

The cache borrows the current binary image and stores candidate scores/bounds,
initial exclusions, geometry bits and counted multimeasure rests. Counted
multimeasure recognition depends on pixels and geometry rather than headers,
and retains its original priority. No normalized or native scan copy is kept
in the cache. Caches are dropped when the page's recognition returns. Cached
results require identical staff geometry/index and all initial exclusions;
removing an exclusion or changing geometry/index invokes the full original
search on the borrowed source image.

A preserved pre-cache implementation checks complete rest outputs at three
scales with growing clef/key masks, changed geometry, removed masks and moved
staff indices. Tests also cover restored alternative candidates and counted
multimeasure-rest priority. Measure subsequent rechecks separately from the
initial search with:

```sh
cargo test --profile ci --locked --lib rest_candidate_recheck_timing -- --ignored --nocapture --test-threads=1
```

A local Windows ARM64 release comparison kept two staff workers in both
versions and ran before, after, after, before on page 1 of Imagasy, with no
concurrent recognition jobs, builds or tests:

| Rest rechecks | Run 1 | Run 2 | Mean |
| --- | --- | --- | --- |
| Fresh searches, previous version | 48.383 s | 46.813 s | 47.598 s |
| Reused candidates | 38.742 s | 38.618 s | 38.680 s |

Recognition took about 19% less time, saving 8.9 seconds in the mean. The
combined key/time and later-symbol recheck stages fell from about 9.54 seconds
to 1.14 seconds. The initial header/note/rest stage stayed near 21.5 seconds.
All four full score snapshots, MusicXML files and diagnostics were byte-identical
to the pre-cache result (102 notes, 108 rests). These are two runs per mode on
the first page, excluding import, rasterization, deskewing, export and GUI work;
they do not measure all 44 pages.

The synthetic component fixture kept 269 candidates with 12,288 bytes of raw
candidate-buffer capacity. Initial preparation took 78.2 ms. Three subsequent
full searches took 190.7 ms versus 0.278 ms with reuse. This measures subsequent
rechecks on that fixture; it is not the whole-page speed ratio or the total
memory use of the cache/application.

## Early notehead search filters

Filled/whole-head matching applies the original symbol exclusions, staff-pitch
snapping tolerance and filled-head/open-hole overlap test before correlation.
An occupancy integral rejects entirely zero windows without a pixel comparison;
every nonzero grayscale value counts as occupied. The vertical snapping check
is constant within a normalized row and is evaluated once per row/template.

Remaining windows retain the original row-ordered f32 source-energy and
dot-product sums, normalization, thresholds, coordinates and candidate order.
Zero template coefficients do not contribute to the dot product. Accepted
scores retain their exact bits. The native hollow-head search and subsequent
duplicate suppression are unchanged. Occupancy buffers belong to the current
staff search and are released after it, rather than retained across pages.

Dense-reference tests compare score bits and candidate order for all cached
head sizes, grayscale noise, clipping, geometric boundaries, known-symbol
exclusions and overlapping open heads. Complete head lists also match after
duplicate suppression on two-staff fixtures with filled/open heads and ledger
notes at three scales. A manual component timing is available with:

```sh
cargo test --profile ci --locked --lib notehead_matching_timing -- --ignored --nocapture --test-threads=1
```

After the other recognition process was closed, a Windows ARM64 release
comparison kept two staff workers in both versions and ran before, after,
after, before on page 1 of Imagasy without concurrent builds, tests or
recognition jobs:

| Head matching, isolated runs | Run 1 | Run 2 | Mean |
| --- | --- | --- | --- |
| Dense, previous version | 55.925 s | 55.122 s | 55.523 s |
| Early filters and sparse dot product | 47.528 s | 47.186 s | 47.357 s |

The isolated comparison reduced recognition time by about 15%, saving 8.2
seconds in the mean. Summed individual-worker notehead durations fell from
26.9 to 11.3 seconds (about 58% less); these operations overlap. Full score
snapshots, MusicXML and diagnostics were byte-identical in all four runs.
These are two measurements per mode of the first page, excluding import,
rasterization, deskewing, export and GUI work; all 44 pages were not timed.

An earlier comparison with the same run order was made while the separate
recognition process was still active:

| Head matching | Run 1 | Run 2 | Mean |
| --- | --- | --- | --- |
| Dense, previous version | 67.347 s | 66.573 s | 66.960 s |
| Early filters and sparse dot product | 56.336 s | 55.060 s | 55.698 s |

Recognition took about 17% less time, saving 11.3 seconds in the mean. Summed
individual-worker notehead timings fell from about 34 to 13 seconds; these
overlap and are not whole-page wall-clock durations. All four full score
snapshots, MusicXML files and diagnostics were byte-identical to the previous
result (102 notes, 108 rests).

A separate existing recognition process was active throughout these four runs.
Its CPU use was recorded alongside each run (about 100--135 CPU-seconds per
profiler run). These measurements compare versions under concurrent load;
they must not be compared directly with the earlier idle-machine staff-worker
measurements, nor treated as an isolated benchmark of all 44 pages. Import,
rasterization, deskewing, export and GUI work are excluded from recognition time.
The synthetic component timing measured 1.976 seconds for three dense searches
and 0.169 seconds for three filtered searches, under the same concurrent load;
that ratio applies to the matcher fixture rather than whole-page recognition.

## Shared symbol templates

Accidentals, filled/open/whole heads, both flag directions and ordinary rests
reuse immutable templates initialized once per process. Each family retains
the original glyph rasterization, rounded dimensions, padding, scale sequence
and candidate order. The prepared-template matcher uses the same correlation,
coordinate mapping, tie handling and filters as the original on-demand path.

The cache has a fixed set of sizes and keeps no page images or page-dependent
search results. Independent families initialize lazily through `OnceLock` and
are shared across pages and workers. Pixel-exact reference tests cover all
cached shapes; matching tests compare score bits and coordinates, including
equal matches, rejected leading matches, clipped searches and blank images.

Measure preparation separately from image search and recognition:

```sh
cargo test --profile ci --locked --lib template_preparation_timing -- --ignored --nocapture --test-threads=1
```

This compares 100 uncached preparations with 100 accesses to warmed templates
and reports the fixed pixel-buffer size. Its speed ratio applies to template
preparation alone, rather than the complete recognition pipeline.

A local Windows ARM64 run cached 142 images with 51,776 pixel-buffer bytes.
First initialization took 4.1 ms; 100 uncached preparations took 376.7 ms.
On page 1 of Imagasy, recognition took 79.006 seconds before caching and
78.657 seconds after caching. These single runs do not establish a meaningful
whole-page speed improvement. Score snapshots, MusicXML and diagnostics were
byte-identical.

## Preparing recognition images

Staff/ledger-line membership is calculated once per native image row. The
cleanup reads rows directly from the original grayscale image into one output
buffer, replacing a copied source crop and its cleanup clone. Rows outside the
line mask use a simple exact-zero ink conversion. Rows inside it retain the
original crossing rules and the crop's own border restrictions. Triangle
resampling and coordinate calculations use the original operations.

A pixel-by-pixel reference checks output pixels and coordinate bits for gray
and binary input values, fractional staff positions and spacings, clipped
edges, and all cleanup margins. Measure this component independently:

```sh
cargo test --profile ci --locked --lib image_preparation_timing -- --ignored --nocapture --test-threads=1
```

The timing compares 50 preparations of a 1160-by-490-pixel native crop with
the original implementation. It measures cleanup and resampling together.
On the same Windows ARM64 machine, these preparations took 887.0 ms with the
original implementation and 501.0 ms with row-based cleanup, about 44% less
time for this component. This component measurement excludes template matching
and the rest of recognition.

With both template caching and row-based preparation, recognition of the same
first page took 76.820 seconds versus the 79.006-second baseline, about 3% less
time in this single comparison. The serialized score, MusicXML and diagnostics
were all byte-identical (102 notes, 108 rests). This is a modest observed
whole-page difference, not a repeated benchmark or a measurement of all 44 pages.

## Preparing articulation searches

Articulation cleanup tests staff-line membership once per image row and visits
only rows within the original line tolerance. Pixels already equal to white
need no further checks. Remaining pixels use the original horizontal-continuity
and vertical-crossing conditions, reading the unchanged full source image,
including neighbors outside the search crop. Crop dimensions, component
labeling, candidate grouping, templates and selection rules stay unchanged.
No additional image buffer is retained.

Staves with no notes skip the articulation component search entirely: a
proposal can only attach to a note on its own staff. This does not crop or
erase pixels shared with neighboring searches. A regression with overlapping
search crops checks that an empty row leaves its neighbor's articulation
and nearest-note assignment intact.

A preserved pixel-by-pixel implementation checks exact output for binary and
gray pixels, crossing strokes, fractional staff positions/spacings and clipped
crop boundaries. The existing articulation tests cover accepted glyphs, rejected
foreign shapes and nearest-note assignment at multiple scales. Measure cleanup
separately with:

```sh
cargo test --profile ci --locked --lib articulation_image_timing -- --ignored --nocapture --test-threads=1
```

A local optimized test run took 963.2 ms for 26 original cleanups of a synthetic
6000-by-600-pixel staff crop, versus 87.9 ms with row-based cleanup. These
timings include copying the input crop but exclude component labeling and
articulation matching; the ratio does not describe complete page recognition.

An intermediate Windows ARM64 release comparison measured row cleanup alone,
before skipping empty staves. Two before/after/after/before cycles on page 1
of Imagasy gave means of 35.487 seconds before and 35.183 seconds after
(four runs per version). The accidentals/articulations stage consistently fell
from 4.477 to 3.679 seconds, about 18%, but whole-page time differed by less
than 1%, with overlapping ranges. This does not establish a substantial
whole-page improvement from cleanup alone. All eight score snapshots,
MusicXML files and diagnostic lists were byte-identical. The intermediate
data is in `target/recognition-perf/articulation-rows-comparison.json` when
local benchmark artifacts are available.

With both row cleanup and empty-staff skipping, a fresh comparison ran
before, after, after, before on the same first page, with two staff workers
and no concurrent recognition jobs, builds or tests. Ten of its 26 staves
have no notes and need no articulation search:

| Articulation search | Run 1 | Run 2 | Mean |
| --- | --- | --- | --- |
| Original cleanup, every staff | 37.649 s | 36.670 s | 37.159 s |
| Row cleanup, staves with notes | 34.425 s | 33.611 s | 34.018 s |

The accidentals/articulations stage fell from a mean 4.520 seconds to 2.354
seconds, about 48% less. Whole-page time was about 8% lower in this comparison;
unmodified stages also varied, so the complete 3.1-second observed difference
must not be attributed solely to the articulation changes. For example,
slur/tie/wedge detection varied from 5.316 to 6.409 seconds in the baseline
runs. The measured articulation-stage saving is about 2.2 seconds per run.
All four full score snapshots, MusicXML files and diagnostics were byte-identical
to the pre-change result (102 notes, 108 rests, 411 findings). These two runs
per version measure only page 1, excluding import, rasterization, deskewing,
export and GUI work; they do not measure all 44 pages. The final comparison
data is in `target/recognition-perf/articulation-search-comparison.json`
when local benchmark artifacts are available.
The native GUI stayed responsive during a separate 45-second recognition
probe covering the later pipeline: 1,144 window messages, with a longest
response of 276.5 ms after startup, and no error log or stderr output.

## Excluding recognized symbols

Recognition shares known symbol bounds across neighboring staves. Ledger-note
searches reach into adjacent rows, where clef loops and key or meter signs can
look like notes. Opening headers are available before the first note/rest pass;
clef, key and meter changes, dynamics and repeat signs extend the exclusions as
they are recognized. Affected rows are rechecked with the combined bounds.
A new symbol triggers reclassification when it crosses the staff, covers an
accepted rest or intersects a cached head's possible accidental/head search.
An actual clef change always rechecks its own row for the new pitch mapping.

Known-symbol notehead candidates are rejected before hole-template validation,
duplicate suppression, stem cleanup and accidental classification. Later passes
filter the cached candidates before classification as well. This saves work on
glyph fragments and keeps them from influencing real notes' stems and beams.
Template sizes and confidence thresholds remain unchanged.

Exclusions use symbol rectangles with the existing notehead tolerance. Ledger
searches retain their vertical reach, and original scan pixels remain intact.
Foreign symbol bounds exist only in temporary recognition views; saved headers
retain their own clefs, meters and key signs. A synthetic three-staff regression
checks sharp and flat keys at two scales and preserves real ledger notes while
excluding notes and rests on every recognized header.

On the original first page of Imagasy, four false notes on neighboring staves'
clef/meter symbols disappear. All 102 remaining notes, headers, rests and
barlines stay unchanged; bow geometry and physical note anchors stay unchanged
as their stored note indices shift. The resulting 102 notes and 108 rests avoid
all 149 recognized symbol rectangles. Selective rechecking skips three of the
19 row passes required by the unpruned symbol-sharing version, with a
byte-identical complete score. This is a first-page validation; recognition
timings from these runs had concurrent test/recognition workloads and are not
used as a speed benchmark for the complete 44-page document.

## Document-wide export checks

Each completed page invalidates the document's export diagnostics. Previously,
the next UI frame checked every completed page synchronously. Overlapping bow
checks repeatedly rebuilt and sorted the same part/staff reading order. An
index now builds that order once per export or inspection.

Automatic desktop checks run on a background worker using score snapshots,
without copying scans or display resources. Only one check runs at a time;
changes during a check invalidate its result and schedule the current document
after it finishes. Results from older document revisions or languages are
discarded. Severity counts and filter indices are cached with each result,
so status rendering does not scan every finding on each frame. Explicit export
and navigation checks still obtain current results synchronously when needed.

A local Windows ARM64 release-build comparison repeated the recognized first
page of Imagasy to isolate document-check scaling:

| Repeated pages | Before | After |
| --- | --- | --- |
| 1 | 0.003 s | 0.003 s |
| 4 | 0.025 s | 0.007 s |
| 8 | 0.297 s | 0.021 s |
| 16 | 4.581 s | 0.099 s |
| 22 | 15.179 s | 0.249 s |
| 44 | not measured | 1.530 s |

Findings were byte-identical for all compared sizes through 22 pages, and
MusicXML was byte-identical for the compared 1-, 4- and 8-page documents.
These timings measure diagnostics only, excluding image loading, recognition,
and native rendering. They repeat one page rather than measuring all 44
different pages of the original score.

To measure checks and 100 status/panel frames with a saved score snapshot:

```powershell
$env:LIBREOMR_PERF_SCORE = 'path/to/page-1.json'
cargo test --profile ci --locked --bin libreomr performance_large_document_checks_and_status_frames -- --ignored --nocapture --test-threads=1
```

The test uses tiny blank images and repeats the score for 1, 8, 22 and 44 pages.
Without the environment variable it uses a synthetic score. It measures CPU
work with no native window or GPU rendering.

## Desktop display

The desktop app reuses a page's notation layout until an edit, undo/redo,
inherited meter or display density changes. Selection, scrolling and zooming
reuse the layout. Anchor drags retain their coordinate mapping until release.
The scan checks measure durations only for staves intersecting the viewport.

Inactive pages release their scan textures, notation glyph textures and layout.
Returning to a page rebuilds these resources. Original grayscale images, score
data and undo history remain in memory; memory use still grows with page count.
This trades some page-switch work for a bounded number of scan textures.

Recognition progress uses thumbnails with at most 1600 pixels per side, while
preserving original page coordinates. Analysis and saved projects use the full
image. Display images are resized and converted to RGBA in background workers;
the UI keeps the previous texture visible until its replacement is ready.
Completed-page display textures are limited to 4096 pixels per side or the
renderer limit, whichever is smaller. Completing recognition upgrades a progress
thumbnail without clearing the visible image. PNG encoding when saving reads
the image buffer directly.

## Reproduce the UI timing

```sh
cargo test --profile ci --locked --bin libreomr performance_large_score_frames \
  -- --ignored --nocapture
```

The fixture repeats the demo staff to create 40 staves on a 1200 × 7500 pixel
page. After five warm-up frames it builds the scan and preview UI 100 times at
1280 × 820 points. A local before/after run measured **18.2 ms before** and
**3.8 ms after** for those 100 frames. This measures UI CPU work without a
native window or GPU rendering, not end-to-end frame latency or recognition
speed. Timings vary by machine and score.

Memory savings follow from the buffer sizes:

| Allocation | Before | After |
| --- | --- | --- |
| Progress grayscale copy, 4000 × 6000 page | 24 MB per update | 1.71 MB per update |
| Corresponding progress RGBA texture | 96 MB | 6.82 MB |
| Scan RGBA textures after visiting N such pages | N × 96 MB | ≤ 44.73 MB for the active page |
| Temporary grayscale copy during PNG encoding | 24 MB | none |

These are decimal buffer sizes, not measurements of total process memory.
Renderer and allocator overhead, original images, recognition workspaces and
undo snapshots are additional. Progress thumbnails and scan texture lifetimes
have regression tests in `src/app/performance_tests.rs`; cache tests cover
navigation, edits and undo/redo. The existing interaction suite covers anchor
dragging and meter inheritance across page edits and reordering.

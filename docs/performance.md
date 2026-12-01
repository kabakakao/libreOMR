# Large-score performance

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

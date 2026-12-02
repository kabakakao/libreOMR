# libreOMR

<p>
  <img src="assets/libreomr-logo.png" alt="libreOMR – music notation in an open scanning frame" width="480">
</p>

libreOMR is a desktop application for optical music recognition on Linux,
Windows and macOS. It turns score images into editable recognition proposals:
open a score, review notes and symbols, correct mistakes and export the result
as MusicXML. All files are processed locally.

**This project is an early prototype.** Recognition uses heuristics and symbol
templates. Results require musical review and correction.

## Features

- Import PDF, PNG, JPEG, TIFF and BMP, including multipage PDFs and TIFFs.
- Recognize and edit notes, rests, clefs, accidentals and time signatures.
- Group systems connected by brackets or shared barlines into separate parts
  continuing across pages, including systems with brackets for instrument groups.
- Optionally recognize lyrics from typeset PDFs and scans using bundled offline Rust OCR.
  Edit verses and syllables above or below staves, and include them in the
  preview, saved projects and MusicXML export.
- Review and add articulations, dynamics, slurs, ties and repeat marks.
- Compare the original image, recognized objects and notation preview directly.
- Select and edit multiple notes/rests together, including voices and tuplets.
- Undo corrections and save projects with embedded score images.
- Export all pages together as MusicXML 4.0 for further work in tools such as MuseScore.
- Use English or German, with the system language selected by default.
- Choose light, dark or system appearance in Settings.

## Screenshots

The screenshots show the first page of Bach's **Partita in A minor for solo
flute, BWV 1013**, using Jacob Shapiro's public-domain typesetting from the
[Mutopia Project](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1528).
The [sample PDF](examples/public-domain/bach-bwv1013.pdf) is included for trying
the app; its [source and rights](examples/public-domain/README.md) are documented.
The proposals shown are not a finished, corrected transcription.

**Score image, recognized objects and preview**

![libreOMR in light mode showing Bach's Partita, highlighted recognition proposals and notation preview](assets/screenshots/overview.png)

**Review and correct individual notes**

![Correction view with a selected note, object preview and editable properties](assets/screenshots/correction.png)

**Dark mode**

![libreOMR in dark mode with a light score page and correction tools](assets/screenshots/dark.png)

**Language and appearance settings**

![Settings window with language selection and system, light and dark appearance](assets/screenshots/settings.png)

## Install and run

### Download a package

Published versions are available from
[GitHub Releases](https://github.com/kabakakao/libreOMR/releases).
The [0.3.1 release notes](docs/release-notes/0.3.1.md) describe faster recognition,
percussion and inline clef changes, and responsive diagnostics for large scores.
The [0.3.0 release notes](docs/release-notes/0.3.0.md) describe command-line export,
large-score display improvements and beam editing. The
[0.2.0 release notes](docs/release-notes/0.2.0.md) describe multi-part scores,
lyrics and offline OCR, voice editing, and bows and dynamic wedges across systems.

| Platform | Package |
| --- | --- |
| Windows x86_64 | ZIP containing `libreomr.exe` |
| Windows ARM64 | ZIP containing a native ARM64 `libreomr.exe` |
| Linux x86_64 | TAR.GZ containing `libreomr` |
| macOS Apple Silicon | ZIP containing `libreOMR.app` |

Extract the entire archive for your platform, then start the application.
On macOS, copy `libreOMR.app` to Applications. The app is not yet signed or
notarized, so macOS may require approval in **System Settings > Privacy & Security**.
Intel Macs are not supported.

The Windows executable makes PowerShell and CMD wait for completion and return
the actual exit code. On Windows 11 24H2 or newer, the application manifest also
prevents a console window when launched from Explorer. On older Windows versions,
the desktop app immediately closes a newly allocated console; it may briefly
flash during startup. The EXE embeds icons at multiple resolutions for Explorer
and shortcuts. The macOS bundle includes
Finder and Dock icons with Retina resolutions.

Linux requires a graphical X11 or Wayland session and the system libraries
for XKB, Wayland and EGL. File dialogs use `xdg-desktop-portal` with a backend
appropriate for your desktop environment.

The Linux archive also includes a desktop entry and application-menu icons.
Extract it to a permanent location, then run the following from that directory
to install the menu entry for the current user without administrator privileges
(Python 3 required):

```sh
python3 install-desktop.py
```

The entry starts the app from this directory. Run the command again if you move
the directory. Files are installed in `applications` and `icons/hicolor` under
`${XDG_DATA_HOME:-~/.local/share}`.

On Windows, the build includes the **wgpu renderer using Direct3D 12**. No
additional OpenGL driver or separately downloaded OpenGL DLL is required.
Windows 10/11 and working Direct3D 12 support in Windows and the graphics driver
are required.

Desktop startup and runtime errors appear in a native error dialog, even if the
main window could not open. The dialog includes technical details and the error-report
path. On Windows this is normally `%LOCALAPPDATA%\libreOMR\error.log`, falling
back to `%TEMP%\libreOMR\error.log`. Rust panics are also reported and logged
with a stack trace. Attach the report when filing an issue.

For graphics problems, first update Windows and the graphics driver from your
device manufacturer; in virtual machines, also check the guest tools. If a
Vulkan driver is available, you can try this alternative to Direct3D 12 in PowerShell:

```powershell
$env:WGPU_BACKEND = 'vulkan'
.\libreomr.exe
```

This setting applies to the current PowerShell session. Clear it with
`Remove-Item Env:WGPU_BACKEND`.

Each release includes the public Bach example, license notices and SHA-256
checksums. You can also build libreOMR from source.

### Build from source

Install a [Rust toolchain](https://rustup.rs/) version **1.94** or newer.
Run the following commands from the project root.

macOS also requires Xcode Command Line Tools. Windows requires the MSVC build
tools and Windows SDK. On Debian/Ubuntu, install the system dependencies with:

```sh
sudo apt-get install build-essential pkg-config libxkbcommon-dev libwayland-dev libegl1-mesa-dev
```

Build and run the application:

```sh
cargo run --release --locked
```

Or build without running:

```sh
cargo build --release --locked
```

The executable is `target/release/libreomr`, or `target/release/libreomr.exe`
on Windows. To create and open a local macOS bundle on an Apple Silicon Mac:

```sh
sh scripts/build-macos-app.sh
open target/release/libreOMR.app
```

## Usage

### Command-line arguments

Pass a file to open it directly in the desktop app. libreOMR detects saved
recognition projects (JSON, including older single-page projects) and score
documents (PDF, PNG, JPEG, TIFF, BMP) automatically:

```sh
libreomr "score.pdf"
libreomr "score.libreomr.json"
```

Use `--cli` with one input file to recognize and export without opening any UI.
All pages are exported together. Saved projects retain their corrections and
are exported without running recognition again.

Headless recognition uses the default recognition options, with lyric OCR
disabled. Lyrics already present in saved projects are preserved.

```sh
libreomr "score.pdf" --cli
libreomr --cli "score.pdf" --out "exports/result.musicxml" --silent
```

Without `--out`, the input extension is replaced by `.musicxml` in the same
directory (`score.pdf` becomes `score.musicxml`). `--out` specifies the entire
destination path, including the filename; relative and absolute paths are
accepted, and the parent directory must exist. An existing output is replaced
only after a successful export. The input file cannot be used as the output.

`--out` and `--silent` require `--cli`. Progress updates a single line in the
terminal, followed by a final export message with the number of notices. Long
statuses are shortened to fit the terminal width. Redirected stdout uses plain
log lines with full export notices and no cursor controls; repeated identical
updates are omitted. `--silent` suppresses all of these, including the success message. Errors
always go to stderr, with no error dialogs in CLI mode. Exit codes are **0** for
success, **1** for loading, recognition or export errors, and **2** for invalid
arguments. Use `--help` for usage, and `--` before a filename beginning with `-`.
On Windows, use `.\libreomr.exe`. PowerShell and CMD automatically wait until
recognition and export finish; no pipeline or wrapper is needed. In PowerShell:

```powershell
.\libreomr.exe "C:\Scores\score.pdf" --cli --silent
$LASTEXITCODE
```

### 1. Open a score

The app starts with a generated score example. Choose **File > Open image**
and select one or more files. The included
[Bach example](examples/public-domain/bach-bwv1013.pdf) is a useful starting point.
PDF and multipage TIFF files get a separate tab for each page. Pages are analyzed
sequentially in the background.
PDF pages render at up to 300 dpi. Large pages are scaled down to at most
10,000 pixels per side and 64 megapixels while preserving their aspect ratio.
Only the active page keeps its display textures; recognition progress uses
smaller thumbnails. Original page images remain available at full resolution.
See [Large-score performance](docs/performance.md) for measurements and limits.

Use **File > Add pages**, or the **+** beside the tabs, to add more pages.
Drag tabs to reorder them; this also determines export order. **Fit**, the zoom
buttons and the percentage control help you navigate the score image.

### 2. Review and correct recognition

Select an object in the scan, object list or preview. The **Correction** panel
on the right lets you edit its properties, such as pitch, accidental, note value,
dots or articulation. **Beaming** offers **Single note**, **Beam start**,
**Beam middle** and **Beam end** for eighth notes and shorter. Set a start and
end within one voice, with any middle notes between them. Recognized beam groups
appear in the preview and MusicXML export, including secondary beams and hooks
for mixed note values. Incomplete groups display as individual notes.
The object preview shows the selected symbol; the notation
preview below shows the current staff. In **Details**, expand **Object properties**,
**Lyrics**, **Staff information** or **Part assignment** to work on one area at a
time. Selecting an object opens its properties automatically. The **Objects**
list likewise keeps one staff expanded at a time.
Less common note settings (tuplets, grace notes, small noteheads and articulation)
are grouped under **Notation options**; a count indicates active options.

Move or delete incorrect objects. Use the score image's context menu to insert
missing notes, rests and other symbols. Clef, key signature and time signature
are available under **Staff information**. You can undo and redo changes.

Use **Ctrl-click** (**Cmd-click** on macOS) to add or remove notes and rests
from the selection. **Shift-click** selects a range in the scan, preview or
object list. Shared edits include voice, duration, dots, tuplets and review
status; notes also support shared beaming, notehead size, grace status and articulation.
Mixed values stay unchanged until explicitly edited. Each shared edit, including
deletion, can be undone in one step.

For cue notes, assign the selected notes and rests to **Voice: 2**. Each voice
starts at the measure boundary and is checked and exported independently; add
preceding rests for later entries. In polyphonic measures, odd voices have
upward stems and even voices downward stems, with rests offset accordingly.
Notes sharing a head can be selected by their individual stems. Small noteheads
change size independently of voice; grace notes do not add measure duration.
Simultaneous notes of the same value in one voice share a stem and, where
applicable, a flag, including unbeamed chords. Each head remains selectable.
Rest tuplets support **Triplet 3:2**, **Septuplet 7:4** and custom ratios.
Multimeasure rests retain their duration during shared duration/dot/tuplet edits.

For slurs, ties, crescendos and decrescendos, drag the endpoint handles onto notes or select the start and
end notes under **Object properties**. Attached endpoints follow note corrections.
**Flip bow** switches the bow above/below the notes. Select two notes before
adding a bow to connect them directly, including across system breaks on the
same page. This also works for dynamic wedges: their opening continues across
system breaks. Both scan and preview show separate segments; MusicXML keeps
one matching start/end pair across systems. Free wedge endpoints remain available.

Confirm a reviewed object with the circle in the object list. **F6** jumps to
the next unreviewed object. Confirmation records your review; the rest of the
score still needs checking.

### 3. Check measures and export notices

Colored measure regions indicate whether the sum of recognized note values
matches the time signature. Click **Export check** to open the list of problems
and unreviewed objects. Select an entry to navigate to its location. Correct
missing information and inconsistent durations before exporting. Pickup measures
may intentionally be incomplete.

Use **Ctrl+click** on Windows/Linux or **Cmd+click** on macOS to add or
remove objects from the selection in the scan, preview or object list.
**Shift+click** selects a range in staff/position order; **Ctrl/Cmd+A** selects
all objects (respecting the current-staff filter). The Details panel can change
the note value or **Voice** for the selection. Delete removes the selection;
each shared edit is one undo step.

Notes and rests support **Voice 1-255** within one five-line staff. Assign each
independent rhythmic line to a voice in Details, including its rests. New notes
and rests inherit the last selected voice. Measure checks and MusicXML export keep
voice durations separate; the preview uses opposing stems. Existing projects
without voice assignments use voice 1. Automatic recognition still requires
manual review and does not reconstruct independent voices.

### 4. Save a project

**File > Save** writes a `.libreomr.json` file containing all pages as embedded
images, their order and your corrections. Resume with **File > Open project**;
the original image files are no longer needed.

**Recognize again** replaces the active page's proposals and corrections. Save
the current state first if you need to keep it.

Lyric recognition is **off by default**. Use **File > Recognize lyrics on this
page** to add lyric proposals after recognizing the notes. This keeps note
corrections and existing lyrics, and can be undone in one step. Text from PDF
pages is retained even when lyric recognition is off; scanned text OCR runs
only when requested. Existing projects keep their saved lyrics.

To include lyrics in future imports and **Recognize again**, enable
**Recognize lyrics automatically** in **Settings**. Disabling the setting does
not remove lyrics already in the project. Lyric proposals can misinterpret
performance directions or music symbols and still need review.

### 5. Export MusicXML

**File > Export MusicXML** writes all pages in tab order to a `.musicxml` file.
Open it in a notation program such as MuseScore for further editing. Saving and
exporting become available once every page has been analyzed successfully.

Export uses the current state, including unreviewed objects. Read the notices
after export and check the result in your notation program. Also save the
libreOMR project if you want to resume corrections later.

### 6. Choose language and appearance

Open **Settings** with the gear button at the top right. **Language** offers
**System default**, **English** and **Deutsch**. System default uses German for
German system locales, including Germany, Austria and Switzerland, and English
for other locales. **Theme** offers **Follow system**, **Light** and **Dark**.
Both preferences default to the system and take effect immediately. Choices
are saved automatically for the current user and restored on the next launch.

Settings are separate from score projects and stored in:

| Platform | Settings file |
| --- | --- |
| Windows | `%APPDATA%\libreOMR\settings.json` |
| macOS | `~/Library/Application Support/libreOMR/settings.json` |
| Linux | `${XDG_CONFIG_HOME:-~/.config}/libreOMR/settings.json` |

Native file dialogs and operating-system buttons follow the operating system's
own language. See [Localization](docs/localization.md) for the language-file format
and instructions for adding translations.

## Keyboard shortcuts

Use **Cmd** on macOS and **Ctrl** on Linux and Windows.

| Shortcut | Action |
| --- | --- |
| Cmd/Ctrl + O | Open score images |
| Cmd/Ctrl + Shift + O | Open project |
| Cmd/Ctrl + S | Save project |
| Cmd/Ctrl + Z | Undo |
| Cmd/Ctrl + Shift + Z | Redo |
| F6 | Next unreviewed object |
| Delete / Backspace | Delete selected object |
| Escape | Close context menu or clear selection |

For selected notes and rests, **1, 2, 4, 8** set whole, half, quarter and eighth
values; **6, 3, 9** set 1/16, 1/32 and 1/64. **.** adds a single dot, **:** adds
two dots and **0** removes dots. For notes, **#**, **b** and **=** set a sharp,
flat or natural. The **?** in the Correction panel shows editing shortcuts.

## Current limitations

libreOMR is primarily suitable for trying the workflow on clear, printed
single-part scores. Skewed or damaged scans, dense beaming, unfamiliar fonts
and overlapping symbols can cause missing or incorrect proposals.

Systems connected by brackets or shared barlines can be proposed as parallel
parts, with editable part assignments and names. Brackets for instrument groups
within a connected system do not restart the part numbering.
Unassigned staves retain the continuous single-part workflow.
Full reconstruction of independent voices sharing a staff, complex
orchestral grouping and instrument transposition are not implemented. Lyric
recognition currently uses an existing PDF text layer; text OCR for scanned
PDFs and image files is not implemented. Syllable alignment needs review,
especially when notes are missing or words continue across systems.
The preview shows the edited recognition
state, including editable beam groups; original page layout is not reconstructed faithfully. Error-free
transcription of arbitrary scores is not currently achieved.

## License

libreOMR is licensed under the **GNU General Public License v3.0 or later**
(`GPL-3.0-or-later`); see [LICENSE](LICENSE) for the full text. Modified versions
must also comply with the GPL when distributed.

Bundled components retain their own licenses. The Bravura font uses the
[SIL Open Font License 1.1](assets/Bravura-LICENSE.txt), and the
[Bach example](examples/public-domain/README.md) is public domain.

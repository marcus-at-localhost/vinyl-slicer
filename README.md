# Vinyl Slicer

[![Latest Release](https://img.shields.io/github/v/release/marcus-at-localhost/vinyl-slicer?label=release)](https://github.com/marcus-at-localhost/vinyl-slicer/releases/latest)
[![Release Build](https://github.com/marcus-at-localhost/vinyl-slicer/actions/workflows/release.yml/badge.svg)](https://github.com/marcus-at-localhost/vinyl-slicer/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Vinyl Slicer detects the pauses between tracks on a digitized vinyl side and writes non-destructive cut lists or tagged audio files, replacing manual marker placement in tools like iZotope RX or LosslessCut.

It ships as a single portable executable with both an interactive desktop editor for reviewing and refining cuts and a command-line interface for batch-processing folders.

![Demo side zoomed into the pause between track 03 and track 04](docs/editor-gap.png)

The built-in demo side, zoomed into a pause. The orange flag is where track 03 ends, the teal flag is where track 04 starts, and the shaded band between them is the gap the detection found. The white curve is the click-proof level: it falls through the pause and stays under the threshold. The bar along the top is the whole side; the bright window on it is the part in view.

## Features

- **Click-proof pause detection.** Band-limited median filtering ignores vinyl crackle, pops, and locked run-out grooves while adapting to each side's noise floor.
- **Waveform and spectrogram editor.** Inspect transitions on a combined waveform/spectrogram timeline, drag start and end flags, audition 8-second transitions, and undo or redo up to 200 steps.
- **Non-destructive cut lists.** Write CUE sheets (`.cue` for foobar2000), iZotope RX marker lists (`.txt`), and LosslessCut project files (`-proj.llc`) beside the source audio.
- **Lossless and stream-copy export.** Export individual tracks as 16/24-bit FLAC or WAV with optional 10 ms de-click fades, or cut the original format without re-encoding via `ffmpeg`.
- **Skip detection and repair.** Finds places where the stylus jumped back and a piece of the groove plays again, marks them as fault regions with draggable brackets, lets you audition the fix in a loop, and leaves them out of playback and FLAC/WAV exports without touching the source file.
- **Discogs titles and tagging.** Load tracklists by Discogs release ID or URL, match vinyl sides from filenames, and write full Vorbis or container metadata (`ALBUM`, `ARTIST`, `TRACKNUMBER`, `DISCOGS_*`).
- **Batch CLI.** Process individual recordings or entire directories from the terminal, compare detected cuts against reference RX marker files, or drag files onto `vinyl-slicer.exe`.

## Installation

### Windows (portable binary)

1. Download `vinyl-slicer-windows.zip` from the [latest release](https://github.com/marcus-at-localhost/vinyl-slicer/releases/latest).
2. Extract the archive to any folder and run `vinyl-slicer.exe`.

No installer or external runtime is required. On first launch, Windows SmartScreen may warn about an unrecognized publisher because the binary is not code-signed; click **More info** and **Run anyway**.

To update later, replace `vinyl-slicer.exe` with the executable from the new release archive. See [CHANGELOG.md](CHANGELOG.md) for release notes.

### Optional: ffmpeg

Vinyl Slicer decodes WAV, FLAC, AIFF, MP3, M4A/AAC, and Ogg Vorbis natively. Install `ffmpeg` only if you need:

- **Additional input formats** such as Opus or WMA.
- **Original-format export** (`Original` in the GUI, `--format copy` on the CLI), which cuts MP3, M4A, Opus, or FLAC streams without re-encoding. Cuts snap to the format's frame grid, and there are no fades.

#### Option A: Download `ffmpeg.exe` from GitHub Releases (portable)

1. Open [GyanD/codexffmpeg Releases](https://github.com/GyanD/codexffmpeg/releases/latest) (or [FFmpeg-Builds Releases](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/latest)).
2. Under **Assets**, download the static 64-bit `.zip` archive:
   - On `GyanD/codexffmpeg`, pick **`ffmpeg-...-essentials_build.zip`** (skip `.7z` archives unless you use 7-Zip, and skip `-shared` builds because they require extra `.dll` files).
   - On `FFmpeg-Builds`, pick **`ffmpeg-master-latest-win64-gpl.zip`**.
3. Open the `.zip`, open its `bin` folder, and copy **`ffmpeg.exe`** into the same folder as `vinyl-slicer.exe` (`ffplay.exe` and `ffprobe.exe` are not needed). Alternatively, keep `ffmpeg.exe` anywhere and select it once under **Settings** (**ffmpeg**, **Choose…**, **Save settings**).

#### Option B: Install via Winget (Windows 10/11)

```powershell
winget install "FFmpeg (Essentials Build)"
```

Restart Vinyl Slicer (or open a new terminal) afterward so it picks up the updated `PATH`.

### Build from source

Requires [Rust](https://www.rust-lang.org/) 1.95 or newer.

```powershell
cargo build --release
```

The compiled binary is written to `target/release/vinyl-slicer.exe`. On Windows, `build-release.cmd` also copies the finished program to `dist/vinyl-slicer.exe`.

## Quick start

### Desktop editor

Launch `vinyl-slicer.exe` without arguments:

1. Drag an audio file into the window, click **Open**, or click **Try the demo side** to explore a built-in synthetic vinyl side with surface noise and clicks.
2. Review the detected tracks in the waveform and track table. Select a track and click **Play transition** (headphones) above the table to hear 4 seconds before to 4 seconds after its start.
3. Adjust boundaries by dragging the teal start flags or orange end flags, double-clicking inside a track to split it, or right-clicking a start flag to join two tracks.
4. Open **Titles & Discogs** in the right-hand inspector to fetch track titles, or load a `<name>-tracks.txt` file.
5. Click **Save & export** to write `.cue` / `.txt` / `-proj.llc` cut lists next to the source file or export individual track files.

### Command line

Analyze a vinyl side and write `<name>.cue` and `<name>.txt` (RX marker list) next to it:

```powershell
vinyl-slicer "Artist - Album - Side A.flac"
```

Preview detected cuts without writing any files:

```powershell
vinyl-slicer "Artist - Album - Side A.flac" --print
```

Example output:

```text
Artist - Album - Side A.flac
  19:42.10 · 44100 Hz · 16 bit · 2 channels · groove noise -54 dB · music -18 dB · threshold -43 dB
  #        Start         End     Length  Start found
  01     0:03.20     3:41.85    3:38.65  after lead-in
  02     3:44.45     7:12.10    3:27.65  after pause (95 %)
  03     7:14.90    11:58.30    4:43.40  after pause (92 %)
```

Split a recording into Discogs-tagged FLAC tracks:

```powershell
vinyl-slicer "Artist - Album - Side B.flac" --discogs 25004809 --split tracks
```

## Desktop editor guide

### Workspace layout

- **Toolbar.** Open file, load demo side, transport controls (jump to music start, play/pause, position), zoom controls (in, out, fit), **Undo** / **Redo**, inspector toggle, and **Save & export**.
- **Waveform and spectrogram.** Top overview bar for the full side with the display controls to its right, time ruler, flag strip, and main audio lane. One slider goes from **Wave** (waveform only) to **Spectrum** (spectrogram only), with both in between, as in iZotope RX; click a word to jump to that end, double-click the slider for the middle. The waveform shows knocks and clicks best, the spectrogram hum, crackle and where the music is. **Level** switches the overlay the tracks are split with. Each track has a right-pointing teal start flag and a left-pointing orange end flag; pauses between tracks are shaded. By default, the waveform is blended with an iZotope RX-style spectrogram (blue = quiet, red = loud) and overlaid with the click-proof level curve, groove-noise floor, and detection threshold.
- **Track table.** Track number, title, start and end time (typed in place as `m:ss.cc`, `h:mm:ss`, or seconds) and length. A start after an unclear pause is marked **Check start**; click it to see the transition. **Play track**, **Play transition**, **Show track**, **Split at playhead** and **Join with previous** stand above the table and act on the selected track.
- **Inspector (right panel).** Groups five collapsible panels: **Track splitting**, **Skip repair**, **Titles & Discogs**, **Save & export**, and **Updates**.

### Keyboard and mouse shortcuts

Everything works from the keyboard. `Tab` and `Shift+Tab` move through the window in
reading order, `Enter` presses the focused button, checkbox or choice, and the arrows
change the focused slider. Shortcuts do nothing while you type in a field; with a menu
or a dialog open only `Space` and `Esc` work.

| Action | Shortcut / gesture |
| --- | --- |
| Play / pause | `Space` |
| Jump to music start | `Home` |
| Move the playhead by 1 s / 0.1 s | `Tab` to the waveform, then `Left` / `Right`, with `Shift` for 0.1 s; the view follows |
| Select previous / next track | `Up` / `Down`, or click a track in the waveform or table |
| Fit a track into the waveform | Double-click its row, or **Show track** |
| Split track | `M` at the playhead, or double-click inside a track |
| Move track boundary | Drag a start (teal) or end (orange) flag, or type a time and press `Enter` |
| Cancel a drag, else close the menu or dialog, clear the fault selection, close the panel (one per press) | `Esc` |
| Join with previous track | `Delete`, right-click the track's start flag, or **Join with previous** |
| Audition transition | **Play transition** (plays from 4 s before to 4 s after the track start) |
| Zoom / pan timeline | Mouse wheel to zoom; drag the waveform, `Shift` + wheel, horizontal scroll, or the overview bar to pan |
| Undo / redo | `Ctrl+Z` / `Ctrl+Y` (or `Ctrl+Shift+Z`) |
| Mark a fault | `Shift` + drag across the waveform, or **Mark at playhead** in **Repair** |
| Adjust a fault | Drag its rose `[` start or `]` end bracket (zoom in for single milliseconds), or type the time |
| Remove a fault mark | Select the fault, then `Delete` or **Remove mark** |

Every edit to boundaries, titles, Discogs assignments, or re-detection settings is recorded in an in-memory 200-step undo history per open file, so running **Split again** never permanently discards manual adjustments.

### Skip repair

**Find skips** in the **Repair** panel looks for two kinds of fault:

- **Skips**: the needle jumped back into the groove one turn earlier, so a piece of 1.8 s (33⅓ rpm), 1.33 s (45 rpm) or 0.77 s (78 rpm) plays again – twice, or many times if the needle stays stuck. Skips are marked to be left out.
- **Thumps**: the needle knocked – usually as it landed after jumping forward, where a piece of music is then missing, sometimes on a deep scratch. Thumps are only marked; you decide.

Working with them:

1. **Find skips** searches the side (a few seconds). Every fault found becomes a region in the waveform: rose and hatched when it is left out, faint when it is only marked.
2. Click a fault in the list or the waveform: the view shows it and the playhead waits 5 s before it. **Close-up** switches to the waveform and zooms in so you can check it (see below). **Recorded** plays it as recorded, from 5 s before; **Repaired** plays 4 s before to 4 s after again and again with the fault left out. Drag the `[` and `]` brackets while the loop plays; it follows.
3. **Leave out** switches a fault on or off; **Remove mark** (or `Delete`) forgets the mark; the audio is not touched. **Crossfade** blends the audio before and after the left-out part (10 ms by default, 0 ms = a hard, sample-exact cut).
4. **Save** writes `<name>-faults.txt` beside the side (turn off **Fault list** in the menu of its arrow to leave it out). It is read again whenever the side is opened. **Load fault list…** (the folder icon of the panel) reads such a list, or any iZotope RX marker list (its regions become faults).

Faults never change the audio file, the tracks or the cut lists (CUE, RX markers, LosslessCut). Playback jumps over them unless **Bypass** (the power icon of the panel) is on; FLAC and WAV exports leave them out (**Leave out faults** in the **Export** dialog), losslessly apart from the crossfade. `Original` export cannot cut them out and keeps them.

#### Checking a skip

![A skip on the demo side: the stretch from 0:48.1 plays three times; dashed lines mark each turn](docs/skip-check.png)

The demo side with a skip put in on purpose: at 0:49.9 the needle jumped back twice. In the close-up of a selected skip, dashed lines mark every turn of the record, labelled **1st play**, **2nd**, **3rd**. The first play lies just before the rose region; the region covers the repeats that are left out.

- **Look:** the stretches between the dashed lines carry the same shape – the same peaks at the same distance from the line. If they look different, it is no skip.
- **Listen:** **Recorded** – the same bit of music plays again (here three times in all). Then **Repaired**: the music must flow on without a hiccup or a jump in rhythm.
- **If the join is not clean**, drag the `[` start; **Fit to n turns** then finds the end where the same groove comes round again, to the sample.

#### Checking a thump

![A thump on the demo side: a single deep stroke far below and above the music, gone after about 25 ms](docs/thump-check.png)

A needle knock put into the demo side on purpose, in the close-up (0.4 s of audio across the whole view). A thump is easiest to see in the **waveform**; in the spectrogram it is only a thin line.

- **Look:** one or two tall strokes far beyond the music around them, and the music right after is back at the level it had – over within about 25 ms. A drum hit or a sung "b" or "p" is softer against the music and rings on much longer.
- **Listen:** **Recorded** – a dull knock. If the melody or the words jump ahead at the knock, music is missing (the needle jumped forward): switch on **Leave out**; the crossfade hides the jump. If the music is all there, the needle only knocked: keep it, and remove the knock in a restoration tool if it bothers you.

#### How faults are found

**Skips:** after a jump back, the same groove plays again, so the audio repeats almost sample for sample after exactly one or two turns of the record, including its crackle and hiss. Music that repeats itself never matches that closely, and even a sample-exact loop pressed on a record sits in a different stretch of groove with different surface noise. Vinyl Slicer compares every half second with the 4 s before it, accepts only lags of whole turns at 33⅓, 45 or 78 rpm (±1.5 %), checks each match at the full sample rate and on the treble (where the surface noise lives), then follows the repetition back to the first jump and on to where the needle finally went on. The turn is never exactly constant – wow and an off-centre hole stretch it by up to a millisecond – so the comparison follows that drift. The region covers whole turns, starts before the first jump and ends exactly where the same groove comes round again (found to the sample), so the audio before and after it joins seamlessly.

**Thumps:** a jump forward repeats nothing, but the needle usually knocks as it lands. In the recording that is a single hard stroke in the low end (below 150 Hz), at least 19 dB above the music of the half second before, over within 40 ms, at least 10 dB stronger in the mid (lateral) than in the side (vertical) channel, while the music goes on at its level. Measured on real sides, bass drums and plosives are weaker against their surroundings, ring much longer or spread into the side channel: on a clean 37-minute side nothing was marked, and on a worn album the known needle jump was found with a few more knocks to check. A jump forward without a knock leaves no trace; mark it by hand with `Shift` + drag. Parts that join unrelated audio (thumps, hand marks) use an equal-power crossfade; 10–30 ms usually makes the jump inaudible.

## Command-line reference

```text
vinyl-slicer                         open the desktop editor
vinyl-slicer --gui SIDE.flac         open SIDE.flac in the desktop editor
vinyl-slicer SIDE.flac [...] [opts]  analyze files in CLI mode
vinyl-slicer FOLDER [...] [opts]     analyze all audio files in FOLDER (non-recursive)
```

Dropping an audio file or folder onto `vinyl-slicer.exe` runs CLI mode with default outputs (`--cue` and `--markers`). Existing files are never overwritten unless `--force` is passed.

Folder arguments scan `.wav`, `.flac`, `.aif`, `.aiff`, `.mp3`, `.ogg`, `.m4a`, `.caf`, and `.mka` files. Other formats supported by `ffmpeg` (such as `.opus` or `.wma`) can be passed directly by filename.

### Output and metadata options

| Option | Description |
| --- | --- |
| `--cue` | Write CUE sheet `<name>.cue` (default when no output flag is set) |
| `--markers` | Write iZotope RX marker list `<name>.txt` (default when no output flag is set) |
| `--llc` | Write LosslessCut project `<name>-proj.llc` |
| `--split DIR` | Export individual track files into `DIR` (relative paths resolve next to the source file) |
| `--format flac\|wav\|copy` | Export format for `--split`: `flac` (default), `wav`, or `copy` (stream copy via `ffmpeg`) |
| `--names FILE` | Read track titles (one per line) from `FILE`; defaults to `<name>-tracks.txt` if present |
| `--discogs REF` | Fetch titles and tags from a Discogs release ID (`25004809`, `[r25004809]`) or URL |
| `--side X` | Select vinyl side (`A`, `B`, ...) for `--discogs`; inferred from filename if omitted |
| `--print`, `--dry-run` | Print analysis and detected tracks without writing files |
| `--force` | Overwrite existing cut lists and exported track files |
| `--skips` | Also look for skips and thumps and list them as warnings with their times; nothing is written or changed for them |
| `--gui` | Open the input file in the desktop editor instead of running headless |
| `--screenshot FILE.png` | Render the demo side to `FILE.png` and exit (used for automated UI checks) |

### Detection options

| Option | Default | Description |
| --- | --- | --- |
| `--tracks N` | `0` | Expected track count (`0` = automatic; `N > 0` picks the `N - 1` clearest pauses) |
| `--sensitivity P` | `30` | Threshold placement between groove noise (`0`) and music level (`100`), clamped to `5..75` |
| `--min-gap S` | `0.8` | Minimum pause duration in seconds |
| `--min-track S` | `20` | Minimum track duration in seconds |
| `--pre-roll S` | `0.3` | Pause retained before each track onset in seconds |
| `--post-roll S` | `0.5` | Tail retained after each track fade-out in seconds |
| `--keep-gaps`, `--gapless` | off | Attach each inter-track pause to the preceding track instead of leaving pauses out |
| `--drop-gaps` | on | Leave inter-track pauses out of track regions (default) |

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | All files processed |
| `1` | One or more files failed to load/export, or Discogs lookup failed |
| `2` | Invalid arguments or no matching audio files found |

## Track names and Discogs tagging

### Sidecar track lists (`<name>-tracks.txt`)

If a UTF-8 text file named `<name>-tracks.txt` sits next to `<name>.flac`, Vinyl Slicer loads its lines as track titles automatically:

```text
01. Walking In Jerusalem
02. The Glory Road
03. I'll Live On
```

Leading track numbers (`01.`, `1)`, `01 `) and `-` prefixes are stripped, empty lines are skipped, and anything after a tab character (such as a track duration) is ignored. **Save** writes the titles back to `<name>-tracks.txt`. Titles that would be read differently (a leading number or dash, for example) are written as numbered lines; empty titles or spaces at an end need the first line `# Vinyl Slicer: exact titles`, after which each line is taken as it is behind its number.

### Discogs integration

In the inspector under **Titles & Discogs** (or via `--discogs`), enter a release ID or paste a `discogs.com/release/...` URL:

- **Side matching.** Filenames containing patterns such as `Side B`, `Seite B`, `- B`, `_B`, or `(B)` automatically select that side's tracklist; you can switch sides or choose **all** in the inspector.
- **Track count check.** If the detected track count differs from the Discogs side, a one-click action sets the expected count and re-runs detection.
- **Metadata and filenames.** Exported FLAC and stream-copied (`Original`) tracks receive `ALBUM`, `ALBUMARTIST`, `ARTIST`, `TITLE`, `DATE`, `TRACKNUMBER` (continuous across sides), `DISCNUMBER`, `ORGANIZATION`, `GENRE`, `STYLE`, and `DISCOGS_*` tags, named `[disc.]NN - Artist - Title.<ext>`. An optional `Artist\Artist - Year - Album` subfolder can be created in the GUI. WAV exports receive Discogs filenames without embedded tags.
- **Custom fields.** Manual title edits in the track table override Discogs titles. `Encoded by` and `Rating` can be set under **Your tags** and persist across sessions.

#### Getting a Discogs personal access token

Discogs lookups work without a token at a lower anonymous rate limit (25 requests/minute). Adding a free personal access token raises the limit to 60 requests/minute and avoids rate-limit pauses on multi-artist albums or batch CLI runs:

1. Sign in to (or create) a free account at [discogs.com](https://www.discogs.com/).
2. Open [Discogs Developer Settings](https://www.discogs.com/settings/developers) (also linked via **Get a token** in **Settings**).
3. Click **Generate new token**. You do **not** need to click "Create an App" or fill out OAuth details; a personal access token is sufficient.
4. Copy the generated token string.
5. **In the desktop editor:** open **Settings**, paste the token into **Discogs token**, and click **Save settings**. Vinyl Slicer stores it as `DISCOGS_TOKEN` in your Windows user environment (`HKCU\Environment`), so both the GUI and future CLI runs use it automatically. **Remove token**, then **Save settings**, deletes it.
6. **From PowerShell (without opening the GUI):**
   ```powershell
   [Environment]::SetEnvironmentVariable("DISCOGS_TOKEN", "paste_your_token_here", "User")
   ```
   Open a new terminal window afterward (or set `$env:DISCOGS_TOKEN = "paste_your_token_here"` for the current session only).

## Output formats and CUE behavior

### Non-destructive cut lists

Saved next to the source audio file without modifying or re-encoding it:

- **CUE sheet (`.cue`).** Opens a single side file as individual tracks in players like foobar2000 and imports into LosslessCut. Performer and album fields are split from `Artist - Album`.
- **LosslessCut project (`<name>-proj.llc`).** Loaded automatically by LosslessCut when opening the audio file, preserving exact start and end times per segment.
- **RX marker list (`.txt`).** Tab-separated region file matching iZotope RX's `Time` marker export format.

### Why CUE sheets include pauses

The CUE format defines track start points (`INDEX 01`) and optional pre-gap markers (`INDEX 00`), not standalone track end times. Each track plays until the next track begins, and the final track runs to the end of the file. When playing a `.cue` file directly, inter-track pauses remain audible between tracks.

If you want files with pauses removed, export individual tracks (`FLAC`, `WAV`, or `Original`) or export segments from the `-proj.llc` project in LosslessCut. For lossy inputs (MP3, M4A, Opus), the GUI defaults to `Original` stream-copy export to avoid inflating file sizes with lossless re-encoding.

## How pause detection works

A fixed dB silence gate fails on vinyl because clicks and surface crackle routinely spike above any threshold. Vinyl Slicer computes a click-resistant level envelope in three steps:

1. **Band-pass filtering (120 Hz to 5 kHz)** removes subsonic warp/rumble and high-frequency hiss while keeping musical energy.
2. **10 ms sub-window medians** take the median energy of ten 1 ms slices, rejecting isolated clicks that span only 1 to 2 ms.
3. **250 ms running median** suppresses pops and brief surface bursts.

The detection threshold is then placed adaptively between the side's measured groove-noise floor and typical music level, while locked run-out grooves with repeating revolution clicks are excluded from the end of the side. When an expected track count `N` is provided, the `N - 1` highest-scoring pauses win.

On the 29-side reference set, automatic detection matched the exact track count on 28 sides, placing 292 of 300 track starts and 291 of 300 track ends within ±1.5 s of hand-placed RX markers.

### Known limitations

- **Gapless segues.** Tracks that crossfade or flow together without a drop to groove noise cannot be separated by level; split them manually by double-clicking in the waveform or pressing `M`.
- **Forward skips.** A stylus that jumps forward leaves out a piece of music instead of repeating one; that cannot be repaired by cutting and is not found by **Find skips**.
- **Very short tracks.** Pieces shorter than `--min-track` (default 20 s) or separated by pauses shorter than `--min-gap` (default 0.8 s) require lowering those thresholds or placing a manual cut.

## Configuration, caches, and updates

### Environment variables and local files

| Path or variable | Purpose |
| --- | --- |
| `DISCOGS_TOKEN` | Discogs personal access token (read from process or Windows user/system environment; saved to `HKCU\Environment` from the GUI) |
| `VINYLPIPE_CACHE` | Optional directory override for cached Discogs JSON responses |
| `%LOCALAPPDATA%\vinyl-slicer\discogs-cache\` | Default cache for Discogs release and artist JSON responses |
| `%LOCALAPPDATA%\vinyl-slicer\github-releases.json` | Cached GitHub Releases API response for update checks |
| `%APPDATA%\vinyl-slicer\discogs-tags.txt` | Remembered `Encoded by` and `Rating` tag values |
| `%APPDATA%\vinyl-slicer\ffmpeg-path.txt` | Path to a manually selected `ffmpeg.exe` |
| `<name>-faults.txt` beside the side | Marked faults (skips) in iZotope RX marker format; the name column keeps `[remove]` / `[keep]`, the repeat length and the crossfade |
| `%APPDATA%\vinyl-slicer\updates.txt` | Update check preferences (auto-check toggle, last check timestamp, ETag, skipped version) |

### Update checks

When **Check daily** is enabled under **Settings** (default: on), the desktop app queries `api.github.com/repos/marcus-at-localhost/vinyl-slicer/releases` in the background at most once per 24 hours. Repeated checks send `If-None-Match` (ETag) so unchanged responses return `304 Not Modified` without consuming GitHub's anonymous rate limit.

Only the app version in `User-Agent` is transmitted. Vinyl Slicer never downloads or installs updates automatically; clicking **Download** opens the GitHub release page in your browser.

## Development

Run the test suite:

```powershell
cargo test
```

UI architecture and visual conventions are documented in [docs/ui-design.md](docs/ui-design.md). Key dependencies: `eframe`/`egui` (UI), `cpal` (playback), `symphonia` (native audio decoding), `hound` (WAV), `flacenc` (FLAC), `rfd` (file dialogs), `ureq` (Discogs and GitHub API with native OS TLS), and `png` (headless screenshots).

### Detection regression check

When changing `src/detect.rs`, compare detection accuracy before and after your change against a folder of vinyl sides accompanied by reference iZotope RX marker files (`<name>.txt`):

```powershell
vinyl-slicer FOLDER --print
```

When `<name>.txt` exists beside an audio file, the CLI prints per-track start/end deviations (`Start vs RX`, `End vs RX`) and a summary across all sides (sides with exact track count, starts and ends within ±1.5 s, and mean deviation). Verify totals against the baseline before committing detection changes.

### Cutting a release

1. Update `version` in `Cargo.toml` (used by the window title and update checker).
2. Move entries from `## [Unreleased]` in [CHANGELOG.md](CHANGELOG.md) into `## [X.Y.Z] - YYYY-MM-DD` and update the comparison links (`cargo test` verifies that `CHANGELOG.md` has a non-empty section matching `Cargo.toml`).
3. Commit, create an annotated tag `vX.Y.Z`, and push `main` and the tag.

Pushing a `v*` tag triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which runs tests, builds `vinyl-slicer.exe`, extracts the matching `CHANGELOG.md` section as release notes, and publishes `vinyl-slicer-windows.zip` to GitHub Releases.

## License

MIT. See [LICENSE](LICENSE).

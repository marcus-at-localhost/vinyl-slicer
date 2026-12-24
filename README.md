# Vinyl Slicer

[![Latest Release](https://img.shields.io/github/v/release/marcus-at-localhost/vinyl-slicer?label=release)](https://github.com/marcus-at-localhost/vinyl-slicer/releases/latest)
[![Release Build](https://github.com/marcus-at-localhost/vinyl-slicer/actions/workflows/release.yml/badge.svg)](https://github.com/marcus-at-localhost/vinyl-slicer/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Vinyl Slicer splits the recording of a record side into its tracks. It is for people who digitize their vinyl: you record one side as one file, the program finds the pauses between the songs, you check them, and you save or export the tracks.

It is one small program for Windows. It has a window for working by hand and a command line for whole folders. It never changes your recording.

![The whole window: the side as waveform and spectrum with a flag at each track start and end, the track list with titles below, the Split panel on the right](docs/window.png)

One side, open and split into five tracks. Flags mark where each track starts and ends. The list below holds the titles and times. The panel on the right is the tool in use, here **Split**.

## Features

- **Finds the pauses**, also when they crackle and hiss.
- **Waveform and spectrum.** See the music both ways, move the cuts by hand, listen to the transitions, undo up to 200 steps.
- **Repairs skips.** Finds places where the needle jumped back, and leaves them out of playback and of the FLAC or WAV files you export in the window.
- **Titles and tags** from Discogs or from a text file.
- **Cut lists** that leave the audio alone: CUE sheet, iZotope RX marker list, LosslessCut project.
- **Track files** as FLAC or WAV, or in the original format without re-encoding (with `ffmpeg`).
- **Command line** for single files and whole folders.

## Installation

### Windows (portable binary)

1. Download `vinyl-slicer-windows.zip` from the [latest release](https://github.com/marcus-at-localhost/vinyl-slicer/releases/latest).
2. Extract the archive to any folder and run `vinyl-slicer.exe`.

No installer or external runtime is required. On first launch, Windows SmartScreen may warn about an unrecognized publisher because the binary is not code-signed; click **More info** and **Run anyway**.

### Updating

1. Close Vinyl Slicer.
2. Download `vinyl-slicer-windows.zip` from the [latest release](https://github.com/marcus-at-localhost/vinyl-slicer/releases/latest).
3. Extract `vinyl-slicer.exe` over the old file.
4. Start it again. SmartScreen may ask once more.

Your settings stay where they are: they are not in the program's folder (see [Configuration](#configuration-caches-and-updates)). Your cut lists and track files are not touched. What changed is in [CHANGELOG.md](CHANGELOG.md).

### Optional: ffmpeg

Vinyl Slicer decodes WAV, FLAC, AIFF, MP3, M4A/AAC, and Ogg Vorbis natively. Install `ffmpeg` only if you need:

- **Additional input formats** such as Opus or WMA.
- **Original-format export** (`Original` in the Export dialog, `--format copy` on the command line), which cuts MP3, M4A, Opus, or FLAC without re-encoding. See [Save and export](#save-and-export).

#### Option A: Download `ffmpeg.exe` from GitHub Releases (portable)

1. Open [GyanD/codexffmpeg Releases](https://github.com/GyanD/codexffmpeg/releases/latest) (or [FFmpeg-Builds Releases](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/latest)).
2. Under **Assets**, download the static 64-bit `.zip` archive:
   - On `GyanD/codexffmpeg`, pick **`ffmpeg-...-essentials_build.zip`** (skip `.7z` archives unless you use 7-Zip, and skip `-shared` builds because they require extra `.dll` files).
   - On `FFmpeg-Builds`, pick **`ffmpeg-master-latest-win64-gpl.zip`**.
3. Open the `.zip`, open its `bin` folder, and copy **`ffmpeg.exe`** into the same folder as `vinyl-slicer.exe` (`ffplay.exe` and `ffprobe.exe` are not needed). Alternatively, keep `ffmpeg.exe` anywhere and select it once: with **Choose ffmpeg…** in the message about a side that needs it, or in **Settings** (the gear): next to **ffmpeg** click **Choose…**, then **Save settings**. If a side could not be opened before, open it again.

#### Option B: Install via Winget (Windows 10/11)

```powershell
winget install "FFmpeg (Essentials Build)"
```

Restart Vinyl Slicer (or open a new terminal) afterward so it picks up the updated `PATH`, then open the side again.

### Build from source

Requires [Rust](https://www.rust-lang.org/) 1.95 or newer.

```powershell
cargo build --release
```

The compiled binary is written to `target/release/vinyl-slicer.exe`. On Windows, `build-release.cmd` also copies the finished program to `dist/vinyl-slicer.exe`.

## Quick start

### In the window

Start `vinyl-slicer.exe`.

1. Drag your recording into the window, or click **Open side…**. To look around first, click **Try demo side**: an artificial record side with crackle.
2. The side is already split. Look at the flags and the track list. Click the second track or a later one, then the headphones above the list to hear how it begins.
3. Fix what is wrong: drag a flag, double-click in the waveform to add a cut, or right-click a start flag to remove it.
4. For titles, open **Titles** on the right, enter the Discogs release and click **Load release**.
5. Click **Save cut list** for text files with the cuts beside your recording, or **Export…** for one file per track.

### On the command line

Analyze a side and write `<name>.cue` and `<name>.txt` (RX marker list) next to it:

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

### The window

- **Top bar:** **Open…** and the name of the side, the buttons to go to the start of the music and to play or pause, the time, then Undo, Redo, **Export…**, Settings (the gear) and **Save cut list** (only **Save** in a very narrow window). Save is blue while something is not saved. `Saved files differ` in the bottom line means that the files beside your recording hold something else than you see: cuts you set by hand are not read back when you open a side again, so do not save over them by mistake.
- **Waveform:** at the top a small picture of the whole side; drag in it to move. Below it the time and the flags. A flag pointing right is the start of a track, a flag pointing left is its end. The number is the track number.
- **Track list:** title, start, end and length. Type into a title or a time to change it. The buttons above the list act on the selected track: **Play track**, **Play transition** (4 seconds before the start to 4 seconds after it), **Show track**, **Split at playhead** and **Join with previous** (the last two are icons where there is no room for the words).
- **Right edge:** four icons open one panel at a time: **Split**, **Repair**, **Titles** and **File info**. Click the icon again to close the panel. A blue dot means the tool changed something; a red dot means something is missing.
- **Bottom line:** format (in wide windows only), output level with a clip light (click it to reset), what is not saved yet, the **Wave** to **Spectrum** slider and zoom.

Short messages appear over the waveform and go away. A problem stays in a bar at the top until it is solved or you close it.

### Waveform and spectrum

The slider at the bottom goes from **Wave** (loudness over time) to **Spectrum** (pitch and level as colors: dark is quiet, then blue, green, yellow and red). In the middle you see both; that is how the program starts, and it remembers your setting. Click a word to jump to that end, double-click the slider for the middle.

![The end of a track with a fade-out three times: as waveform, both, and spectrum. In the waveform the last seconds are a thin line, in the spectrum the colors run on to the end flag](docs/wave-spectrum.png)

The same fade-out three times. In the waveform its last seconds are a thin line that looks much like the pause. In the spectrum the notes stay visible much longer. The waveform is better for clicks and knocks.

### How the pauses are found

A record is never silent between songs: it crackles. So the program does not look for silence. It follows a smoothed level of the music range that ignores single clicks. Then it measures, for this side, how loud the empty groove is and how loud the music usually is, and puts a threshold between the two. A stretch below the threshold that lasts long enough is a pause.

![A pause between two tracks: the level line drops below the dashed threshold, down to the dotted groove noise, between the end flag of track 03 and the start flag of track 04](docs/editor-gap.png)

A pause, close up, with the **Split** panel open. The white line is the level. The dashed line is the threshold, the dotted line the noise of the empty groove. The dimmed part between the two flags belongs to no track; the upright white line in it is the playhead.

The **Split** panel changes how this works:

| Slider | What it does | Turn it when |
| --- | --- | --- |
| **Track count** | **Auto** finds the number itself. A number takes the clearest pauses for that many tracks; if there are too few, it raises the sensitivity and accepts shorter pauses. Another side starts with **Auto** again. | You know how many songs the side has |
| **Sensitivity** | Where the threshold sits, from 5 % to 75 % of the way from groove noise to music | Higher if noisy pauses are missed, lower if quiet music is cut |
| **Shortest pause** | A quieter stretch shorter than this is not a pause | Lower for very short pauses, higher if breaks inside songs are cut |
| **Shortest track** | No track is made shorter than this | Lower for interludes and very short songs |
| **Pauses** | **Leave out**: pauses belong to no track. **Keep**: each pause stays on the track before it. | |
| **Pre-roll** | How much of the pause stays before the first sound of a track | Higher if beginnings sound clipped |
| **Post-roll** | How much stays after a track has faded out (with **Leave out**) | Higher if endings are cut off |

Double-click a slider to reset it, click its value to type one, or use the reset icon at the top of the panel for all. **Level and threshold** shows or hides the two lines.

The side is split again as soon as you move a slider. Once you have changed a cut by hand (added or joined tracks, moved or typed a start or end), this stops, so that your work is not lost: click **Split again** to replace your cuts. **Undo** brings them back. Only **Pauses** and **Post-roll** still act at once.

If you ask for more tracks than there are pauses, the panel says so (for example `3 of 5 pauses found`): double-click the waveform to add the missing cuts.

### Check start

`Check start` in the track list marks a start after an unclear pause: the program is less than 60 % sure. Click it. The waveform shows the spot; listen with **Play transition** (the headphones).

- The cut is right: nothing to do.
- The cut is in the wrong place: drag the flag, or type the time. The mark goes away.
- There is no new song there: **Join with previous**.

### Move, add and remove cuts

- Drag a start or end flag. **Esc** while dragging puts it back.
- Double-click inside a track to split it there, or press `M` to split at the playhead.
- Right-click a start flag, or press `Delete`, to join the track with the one before.
- Times in the list are typed as `m:ss.cc`, `h:mm:ss` or seconds.

Every change to cuts, titles, faults and split settings can be undone.

### Repair skips and thumps

Open **Repair** and click **Find skips**. It looks for two kinds of fault:

- **Skip:** the needle jumped back, and a piece of the groove plays again. The repeated piece is one or two turns of the record long; one turn is 1.8 s at 33⅓ rpm, 1.33 s at 45, 0.77 s at 78. A skip is left out right away.
- **Thump:** the needle knocked, often because it jumped forward, sometimes on a deep scratch. A thump is only marked; you decide.

![The Repair panel with a list of two faults, and in the waveform a hatched part that is left out and a part with brackets only](docs/repair.png)

The demo side with two marked parts. The hatched one is left out. The one with brackets only is just marked and stays in the audio.

- Click a fault in the list or in the waveform. The playhead waits 5 s before it.
- **Recorded** plays it as it is. **Repaired** plays the spot again and again with the fault left out. **Close-up** shows it large and moves the slider to **Wave**.
- **Leave out** switches the repair on or off. **Remove mark** forgets the mark. The audio itself is never touched.
- Drag the `[` and `]` brackets to move the edges, or type the times. **Crossfade** blends the two sides of the join (10 ms to begin with, 0 ms is a hard cut). You can drag the brackets while **Repaired** plays.
- To mark something yourself, hold `Shift` and drag across the waveform, or click **Mark at playhead**. Your mark is left out at once, in playback and in FLAC or WAV export; switch off **Leave out** to keep that part.
- The power icon at the top of the panel (**Bypass**) plays everything as recorded. It is only for listening; export is not affected.
- **Save cut list** writes the marks to `<name>-faults.txt`, and they are read again when you open the side. The folder icon (**Load fault list…**) reads such a list, or any iZotope RX marker list. It replaces the marks you have (**Undo** brings them back), and every region of an RX marker list becomes a fault that is left out. So do not load the `<name>.txt` that **Save cut list** wrote for your tracks: every track would be left out.

Playback and FLAC or WAV export in the window leave out what you chose to leave out (`--split` on the command line does not). Cut lists stay as they are, and `Original` export keeps the faults.

#### Checking a skip

![Close-up of a skip: the same shape three times, labelled 1st play, 2nd and 3rd, the last two hatched; dashed lines and the edge of the hatching mark the turns](docs/skip-check.png)

A skip put into the demo side on purpose: the needle jumped back twice. Click **Close-up**. Dashed lines mark the turns of the record. The **1st play** is the good one; the hatched repeats are left out.

- **Look:** the plays have the same shape, with the same peaks at the same distance from the start of each turn. If they look different, it is no skip.
- **Listen:** **Recorded**: the same bit of music comes again. **Repaired**: the music must run on without a hiccup or a jump in the rhythm.
- **If the join is not clean**, drag the `[` bracket. The panel then offers **Fit to 2 turns** (or however many it is), which moves the end to where the groove comes round again.

#### Checking a thump

![Close-up of a thump: one stroke a few times taller than the music, over within a few hundredths of a second](docs/thump-check.png)

A needle knock put into the demo side on purpose, in the close-up. The whole picture is less than half a second.

- **Look** in the waveform: one or two tall strokes, far taller than the music around them, and right after it the music is as before. A drum hit or a sung "b" or "p" is smaller and rings much longer.
- **Listen:** **Recorded**: a dull knock. If the tune or the words jump ahead at the knock, music is missing: switch on **Leave out**. A longer **Crossfade** (up to 30 ms) hides the jump. If nothing is missing, keep it; a restoration program can remove the knock.

#### How faults are found

After a jump back the same groove plays again, so the recording repeats almost sample for sample, with the same crackle. Music that only repeats itself never matches that closely. The program looks for repeats that are whole turns long at 33⅓, 45 or 78 rpm, and follows them from the first jump to where the needle went on.

A jump forward repeats nothing. It is found only if the needle knocks when it lands: one hard low stroke, far louder than the music around it and over within 40 ms. A jump without a knock leaves no trace; mark it yourself.

### Titles

![Left the track list with titles filled in, right the Titles panel with artist and album, the Discogs release and the choice of side](docs/titles.png)

A loaded release fills in the titles.

- **Artist - Album** is written into cut lists. It starts as the file name.
- **Read from file** takes the titles from `<name>-tracks.txt` beside your recording (see [Track names](#track-names-and-discogs-tagging)). Such a file is also read by itself when you open the side.
- **Release link:** find your record on Discogs, copy the link of its page and paste it here (the release number works too). Take the page of one version: a link with `/master/` stands for all versions together. Then press `Enter` or click **Load release**.
- **Side in file:** which side of the record your file holds, or **All**.
- If the release has another number of tracks than were found, **Split into N** splits for that number.
- **Your own tags** (**Encoded by**, **Rating**) are written into the track files and remembered. They need a loaded release.
- The trash can removes the release; the titles stay.
- You can always type over a title.

**Without a Discogs account or token** everything here works; Discogs only answers more slowly if you ask often.

A loaded release goes on to the next file only if that file is in the same folder and its name differs only in the side (`Side A`, `Side B`). Otherwise the panel says `Release not used yet` until you choose the side.

### Save and export

**Save cut list** writes text files beside your recording, not tracks you can play; those come from **Export…**. The audio is not copied or changed:

- the cut lists you chose with the arrow beside **Save cut list**: **CUE sheet**, **RX marker list** (both on at the start), **LosslessCut project**
- the titles, as `<name>-tracks.txt`
- your faults, as `<name>-faults.txt` (**Fault list**)

Before a file is replaced that holds something else, you are asked. The demo side cannot be saved. When you open another side or close the window with unsaved changes, you are asked too.

**Export…** writes one audio file per track:

![The Export dialog: format FLAC, WAV or Original, the folder, four checkboxes and the Export button](docs/export.png)

- **FLAC** and **WAV** are lossless. **Original** keeps the format of your recording and does not re-encode (needs `ffmpeg`).
- **Folder:** a folder named after your file, beside it, unless you choose another with **Change…**.
- **Fade cuts, 10 ms** prevents clicks at the cuts.
- **Leave out faults** removes what you marked to be left out.
- **Discogs tags and names** and **Album folder** need a loaded release.

Export asks before it replaces files. The top bar shows the progress, with a button to cancel; files that are already written stay. If you close the window during an export, it asks `Cancel the export?` first.

**Original cuts in steps.** It copies the sound in the blocks the file is made of, so a cut can only fall between two blocks. MP3, M4A/AAC, Ogg and Opus are off by a few hundredths of a second at most. FLAC can be off by up to about a tenth, and WAV and AIFF can end that much late. There are no fades, and faults stay in. If the cuts must be exact, choose **FLAC** or **WAV**: the files are bigger, but they are cut where you set them.

**Lossy recordings** (MP3, AAC, Ogg, Opus): turning them into FLAC or WAV makes bigger files, not better sound, but the cuts are exact. If `ffmpeg` is there, **Original** is chosen for you, for that side only: the next lossless side has your own choice again.

### Settings

The gear in the top bar. It holds the [Discogs token](#getting-a-discogs-personal-access-token) and the place of [ffmpeg](#optional-ffmpeg). Under **Updates** you see your version and can click **Check now** (once a newer version is found, **Download** takes its place); with **Check daily** the program asks once a day. A newer version shows as a dot on the gear, with **Download** and **Skip** in Settings. Nothing changes until you click **Save settings** (**Check now**, **Download**, **Skip** and **Remind me** act at once).

### Keyboard and mouse

Everything works from the keyboard. `Tab` and `Shift+Tab` go through the window, `Enter` presses the button or box that has the focus, the arrow keys move a focused slider. While you type in a field the keys belong to the field; with a menu or dialog open, `Space` and `Esc` are the only shortcuts; `Tab` and `Enter` work as usual.

| Action | Keys and mouse |
| --- | --- |
| Play or pause | `Space` |
| Go to the start of the music | `Home` |
| Move the playhead by 1 s, or 0.1 s | `Tab` to the waveform, then `Left` / `Right`, with `Shift` for 0.1 s |
| Previous or next track | `Up` / `Down`, or click a track |
| Show a track large | Double-click its row, or **Show track** |
| Split | `M` at the playhead, or double-click in the waveform |
| Join with the previous track | `Delete`, or right-click the start flag |
| Move a cut | Drag a flag, or type a time and press `Enter` |
| Mark a fault | `Shift` + drag across the waveform |
| Move a fault's edge | Drag its `[` or `]` bracket |
| Remove a fault mark | Select the fault, then `Delete` |
| Undo, redo | `Ctrl+Z`, `Ctrl+Y` or `Ctrl+Shift+Z` |
| Cancel a drag; else close the menu or dialog, clear the fault selection, close the panel | `Esc`, one thing per press |
| Zoom | Mouse wheel over the waveform, or the buttons at the bottom |
| Move along the side | Drag the waveform, `Shift` + wheel, or drag the small picture at the top |

## Command-line reference

```text
vinyl-slicer                         open the desktop editor
vinyl-slicer --gui SIDE.flac         open SIDE.flac in the desktop editor
vinyl-slicer SIDE.flac [...] [opts]  analyze files in CLI mode
vinyl-slicer FOLDER [...] [opts]     analyze all audio files in FOLDER (non-recursive)
```

Dropping an audio file or folder onto `vinyl-slicer.exe` runs CLI mode with default outputs (`--cue` and `--markers`). Existing cut lists and audio files are not overwritten unless `--force` is passed. The text file with the titles, `<name>-tracks.txt`, is different: every run except `--print` writes it, and rewrites it when the titles differ (for example with `--discogs` or `--names`), also without `--force`.

Folder arguments scan `.wav`, `.flac`, `.aif`, `.aiff`, `.mp3`, `.ogg`, `.m4a`, `.caf`, and `.mka` files. Other formats supported by `ffmpeg` (such as `.opus` or `.wma`) can be passed directly by filename.

### Output and metadata options

| Option | Description |
| --- | --- |
| `--cue` | Write CUE sheet `<name>.cue` (default when no output flag is set) |
| `--markers` | Write iZotope RX marker list `<name>.txt` (default when no output flag is set) |
| `--llc` | Write LosslessCut project `<name>-proj.llc` |
| `--split DIR` | Export one audio file per track into `DIR` (relative paths resolve next to the source file) |
| `--format flac\|wav\|copy` | Export format for `--split`: `flac` (default), `wav`, or `copy` (stream copy via `ffmpeg`) |
| `--names FILE` | Read track titles (one per line) from `FILE`; defaults to `<name>-tracks.txt` if present |
| `--discogs REF` | Fetch titles and tags from a Discogs release ID (`25004809`, `[r25004809]`) or URL |
| `--side X` | Select vinyl side (`A`, `B`, ...) for `--discogs`; inferred from filename if omitted |
| `--print`, `--dry-run` | Print analysis and detected tracks without writing files |
| `--force` | Overwrite existing cut lists and audio files (not needed for `<name>-tracks.txt`) |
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

Leading track numbers (`01.`, `1)`, `01 `) and `-` prefixes are stripped, empty lines are skipped, and anything after a tab character (such as a track duration) is ignored. **Save cut list** writes the titles back to `<name>-tracks.txt`. Titles that would be read differently (a leading number or dash, for example) are written as numbered lines; empty titles or spaces at an end need the first line `# Vinyl Slicer: exact titles`, after which each line is taken as it is behind its number.

### Discogs integration

In the **Titles** panel (or with `--discogs`), enter a release ID or paste a `discogs.com/release/...` URL:

- **Side matching.** Filenames containing patterns such as `Side B`, `Seite B`, `- B`, `_B`, or `(B)` automatically select that side's tracklist; you can switch with **Side in file** or choose **All**.
- **Track count check.** If the detected track count differs from the Discogs side, **Split into N** splits the side again for that number.
- **Metadata and filenames.** Exported FLAC and stream-copied (`Original`) tracks receive `ALBUM`, `ALBUMARTIST`, `ARTIST`, `TITLE`, `DATE`, `TRACKNUMBER` (continuous across sides), `DISCNUMBER`, `ORGANIZATION`, `GENRE`, `STYLE`, and `DISCOGS_*` tags, named `[disc.]NN - Artist - Title.<ext>`. **Album folder** in the Export dialog adds an `Artist\Artist - Year - Album` subfolder. WAV exports receive Discogs filenames without embedded tags.
- **Own fields.** Titles you type in the track list replace the Discogs titles. **Encoded by** and **Rating** are set under **Your own tags** and are remembered.

#### Getting a Discogs personal access token

Discogs lookups work without a token at a lower anonymous rate limit (25 requests/minute). Adding a free personal access token raises the limit to 60 requests/minute and avoids rate-limit pauses on multi-artist albums or batch CLI runs:

1. Sign in to (or create) a free account at [discogs.com](https://www.discogs.com/).
2. Open [Discogs Developer Settings](https://www.discogs.com/settings/developers) (also **Get a token** in **Settings**, while no token is there).
3. Click **Generate new token**. You do **not** need to click "Create an App" or fill out OAuth details; a personal access token is sufficient.
4. Copy the generated token string.
5. **In the window:** open **Settings** (the gear), paste the token into **Discogs token**, and click **Save settings**. It is stored as `DISCOGS_TOKEN` in your Windows user environment (`HKCU\Environment`), so the window and the command line both use it. The field never shows the stored token. **Remove token**, then **Save settings**, deletes it. A token set outside the program cannot be changed here.
6. **From PowerShell (without opening the window):**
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

If you want files with pauses removed, export individual tracks (`FLAC`, `WAV`, or `Original`) or export segments from the `-proj.llc` project in LosslessCut. For lossy inputs (MP3, M4A, Opus), the window chooses `Original` when `ffmpeg` is there, to avoid bigger files without better sound.

## How pause detection works

A fixed dB silence gate fails on vinyl because clicks and surface crackle routinely spike above any threshold. Vinyl Slicer computes a click-resistant level envelope in three steps:

1. **Band-pass filtering (120 Hz to 5 kHz)** removes subsonic warp/rumble and high-frequency hiss while keeping musical energy.
2. **10 ms sub-window medians** take the median energy of ten 1 ms slices, rejecting isolated clicks that span only 1 to 2 ms.
3. **250 ms running median** suppresses pops and brief surface bursts.

The detection threshold is then placed adaptively between the side's measured groove-noise floor and typical music level, while locked run-out grooves with repeating revolution clicks are excluded from the end of the side. When an expected track count `N` is provided, the `N - 1` highest-scoring pauses win.

On the 29-side reference set, automatic detection matched the exact track count on 28 sides, placing 292 of 300 track starts and 291 of 300 track ends within ±1.5 s of hand-placed RX markers.

### Known limitations

- **Songs that run into each other** without a drop to groove noise cannot be found by level; split them by hand, with a double-click in the waveform or `M`.
- **Forward skips.** A needle that jumps forward leaves out a piece of music. **Find skips** marks it only if the needle knocked (a thump), and the missing music cannot be brought back; a crossfade can only hide the jump. Record the side again to get it.
- **Very short tracks.** Pieces shorter than `--min-track` (default 20 s) or separated by pauses shorter than `--min-gap` (default 0.8 s) require lowering those thresholds or placing a manual cut.

## Configuration, caches, and updates

### Environment variables and local files

| Path or variable | Purpose |
| --- | --- |
| `DISCOGS_TOKEN` | Discogs personal access token (read from process or Windows user/system environment; saved to `HKCU\Environment` from the window) |
| `VINYLPIPE_CACHE` | Optional directory override for cached Discogs JSON responses |
| `%LOCALAPPDATA%\vinyl-slicer\discogs-cache\` | Default cache for Discogs release and artist JSON responses |
| `%LOCALAPPDATA%\vinyl-slicer\github-releases.json` | Cached GitHub Releases API response for update checks |
| `%APPDATA%\vinyl-slicer\discogs-tags.txt` | Remembered **Encoded by** and **Rating** |
| `%APPDATA%\vinyl-slicer\window.txt` | The Wave to Spectrum slider and which folding sections are open |
| `%APPDATA%\vinyl-slicer\ffmpeg-path.txt` | Path to a manually selected `ffmpeg.exe` |
| `<name>-faults.txt` beside the side | Marked faults in iZotope RX marker format; the name column keeps `[remove]` / `[keep]`, the repeat length and the crossfade |
| `%APPDATA%\vinyl-slicer\updates.txt` | Update check preferences (auto-check toggle, last check timestamp, ETag, skipped version) |

### Update checks

When **Check daily** is on in **Settings** (default), the program queries `api.github.com/repos/marcus-at-localhost/vinyl-slicer/releases` in the background at most once per 24 hours. Repeated checks send `If-None-Match` (ETag) so unchanged responses return `304 Not Modified` without consuming GitHub's anonymous rate limit.

Only the app version in `User-Agent` is transmitted. Vinyl Slicer never downloads or installs updates automatically; **Download** opens the GitHub release page in your browser.

## Development

Run the test suite:

```powershell
cargo test
```

The design rules of the window are in [docs/DESIGN.md](docs/DESIGN.md), its code in [docs/ui-code.md](docs/ui-code.md). Key dependencies: `eframe`/`egui` (UI), `cpal` (playback), `symphonia` (native audio decoding), `hound` (WAV), `flacenc` (FLAC), `rfd` (file dialogs), `ureq` (Discogs and GitHub API with native OS TLS), and `png` (headless screenshots).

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

Pushing a `v*` tag triggers [`.github/workflows/release.yml`](https://github.com/marcus-at-localhost/vinyl-slicer/blob/main/.github/workflows/release.yml), which runs tests, builds `vinyl-slicer.exe`, extracts the matching `CHANGELOG.md` section as release notes, and publishes `vinyl-slicer-windows.zip` to GitHub Releases.

## License

MIT. See [LICENSE](LICENSE).

The program includes two fonts under their own licenses: [Inter](https://rsms.me/inter/) (SIL Open Font License 1.1, [assets/INTER-LICENSE.txt](assets/INTER-LICENSE.txt)) and the icons of [Phosphor](https://phosphoricons.com/) (MIT, [assets/PHOSPHOR-LICENSE.txt](assets/PHOSPHOR-LICENSE.txt)).

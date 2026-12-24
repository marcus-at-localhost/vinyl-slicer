# Vinyl Slicer

[![Latest Release](https://img.shields.io/github/v/release/marcus-at-localhost/vinyl-slicer?label=release)](https://github.com/marcus-at-localhost/vinyl-slicer/releases/latest)
[![Release Build](https://github.com/marcus-at-localhost/vinyl-slicer/actions/workflows/release.yml/badge.svg)](https://github.com/marcus-at-localhost/vinyl-slicer/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Vinyl Slicer splits the recording of a record side into its tracks. It is for people who digitize their vinyl. You record one side as one file, and the program finds the pauses between the songs. Then you check the pauses, and you save or export the tracks.

It is one small program for Windows. It has a window for working by hand and a command line for whole folders. It never changes your recording.

![The whole window: the side as waveform and spectrum with a flag at each track start and end, the track list with titles below, the Split panel on the right](docs/window.png)

One side, open and split into five tracks. Flags mark where each track starts and ends. The list below holds the titles and times. The panel on the right is the tool in use, here **Split**.

## Features

- **Finds the pauses**, also when they crackle and hiss.
- **Waveform and spectrum.** See the music both ways, move the cuts by hand, listen to the transitions, undo up to 200 steps.
- **Repairs skips.** Finds places where the needle jumped back. Playback leaves them out, and so do the FLAC or WAV files that you export in the window.
- **Titles and tags** from Discogs or from a text file.
- **Cut lists** that leave the audio alone: CUE sheet, iZotope RX marker list, LosslessCut project.
- **Saved cuts come back** when you open a side again.
- **Track files** as FLAC or WAV, or in the original format without re-encoding (with `ffmpeg`).
- **Command line** for single files and whole folders.

## Installation

### Windows (portable binary)

1. Download `vinyl-slicer-windows.zip` from the [latest release](https://github.com/marcus-at-localhost/vinyl-slicer/releases/latest).
2. Extract the archive to any folder and run `vinyl-slicer.exe`.

You do not need an installer or an external runtime. The binary is not code-signed. Thus Windows SmartScreen can show a warning about an unknown publisher at the first start. Click **More info** and then **Run anyway**.

### Updating

1. Close Vinyl Slicer.
2. Download `vinyl-slicer-windows.zip` from the [latest release](https://github.com/marcus-at-localhost/vinyl-slicer/releases/latest).
3. Extract `vinyl-slicer.exe` over the old file.
4. Start it again. SmartScreen can show the warning again.

An update does not change your settings, because they are not in the folder of the program (see [Configuration](#configuration-caches-and-updates)). It also does not change your cut lists and track files. [CHANGELOG.md](CHANGELOG.md) lists the changes.

### Optional: ffmpeg

Vinyl Slicer decodes WAV, FLAC, AIFF, MP3, M4A/AAC, and Ogg Vorbis natively. Install `ffmpeg` only if you need:

- **Additional input formats** such as Opus or WMA.
- **Original-format export** (`Original` in the Export dialog, `--format copy` on the command line), which cuts MP3, M4A, Opus, or FLAC without re-encoding. See [Save and export](#save-and-export).

#### Option A: Download `ffmpeg.exe` from GitHub Releases (portable)

1. Open [GyanD/codexffmpeg Releases](https://github.com/GyanD/codexffmpeg/releases/latest) (or [FFmpeg-Builds Releases](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/latest)).
2. Under **Assets**, download the static 64-bit `.zip` archive:
   - On `GyanD/codexffmpeg`, select **`ffmpeg-...-essentials_build.zip`**. Use a `.7z` archive only if you have 7-Zip. Do not use a `-shared` build, because it needs more `.dll` files.
   - On `FFmpeg-Builds`, select **`ffmpeg-master-latest-win64-gpl.zip`**.
3. Open the `.zip`, open its `bin` folder, and copy **`ffmpeg.exe`** into the same folder as `vinyl-slicer.exe`. You do not need `ffplay.exe` and `ffprobe.exe`.
4. If a side did not open before, open it again.

You can also keep `ffmpeg.exe` in a different folder and select it one time. There are two ways:

- Click **Choose ffmpeg…** in the message about a side that needs it.
- Open **Settings** (the gear). Click **Choose…** next to **ffmpeg**, then click **Save settings**.

#### Option B: Install via Winget (Windows 10/11)

```powershell
winget install "FFmpeg (Essentials Build)"
```

Then start Vinyl Slicer again (or open a new terminal), because it must read the new `PATH`. Open the side again.

### Build from source

Requires [Rust](https://www.rust-lang.org/) 1.95 or newer.

```powershell
cargo build --release
```

Cargo writes the binary to `target/release/vinyl-slicer.exe`. On Windows, `build-release.cmd` also copies the finished program to `dist/vinyl-slicer.exe`.

## Quick start

### In the window

Start `vinyl-slicer.exe`.

1. Drag your recording into the window, or click **Open side…**. To try the program first, click **Try demo side**. The demo side is an artificial record side with crackle.
2. The program splits the side. Look at the flags and the track list. Click the second track or a later one. Then click the headphones above the list to hear how the track begins.
3. Correct the cuts that are wrong. Drag a flag to move a cut. Double-click in the waveform to add a cut. Right-click a start flag to remove a cut.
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

- **Top bar:** from left to right, it has these items:
  - **Open…** and the name of the side
  - the button that goes to the start of the music, the play and pause button, and the time
  - Undo and Redo
  - **Export…** and Settings (the gear)
  - **Save cut list** (only **Save** in a very narrow window)

  Save is blue while something is not saved. `Saved files differ` in the bottom line means that Save would change a file beside your recording. See [Open a side again](#open-a-side-again).
- **Waveform:** at the top is a small picture of the whole side. Drag in it to move the view. Below it are the time and the flags. A flag that points right is the start of a track. A flag that points left is its end. The number is the track number.
- **Track list:** title, start, end and length. Type into a title or a time to change it. The buttons above the list act on the selected track:
  - **Play track**
  - **Play transition** plays from 4 seconds before the start to 4 seconds after it.
  - **Show track**
  - **Split at playhead** and **Join with previous** are icons if there is no room for the words.
- **Right edge:** four icons open one panel at a time: **Split**, **Repair**, **Titles** and **File info**. Click the icon again to close the panel. A blue dot means that the tool changed something. A red dot means that something is missing.
- **Bottom line:** it shows the format (in wide windows only), the output level and what is not saved yet. It also has the **Wave** to **Spectrum** slider and zoom. The output level has a clip light. Click the light to reset it.

Short messages show over the waveform and then go away. A problem stays in a bar at the top until you solve it or close it.

### Waveform and spectrum

The slider at the bottom goes from **Wave** (loudness over time) to **Spectrum** (pitch and level as colors: dark is quiet, then blue, green, yellow and red). In the middle you see both. The first start uses the middle, and then the program remembers your setting. Click a word to go to that end. Double-click the slider to go to the middle.

![The end of a track with a fade-out three times: as waveform, both, and spectrum. In the waveform the last seconds are a thin line, in the spectrum the colors run on to the end flag](docs/wave-spectrum.png)

The same fade-out three times. In the waveform its last seconds are a thin line that looks almost the same as the pause. In the spectrum the notes stay visible much longer. The waveform is better for clicks and knocks.

### How the pauses are found

A record is never silent between songs, because it crackles. Thus the program does not look for silence. It uses a smooth level of the music range that ignores single clicks. For each side, it measures the level of the empty groove and the usual level of the music. Then it puts a threshold between the two. A part below the threshold that is long enough is a pause.

![A pause between two tracks: the level line drops below the dashed threshold, down to the dotted groove noise, between the end flag of track 03 and the start flag of track 04](docs/editor-gap.png)

A pause, close up, with the **Split** panel open. The white line is the level. The dashed line is the threshold. The dotted line is the noise of the empty groove. The dimmed part between the two flags is not in a track. The vertical white line in it is the playhead.

The **Split** panel changes how this works:

| Slider | What it does | Turn it when |
| --- | --- | --- |
| **Track count** | **Auto** finds the number itself. A number uses the clearest pauses for that many tracks. If there are too few, the program increases the sensitivity and accepts shorter pauses. Another side starts with **Auto** again. | You know how many songs the side has |
| **Sensitivity** | The position of the threshold, from 5 % to 75 % of the distance from groove noise to music | Higher if noisy pauses are missed, lower if quiet music is cut |
| **Shortest pause** | A quiet part that is shorter than this is not a pause | Lower for very short pauses, higher if breaks inside songs are cut |
| **Shortest track** | No track is made shorter than this | Lower for interludes and very short songs |
| **Pauses** | **Leave out**: pauses are not in a track. **Keep**: each pause stays with the track before it. | |
| **Pre-roll** | How much of the pause stays before the first sound of a track | Higher if beginnings sound clipped |
| **Post-roll** | How much stays after a track has faded out (with **Leave out**) | Higher if endings are cut off |

Double-click a slider to reset it. Click its value to type a new one. Click the reset icon at the top of the panel to reset all sliders. **Level and threshold** shows or hides the two lines.

The program splits the side again when you move a slider. This stops after you change a cut by hand, so that you do not lose your work. A change by hand is a track that you add or join, or a start or end that you move or type. Click **Split again** to replace your cuts. **Undo** brings them back. Only **Pauses** and **Post-roll** continue to act immediately.

[Saved cuts](#open-a-side-again) count as cuts set by hand. For them, only **Pauses** acts immediately.

If you ask for more tracks than there are pauses, the panel shows a message, for example `3 of 5 pauses found`. Double-click the waveform to add the missing cuts.

### Check start

`Check start` in the track list marks a start after an unclear pause. The program is less than 60 % sure about it. Click the mark. The waveform shows the place. Listen with **Play transition** (the headphones).

- If the cut is right, do nothing.
- If the cut is in the wrong place, drag the flag or type the time. The mark goes away.
- If no new song starts there, click **Join with previous**.

### Move, add and remove cuts

- Drag a start or end flag. **Esc** while dragging puts it back.
- Double-click inside a track to split it there, or press `M` to split at the playhead.
- Right-click a start flag, or press `Delete`, to join the track with the one before.
- Type times in the list as `m:ss.cc`, `h:mm:ss` or seconds.

You can undo each change to cuts, titles, faults and split settings.

### Repair skips and thumps

Open **Repair** and click **Find skips**. It looks for two kinds of fault:

- **Skip:** the needle jumped back, and a piece of the groove plays again. The length of the repeated piece is one or two turns of the record. One turn is 1.8 s at 33⅓ rpm, 1.33 s at 45, and 0.77 s at 78. The program leaves out a skip immediately.
- **Thump:** the needle knocked. Often it jumped forward, and sometimes it hit a deep scratch. The program only marks a thump, and you decide what to do.

![The Repair panel with a list of two faults, and in the waveform a hatched part that is left out and a part with brackets only](docs/repair.png)

The demo side with two marked parts. The program leaves out the hatched part. The part with brackets only has a mark and stays in the audio.

- Click a fault in the list or in the waveform. The playhead waits 5 s before it.
- **Recorded** plays it as it is. **Repaired** plays the place again and again without the fault. **Close-up** shows it large and moves the slider to **Wave**.
- **Leave out** switches the repair on or off. **Remove mark** deletes the mark. The program never changes the audio itself.
- Drag the `[` and `]` brackets to move the edges, or type the times. **Crossfade** blends the two sides of the join. The default is 10 ms, and 0 ms is a hard cut. You can drag the brackets while **Repaired** plays.
- To mark something yourself, hold `Shift` and drag across the waveform, or click **Mark at playhead**. Playback and FLAC or WAV export then leave out that part. To keep the part, switch off **Leave out**.
- The power icon at the top of the panel (**Bypass**) plays everything as recorded. It is only for listening and does not change the export.
- **Save cut list** writes the marks to `<name>-faults.txt`. The program reads them again when you open the side.
- The folder icon (**Load fault list…**) reads such a list, or any iZotope RX marker list. The new list replaces your marks. **Undo** brings them back. Each region of an RX marker list becomes a fault that the program leaves out.
- Do not load the `<name>.txt` that **Save cut list** wrote for your tracks. If you do, the program leaves out every track.

Playback and FLAC or WAV export in the window leave out the faults that you chose. `--split` on the command line does not leave them out. Cut lists do not change, and `Original` export keeps the faults.

#### Checking a skip

![Close-up of a skip: the same shape three times, labelled 1st play, 2nd and 3rd, the last two hatched; dashed lines and the edge of the hatching mark the turns](docs/skip-check.png)

This demo side has an artificial skip, where the needle jumped back twice. Click **Close-up**. Dashed lines mark the turns of the record. The **1st play** is the good one. The program leaves out the hatched repeats.

- **Look:** the plays have the same shape, with the same peaks at the same distance from the start of each turn. If they look different, it is not a skip.
- **Listen:** with **Recorded**, the same piece of music plays again. With **Repaired**, the music must continue without a gap or a jump in the rhythm.
- **If the join is not clean**, drag the `[` bracket. The panel then shows **Fit to 2 turns** (or the applicable number). This button moves the end to the point where the same groove starts again.

#### Checking a thump

![Close-up of a thump: one stroke a few times taller than the music, over within a few hundredths of a second](docs/thump-check.png)

This demo side has an artificial needle knock, shown in the close-up. The full picture is less than half a second long.

- **Look** in the waveform: a thump is one or two strokes that are much taller than the music around them. Immediately after it, the music is the same as before. A drum hit or a sung "b" or "p" is smaller and rings much longer.
- **Listen:** with **Recorded**, you hear a dull knock. If the tune or the words jump forward at the knock, music is missing. Then switch on **Leave out**. A longer **Crossfade** (up to 30 ms) hides the jump. If nothing is missing, keep that part. A restoration program can remove the knock.

#### How faults are found

After a jump back the same groove plays again. Thus almost every sample of the recording repeats, with the same crackle. Music that only repeats itself never matches so closely. The program looks for repeats with a length of full turns at 33⅓, 45 or 78 rpm. It follows them from the first jump to the point where the needle continued.

A jump forward repeats nothing. The program finds it only if the needle knocks when it lands. Such a knock is one hard, low stroke that is much louder than the music around it. It ends in less than 40 ms. The program cannot find a jump without a knock. Mark such a jump yourself.

### Titles

![Left the track list with titles filled in, right the Titles panel with artist and album, the Discogs release and the choice of side](docs/titles.png)

A loaded release fills in the titles.

- The program writes **Artist - Album** into cut lists. The file name is the initial value. Saved cuts bring it back from the CUE sheet.
- **Read from file** takes the titles from `<name>-tracks.txt` beside your recording (see [Track names](#track-names-and-discogs-tagging)). The program also reads such a file automatically when you open the side.
- **Release link:** find your record on Discogs, copy the link of its page and paste it here. You can also type the release number. Use the page of one version. A link with `/master/` is for all versions together. Then press `Enter` or click **Load release**.
- **Side in file:** which side of the record your file holds, or **All**.
- If the release has a different number of tracks than the program found, **Split into N** splits for that number.
- **Your own tags** (**Encoded by**, **Rating**) go into the track files, and the program remembers them. They need a loaded release.
- The trash can removes the release. The titles stay.
- You can always type a new title over an old one.

All of this works **without a Discogs account or token**. Discogs only answers more slowly if you send many requests.

The program uses a loaded release for the next file only in one case. That file must be in the same folder, and only the side in its name can differ (`Side A`, `Side B`). Otherwise the panel says `Release not used yet` until you choose the side.

### Save and export

**Save cut list** writes text files beside your recording. It does not write tracks that you can play. **Export…** writes the tracks. Save does not copy or change the audio. It writes these files:

- the cut lists you chose with the arrow beside **Save cut list**: **CUE sheet**, **RX marker list** (both on at the start), **LosslessCut project**
- the titles, as `<name>-tracks.txt`
- your faults, as `<name>-faults.txt` (**Fault list**)

The program asks before it replaces a file with different content. It also asks when you have unsaved changes and open another side or close the window. You cannot save the demo side.

Sometimes Save does not write the list that counts when you [open the side again](#open-a-side-again). If that list holds other cuts, the program tells you: `Older marker list has other cuts` or `Older CUE sheet has other cuts`. Choose that list in the Save menu too, and save again.

`Saved cuts won't load again` means that a track is too short for the cut lists. Make every track at least 0.2 s long, and save again.

**Export…** writes one audio file per track:

![The Export dialog: format FLAC, WAV or Original, the folder, four checkboxes and the Export button](docs/export.png)

- **FLAC** and **WAV** are lossless. **Original** keeps the format of your recording and does not re-encode (needs `ffmpeg`).
- **Folder:** a folder named after your file, beside it, unless you choose another with **Change…**.
- **Fade cuts, 10 ms** prevents clicks at the cuts.
- **Leave out faults** removes what you marked to be left out.
- **Discogs tags and names** and **Album folder** need a loaded release.

Export asks before it replaces files. The top bar shows the progress and a button to cancel. Files that are complete stay. If you close the window during an export, it asks `Cancel the export?` first.

**Original cuts in steps.** The file contains blocks of sound, and Original copies full blocks. Thus a cut can only be between two blocks. For MP3, M4A/AAC, Ogg and Opus, the error is a few hundredths of a second at most. For FLAC, the error can be about a tenth of a second. WAV and AIFF can end late by the same time.

Original has no fades and keeps the faults. If the cuts must be exact, select **FLAC** or **WAV**. The files are larger, but the cuts are where you set them.

**Lossy recordings** (MP3, AAC, Ogg, Opus): FLAC or WAV makes the files larger and the cuts exact. It does not make the sound better. If `ffmpeg` is available, the program selects **Original** for that side only. The next lossless side uses your own choice again.

### Open a side again

Open a side that has a marker list or a CUE sheet beside it. The program shows the saved cuts, not the pauses that it finds. A bar above the waveform tells you this, with the number of tracks and the date of the list.

![The window with a bar above the waveform: Saved cuts loaded, 5 tracks, Dec 24, and the button Find cuts again](docs/saved-cuts.png)

The demo side as it looks with saved cuts.

- **Find cuts again** finds the pauses with your split settings. The bar then offers **Use saved cuts**. Each button is one step that **Undo** takes back.
- No file changes until you save.

The files give these things:

| What | Comes from |
| --- | --- |
| Cuts | The RX marker list `<name>.txt`, from this program or from iZotope RX. If that list is missing, does not fit or cannot be read, the CUE sheet `<name>.cue` |
| Titles | The titles file `<name>-tracks.txt`. A CUE sheet with the same number of tracks names the tracks that the file does not name. A line such as `Track 03` for track 3 is not a name |
| Artist - Album | The CUE sheet |

A list fits if no track ends after the side and no two tracks overlap. Each track must be at least 0.2 s long.

A CUE sheet has no end for the last track. The program finds that end in the audio. The program writes LosslessCut projects, but it does not read them.

The bar can also show `Saved cuts don't fit this side` or `Can't read saved cuts`. You then see new cuts.

### Settings

Click the gear in the top bar. Settings has the [Discogs token](#getting-a-discogs-personal-access-token) and the location of [ffmpeg](#optional-ffmpeg).

**Updates** shows your version and **Check now**. With **Check daily**, the program looks for a new version one time each day. If there is a newer version, the gear shows a dot. Settings then shows **Download** in the place of **Check now**, and **Skip**.

No setting changes until you click **Save settings**. Only **Check now**, **Download**, **Skip** and **Remind me** act immediately.

### Keyboard and mouse

You can do everything with the keyboard. `Tab` and `Shift+Tab` go through the window. `Enter` presses the button or box that has the focus. The arrow keys move a slider that has the focus.

While you type in a field, the field gets all keys. While a menu or dialog is open, `Space` and `Esc` are the only shortcuts. `Tab` and `Enter` work as usual.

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
| Cancel a drag. If there is no drag, close the menu or dialog, clear the fault selection, or close the panel | `Esc`, one thing for each press |
| Zoom | Mouse wheel over the waveform, or the buttons at the bottom |
| Move along the side | Drag the waveform, `Shift` + wheel, or drag the small picture at the top |

## Command-line reference

```text
vinyl-slicer                         open the desktop editor
vinyl-slicer --gui SIDE.flac         open SIDE.flac in the desktop editor
vinyl-slicer SIDE.flac [...] [opts]  analyze files in CLI mode
vinyl-slicer FOLDER [...] [opts]     analyze all audio files in FOLDER (non-recursive)
```

If you drop an audio file or folder on `vinyl-slicer.exe`, it runs in CLI mode with the default outputs (`--cue` and `--markers`). The program replaces existing cut lists and audio files only with `--force`.

The text file with the titles, `<name>-tracks.txt`, is different. Each run writes it, except with `--print`. If the titles differ, for example with `--discogs` or `--names`, the run replaces the file also without `--force`. There is one exception. If the file holds more names than the run has tracks, only `--force` replaces it. A line such as `Track 03` for track 3 is not a name.

Folder arguments scan `.wav`, `.flac`, `.aif`, `.aiff`, `.mp3`, `.ogg`, `.m4a`, `.caf`, and `.mka` files. For other formats that `ffmpeg` supports (such as `.opus` or `.wma`), give the file name directly.

### Output and metadata options

| Option | Description |
| --- | --- |
| `--cue` | Write CUE sheet `<name>.cue` (default when no output flag is set) |
| `--markers` | Write iZotope RX marker list `<name>.txt` (default when no output flag is set) |
| `--llc` | Write LosslessCut project `<name>-proj.llc` |
| `--split DIR` | Export one audio file per track into `DIR` (relative paths resolve next to the source file) |
| `--format flac\|wav\|copy` | Export format for `--split`: `flac` (default), `wav`, or `copy` (stream copy via `ffmpeg`) |
| `--names FILE` | Read track titles (one per line) from `FILE`. The default is `<name>-tracks.txt`, if it exists |
| `--use-saved` | Use the [saved cuts](#saved-cuts-on-the-command-line) beside the side, not new ones |
| `--discogs REF` | Fetch titles and tags from a Discogs release ID (`25004809`, `[r25004809]`) or URL |
| `--side X` | Select vinyl side (`A`, `B`, ...) for `--discogs`. Without this option, the program reads the side from the file name |
| `--print`, `--dry-run` | Print analysis and detected tracks without writing files |
| `--force` | Overwrite existing cut lists and audio files. `<name>-tracks.txt` needs it only if the file holds more names than the run has tracks |
| `--skips` | Also look for skips and thumps and list them as warnings with their times. This option does not write or change anything |
| `--gui` | Open the input file in the desktop editor instead of running headless |
| `--screenshot FILE.png` | Render the demo side to `FILE.png` and exit (used for automated UI checks) |

### Detection options

| Option | Default | Description |
| --- | --- | --- |
| `--tracks N` | `0` | Expected track count (`0` = automatic, `N > 0` uses the `N - 1` clearest pauses) |
| `--sensitivity P` | `30` | Threshold placement between groove noise (`0`) and music level (`100`), clamped to `5..75` |
| `--min-gap S` | `0.8` | Minimum pause duration in seconds |
| `--min-track S` | `20` | Minimum track duration in seconds |
| `--pre-roll S` | `0.3` | Pause retained before each track onset in seconds |
| `--post-roll S` | `0.5` | Tail retained after each track fade-out in seconds |
| `--keep-gaps`, `--gapless` | off | Attach each inter-track pause to the preceding track instead of leaving pauses out |
| `--drop-gaps` | on | Leave inter-track pauses out of track regions (default) |

### Saved cuts on the command line

A normal run finds the pauses again. If the saved cuts differ, it tells you:

```text
Saved cuts not used: 5 tracks, Dec 24 (--use-saved takes them)
```

With `--use-saved`, the run takes the saved cuts for the printed list, the cut lists and `--split`:

```powershell
vinyl-slicer "Artist - Album - Side A.flac" --use-saved --split tracks
```

The files give the same things as [in the window](#open-a-side-again). `--names` and `--discogs` replace the titles. With `--names`, the run does not read CUE titles. The detection options do not move saved cuts, except the last end from a CUE sheet.

The run also writes the cut lists that are missing. With `--use-saved`, a side fails if it has no marker list and no CUE sheet. It also fails if no list fits and can be read. The program then continues with the next side.

The program protects your saved cuts:

- Do not use `--force` without `--use-saved` if you want to keep your cuts. Such a run replaces the cut lists with the cuts that it finds. It then prints `Saved cuts replaced: 5 tracks, Dec 24`.
- A normal run can find a CUE sheet with other cuts and no marker list. It then writes no marker list, because the new list would count first. `--force` writes it.
- With `--use-saved --force`, a marker list that did not give the cuts stays as it is.
- If the marker list is damaged, the run prints `Warning: marker list not readable` and the reason.

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | All files processed |
| `1` | One or more files failed to load/export, had no usable saved cuts for `--use-saved`, or Discogs lookup failed |
| `2` | Invalid arguments or no matching audio files found |

## Track names and Discogs tagging

### Sidecar track lists (`<name>-tracks.txt`)

If there is a UTF-8 text file `<name>-tracks.txt` next to `<name>.flac`, Vinyl Slicer automatically loads its lines as track titles:

```text
01. Walking In Jerusalem
02. The Glory Road
03. I'll Live On
```

The program reads the lines as follows:

- It removes track numbers (`01.`, `1)`, `01 `) and `-` at the start of a line.
- It ignores empty lines.
- It ignores all text after a tab character, such as a track duration.

**Save cut list** writes the titles back to `<name>-tracks.txt`. Some titles need numbered lines, for example a title that starts with a number or a dash. Empty titles, or titles with a space at an end, need the first line `# Vinyl Slicer: exact titles`. After that line, the program reads the text behind each number without changes.

### Discogs integration

In the **Titles** panel (or with `--discogs`), enter a release ID or paste a `discogs.com/release/...` URL:

- **Side matching.** A file name with a pattern such as `Side B`, `Seite B`, `- B`, `_B`, or `(B)` automatically selects the track list of that side. You can change the side with **Side in file** or select **All**.
- **Track count check.** If the detected track count differs from the Discogs side, **Split into N** splits the side again for that number.
- **Metadata and filenames.** The file name of an exported track is `[disc.]NN - Artist - Title.<ext>`. **Album folder** in the Export dialog adds an `Artist\Artist - Year - Album` subfolder. WAV files get the Discogs file names, but no tags. FLAC and `Original` (stream copy) files get these tags:
  - `ALBUM`, `ALBUMARTIST`, `ARTIST`, `TITLE`, `DATE`
  - `TRACKNUMBER` (continuous across sides), `DISCNUMBER`
  - `ORGANIZATION`, `GENRE`, `STYLE`, `DISCOGS_*`
- **Own fields.** Titles that you type in the track list replace the Discogs titles. Set **Encoded by** and **Rating** under **Your own tags**. The program remembers them.

#### Getting a Discogs personal access token

Discogs works without a token, but with a lower limit of 25 requests/minute. A free personal access token increases the limit to 60 requests/minute. It prevents pauses for albums with many artists and for CLI runs with many files. To get a token:

1. Sign in to (or create) a free account at [discogs.com](https://www.discogs.com/).
2. Open [Discogs Developer Settings](https://www.discogs.com/settings/developers) (also **Get a token** in **Settings**, while no token is there).
3. Click **Generate new token**. Do **not** click "Create an App" and do not enter OAuth details. A personal access token is sufficient.
4. Copy the generated token string.
5. **In the window:** open **Settings** (the gear), paste the token into **Discogs token**, and click **Save settings**. The program stores it as `DISCOGS_TOKEN` in your Windows user environment (`HKCU\Environment`). The window and the command line both use it. The field never shows the stored token. To delete the token, click **Remove token**, then **Save settings**. You cannot change a token here if you set it outside the program.
6. **From PowerShell (without opening the window):**
   ```powershell
   [Environment]::SetEnvironmentVariable("DISCOGS_TOKEN", "paste_your_token_here", "User")
   ```
   Then open a new terminal window. For the current session only, set `$env:DISCOGS_TOKEN = "paste_your_token_here"`.

## Output formats and CUE behavior

### Non-destructive cut lists

The program saves these files next to the source audio file. It does not change or re-encode the audio:

- **CUE sheet (`.cue`).** Players such as foobar2000 use it to show one side file as separate tracks. LosslessCut can import it. The performer and album fields come from `Artist - Album`.
- **LosslessCut project (`<name>-proj.llc`).** LosslessCut loads it automatically when you open the audio file. It keeps the exact start and end time of each segment.
- **RX marker list (`.txt`).** A tab-separated region file in the `Time` marker export format of iZotope RX.

### Why CUE sheets include pauses

The CUE format defines track start points (`INDEX 01`) and optional pre-gap markers (`INDEX 00`), not standalone track end times. Each track plays until the next track begins, and the final track runs to the end of the file. If you play a `.cue` file directly, you hear the pauses between the tracks.

To get files without the pauses, export separate tracks (`FLAC`, `WAV`, or `Original`). You can also export the segments of the `-proj.llc` project in LosslessCut. For lossy inputs (MP3, M4A, Opus), the window selects `Original` if `ffmpeg` is available. This prevents larger files without better sound.

## How pause detection works

A silence gate with a fixed dB value does not work on vinyl, because clicks and crackle often go above the threshold. Vinyl Slicer calculates a level curve that clicks do not change much. It uses three steps:

1. **Band-pass filtering (120 Hz to 5 kHz)** removes low rumble (also from a warped record) and high-frequency hiss. It keeps the energy of the music.
2. **10 ms sub-window medians** take the median energy of ten 1 ms slices. This ignores single clicks with a length of only 1 to 2 ms.
3. **250 ms running median** ignores pops and short bursts of surface noise.

The program then puts the threshold between the measured groove noise and the usual music level of the side. It ignores a locked run-out groove, with a click on each turn, at the end of the side. If you give a track count `N`, the program uses the `N - 1` pauses with the highest scores.

The reference set has 29 sides. Automatic detection found the exact track count on 28 sides. It put 292 of 300 track starts and 291 of 300 track ends within ±1.5 s of the RX markers set by hand.

### Known limitations

- **Songs without a pause between them.** If the level does not go down to the groove noise, the program cannot find the cut. Split such songs by hand, with a double-click in the waveform or `M`.
- **Forward skips.** If the needle jumps forward, a piece of music is missing. **Find skips** marks the place only if the needle knocked (a thump). A crossfade can only hide the jump. To get the missing music, record the side again.
- **Very short tracks.** The program does not find a track that is shorter than `--min-track` (default 20 s). It also does not find a pause that is shorter than `--min-gap` (default 0.8 s). Decrease these values or set the cut by hand.

## Configuration, caches, and updates

### Environment variables and local files

| Path or variable | Purpose |
| --- | --- |
| `DISCOGS_TOKEN` | Discogs personal access token. The program reads it from the process or the Windows user/system environment. The window saves it to `HKCU\Environment` |
| `VINYLPIPE_CACHE` | Optional directory override for cached Discogs JSON responses |
| `%LOCALAPPDATA%\vinyl-slicer\discogs-cache\` | Default cache for Discogs release and artist JSON responses |
| `%LOCALAPPDATA%\vinyl-slicer\github-releases.json` | Cached GitHub Releases API response for update checks |
| `%APPDATA%\vinyl-slicer\discogs-tags.txt` | Remembered **Encoded by** and **Rating** |
| `%APPDATA%\vinyl-slicer\window.txt` | The Wave to Spectrum slider and which folding sections are open |
| `%APPDATA%\vinyl-slicer\ffmpeg-path.txt` | Path to a manually selected `ffmpeg.exe` |
| `<name>-faults.txt` beside the side | Marked faults in iZotope RX marker format. The name column keeps `[remove]` / `[keep]`, the repeat length and the crossfade |
| `%APPDATA%\vinyl-slicer\updates.txt` | Update check preferences (auto-check toggle, last check timestamp, ETag, skipped version) |

### Update checks

When **Check daily** is on in **Settings** (default), the program queries `api.github.com/repos/marcus-at-localhost/vinyl-slicer/releases` in the background. It does this a maximum of one time in 24 hours. Later checks send `If-None-Match` (ETag). If nothing changed, GitHub answers `304 Not Modified`, and the check does not count against the anonymous rate limit.

The program sends only its version, in `User-Agent`. Vinyl Slicer never downloads or installs updates automatically. **Download** opens the GitHub release page in your browser.

## Development

Run the test suite:

```powershell
cargo test
```

The design rules of the window are in [docs/DESIGN.md](docs/DESIGN.md), its code in [docs/ui-code.md](docs/ui-code.md). The main dependencies are:

- `eframe`/`egui`: UI
- `cpal`: playback
- `symphonia`: native audio decoding
- `hound`: WAV
- `flacenc`: FLAC
- `rfd`: file dialogs
- `ureq`: Discogs and GitHub API with native OS TLS
- `png`: headless screenshots

### Detection regression check

If you change `src/detect.rs`, compare the detection accuracy before and after your change. Use a folder of vinyl sides with reference iZotope RX marker files (`<name>.txt`):

```powershell
vinyl-slicer FOLDER --print
```

If `<name>.txt` exists beside an audio file, a run without `--use-saved` prints the start and end deviations of each track (`Start vs RX`, `End vs RX`). It also prints a summary for all sides:

- the sides with the exact track count
- the starts and ends within ±1.5 s
- the mean deviation

Compare the totals with the baseline before you commit a detection change.

### Cutting a release

1. Update `version` in `Cargo.toml` (used by the window title and update checker).
2. Move the entries from `## [Unreleased]` in [CHANGELOG.md](CHANGELOG.md) into `## [X.Y.Z] - YYYY-MM-DD`. Update the comparison links. `cargo test` makes sure that `CHANGELOG.md` has a section with text for the version in `Cargo.toml`.
3. Commit, create an annotated tag `vX.Y.Z`, and push `main` and the tag.

Pushing a `v*` tag triggers [`.github/workflows/release.yml`](https://github.com/marcus-at-localhost/vinyl-slicer/blob/main/.github/workflows/release.yml), which does these steps:

1. It runs the tests.
2. It builds `vinyl-slicer.exe`.
3. It uses the applicable `CHANGELOG.md` section as release notes.
4. It publishes `vinyl-slicer-windows.zip` to GitHub Releases.

## License

MIT. See [LICENSE](LICENSE).

The program includes two fonts under their own licenses: [Inter](https://rsms.me/inter/) (SIL Open Font License 1.1, [assets/INTER-LICENSE.txt](assets/INTER-LICENSE.txt)) and the icons of [Phosphor](https://phosphoricons.com/) (MIT, [assets/PHOSPHOR-LICENSE.txt](assets/PHOSPHOR-LICENSE.txt)).

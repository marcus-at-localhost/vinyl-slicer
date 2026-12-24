# User guide

This guide describes the window of Vinyl Slicer. See also [Command line](command-line.md), [Titles and tags](titles-and-tags.md) and [Installation and settings](installation.md).

## The window

- **Top bar:** from left to right, it has these items:
  - **Open…** and the name of the recording
  - the button that goes to the start of the music, the play and pause button, and the time
  - Undo and Redo
  - **Export…** and Settings (the gear)
  - **Save cut list** (only **Save** in a very narrow window)

  Save is blue while something is not saved. `Saved files differ` in the bottom line means that Save would change a file beside your recording. See [Open a recording again](#open-a-recording-again).
- **Waveform:** at the top is a small picture of the whole recording. Drag in it to move the view. Below it are the time and the flags. A flag that points right is the start of a track. A flag that points left is its end. The number is the track number.
- **Track list:** title, start, end and length. Type into a title or a time to change it. The buttons above the list act on the selected track:
  - **Play track**
  - **Play transition** plays from 4 seconds before the start to 4 seconds after it.
  - **Show track**
  - **Split at playhead** and **Join with previous** are icons if there is no room for the words.
- **Right edge:** four icons open one panel at a time: **Split**, **Repair**, **Titles** and **File info**. Click the icon again to close the panel. A blue dot means that the tool changed something. A red dot means that something is missing.
- **Bottom line:** it shows the format (in wide windows only), the output level and what is not saved yet. It also has the **Wave** to **Spectrum** slider and zoom. The output level has a clip light. Click the light to reset it.

Short messages show over the waveform and then go away. A problem stays in a bar at the top until you solve it or close it.

## Waveform and spectrum

The slider at the bottom goes from **Wave** (loudness over time) to **Spectrum** (pitch and level as colors: dark is quiet, then blue, green, yellow and red). In the middle you see both. The first start uses the middle, and then the program remembers your setting. Click a word to go to that end. Double-click the slider to go to the middle.

![The end of a track with a fade-out three times: as waveform, both, and spectrum. In the waveform the last seconds are a thin line, in the spectrum the colors run on to the end flag](wave-spectrum.png)

The same fade-out three times. In the waveform its last seconds are a thin line that looks almost the same as the pause. In the spectrum the notes stay visible much longer. The waveform is better for clicks and knocks.

## How the pauses are found

A record is never silent between songs, because it crackles. Thus the program does not look for silence. It uses a smooth level of the music range that ignores single clicks. For each recording, it measures the level of the empty groove and the usual level of the music. Then it puts a threshold between the two. A part below the threshold that is long enough is a pause.

![A pause between two tracks: the level line drops below the dashed threshold, down to the dotted groove noise, between the end flag of track 03 and the start flag of track 04](editor-gap.png)

A pause, close up, with the **Split** panel open. The white line is the level. The dashed line is the threshold. The dotted line is the noise of the empty groove. The dimmed part between the two flags is not in a track. The vertical white line in it is the playhead.

The **Split** panel changes how this works:

| Slider | What it does | Turn it when |
| --- | --- | --- |
| **Track count** | **Auto** finds the number itself. A number uses the clearest pauses for that many tracks. If there are too few, the program increases the sensitivity and accepts shorter pauses. Another recording starts with **Auto** again. | You know how many songs the recording has |
| **Sensitivity** | The position of the threshold, from 5 % to 75 % of the distance from groove noise to music | Higher if noisy pauses are missed, lower if quiet music is cut |
| **Shortest pause** | A quiet part that is shorter than this is not a pause | Lower for very short pauses, higher if breaks inside songs are cut |
| **Shortest track** | No track is made shorter than this | Lower for interludes and very short songs |
| **Pauses** | **Leave out**: pauses are not in a track. **Keep**: each pause stays with the track before it. | |
| **Pre-roll** | How much of the pause stays before the first sound of a track | Higher if beginnings sound clipped |
| **Post-roll** | How much stays after a track has faded out (with **Leave out**) | Higher if endings are cut off |

Double-click a slider to reset it. Click its value to type a new one. Click the reset icon at the top of the panel to reset all sliders. **Level and threshold** shows or hides the two lines.

The program splits the recording again when you move a slider. This stops after you change a cut by hand, so that you do not lose your work. A change by hand is a track that you add or join, or a start or end that you move or type. Click **Split again** to replace your cuts. **Undo** brings them back. Only **Pauses** and **Post-roll** continue to act immediately.

[Saved cuts](#open-a-recording-again) count as cuts set by hand. For them, only **Pauses** acts immediately.

If you ask for more tracks than there are pauses, the panel shows a message, for example `3 of 5 pauses found`. Double-click the waveform to add the missing cuts.

## Check start

`Check start` in the track list marks a start after an unclear pause. The program is less than 60 % sure about it. Click the mark. The waveform shows the place. Listen with **Play transition** (the headphones).

- If the cut is right, do nothing.
- If the cut is in the wrong place, drag the flag or type the time. The mark goes away.
- If no new song starts there, click **Join with previous**.

## Move, add and remove cuts

- Drag a start or end flag. **Esc** while dragging puts it back.
- Double-click inside a track to split it there, or press `M` to split at the playhead.
- Right-click a start flag, or press `Delete`, to join the track with the one before.
- Type times in the list as `m:ss.cc`, `h:mm:ss` or seconds.

You can undo each change to cuts, titles, faults and split settings.

## Repair skips and thumps

Open **Repair** and click **Find skips**. It looks for two kinds of fault:

- **Skip:** the needle jumped back, and a piece of the groove plays again. The length of the repeated piece is one or two turns of the record. One turn is 1.8 s at 33⅓ rpm, 1.33 s at 45, and 0.77 s at 78. The program leaves out a skip immediately.
- **Thump:** the needle knocked. Often it jumped forward, and sometimes it hit a deep scratch. The program only marks a thump, and you decide what to do.

![The Repair panel with a list of two faults, and in the waveform a hatched part that is left out and a part with brackets only](repair.png)

The demo recording with two marked parts. The program leaves out the hatched part. The part with brackets only has a mark and stays in the audio.

- Click a fault in the list or in the waveform. The playhead waits 5 s before it.
- **Recorded** plays it as it is. **Repaired** plays the place again and again without the fault. **Close-up** shows it large and moves the slider to **Wave**.
- **Leave out** switches the repair on or off. **Remove mark** deletes the mark. The program never changes the audio itself.
- Drag the `[` and `]` brackets to move the edges, or type the times. **Crossfade** blends the two sides of the join. The default is 10 ms, and 0 ms is a hard cut. You can drag the brackets while **Repaired** plays.
- To mark something yourself, hold `Shift` and drag across the waveform, or click **Mark at playhead**. Playback and FLAC or WAV export then leave out that part. To keep the part, switch off **Leave out**.
- The power icon at the top of the panel (**Bypass**) plays everything as recorded. It is only for listening and does not change the export.
- **Save cut list** writes the marks to `<name>-faults.txt`. The program reads them again when you open the recording.
- The folder icon (**Load fault list…**) reads such a list, or any iZotope RX marker list. The new list replaces your marks. **Undo** brings them back. Each region of an RX marker list becomes a fault that the program leaves out.
- Do not load the `<name>.txt` that **Save cut list** wrote for your tracks. If you do, the program leaves out every track.

Playback and FLAC or WAV export in the window leave out the faults that you chose. `--split` on the command line does not leave them out. Cut lists do not change, and `Original` export keeps the faults.

### Checking a skip

![Close-up of a skip: the same shape three times, labelled 1st play, 2nd and 3rd, the last two hatched; dashed lines and the edge of the hatching mark the turns](skip-check.png)

This demo recording has an artificial skip, where the needle jumped back twice. Click **Close-up**. Dashed lines mark the turns of the record. The **1st play** is the good one. The program leaves out the hatched repeats.

- **Look:** the plays have the same shape, with the same peaks at the same distance from the start of each turn. If they look different, it is not a skip.
- **Listen:** with **Recorded**, the same piece of music plays again. With **Repaired**, the music must continue without a gap or a jump in the rhythm.
- **If the join is not clean**, drag the `[` bracket. The panel then shows **Fit to 2 turns** (or the applicable number). This button moves the end to the point where the same groove starts again.

### Checking a thump

![Close-up of a thump: one stroke a few times taller than the music, over within a few hundredths of a second](thump-check.png)

This demo recording has an artificial needle knock, shown in the close-up. The full picture is less than half a second long.

- **Look** in the waveform: a thump is one or two strokes that are much taller than the music around them. Immediately after it, the music is the same as before. A drum hit or a sung "b" or "p" is smaller and rings much longer.
- **Listen:** with **Recorded**, you hear a dull knock. If the tune or the words jump forward at the knock, music is missing. Then switch on **Leave out**. A longer **Crossfade** (up to 30 ms) hides the jump. If nothing is missing, keep that part. A restoration program can remove the knock.

### How faults are found

After a jump back the same groove plays again. Thus almost every sample of the recording repeats, with the same crackle. Music that only repeats itself never matches so closely. The program looks for repeats with a length of full turns at 33⅓, 45 or 78 rpm. It follows them from the first jump to the point where the needle continued.

A jump forward repeats nothing. The program finds it only if the needle knocks when it lands. Such a knock is one hard, low stroke that is much louder than the music around it. It ends in less than 40 ms. The program cannot find a jump without a knock. Mark such a jump yourself.

## Titles

![Left the track list with titles filled in, right the Titles panel with artist and album, the Discogs release and the choice of sides](titles.png)

A loaded release fills in the titles.

- The program writes **Artist - Album** into cut lists. The file name is the initial value. Saved cuts bring it back from the CUE sheet.
- **Read from file** takes the titles from `<name>-tracks.txt` beside your recording (see [Track names](titles-and-tags.md)). The program also reads such a file automatically when you open the recording.
- **Release link:** find your record on Discogs, copy the link of its page and paste it here. You can also type the release number. Use the page of one version. A link with `/master/` is for all versions together. Then press `Enter` or click **Load release**.
- **Sides in file:** the sides that your file holds. Select one side, the two sides of one record of a set (**A+B**, **C+D**), or **All**. The program reads the sides from the file name, for example `Side A+B`. It selects **All** if the name has no side letter.
- If the release has a different number of tracks than the program found, **Split into N** splits for that number.
- **Your own tags** (**Encoded by**, **Rating**) go into the track files, and the program remembers them. They need a loaded release.
- The trash can removes the release. The titles stay.
- You can always type a new title over an old one.

All of this works **without a Discogs account or token**. Discogs only answers more slowly if you send many requests.

The program uses a loaded release for the next file only in one case. That file must be in the same folder, and only the sides in its name can differ (`Side A` and `Side B`, or `Side A+B` and `Side C+D`). Otherwise the panel says `Release not used yet` until you choose the sides.

## Save and export

**Save cut list** writes text files beside your recording. It does not write tracks that you can play. **Export…** writes the tracks. Save does not copy or change the audio. It writes these files:

- the cut lists you chose with the arrow beside **Save cut list**: **CUE sheet**, **RX marker list** (both on at the start), **LosslessCut project**
- the titles, as `<name>-tracks.txt`
- your faults, as `<name>-faults.txt` (**Fault list**)

The program asks before it replaces a file with different content. It also asks when you have unsaved changes and open another recording or close the window. You cannot save the demo recording.

Sometimes Save does not write the list that counts when you [open the recording again](#open-a-recording-again). If that list holds other cuts, the program tells you: `Older marker list has other cuts` or `Older CUE sheet has other cuts`. Choose that list in the Save menu too, and save again.

`Saved cuts won't load again` means that a track is too short for the cut lists. Make every track at least 0.2 s long, and save again.

**Export…** writes one audio file per track:

![The Export dialog: format FLAC, WAV or Original, the folder, four checkboxes and the Export button](export.png)

- **FLAC** and **WAV** are lossless. **Original** keeps the format of your recording and does not re-encode (needs `ffmpeg`).
- **Folder:** a folder named after your file, beside it, unless you choose another with **Change…**.
- **Fade cuts, 10 ms** prevents clicks at the cuts.
- **Leave out faults** removes what you marked to be left out.
- **Discogs tags and names** and **Album folder** need a loaded release.

Export asks before it replaces files. The top bar shows the progress and a button to cancel. Files that are complete stay. If you close the window during an export, it asks `Cancel the export?` first.

**Original cuts in steps.** The file contains blocks of sound, and Original copies full blocks. Thus a cut can only be between two blocks. For MP3, M4A/AAC, Ogg and Opus, the error is a few hundredths of a second at most. For FLAC, the error can be about a tenth of a second. WAV and AIFF can end late by the same time.

Original has no fades and keeps the faults. If the cuts must be exact, select **FLAC** or **WAV**. The files are larger, but the cuts are where you set them.

**Lossy recordings** (MP3, AAC, Ogg, Opus): FLAC or WAV makes the files larger and the cuts exact. It does not make the sound better. If `ffmpeg` is available, the program selects **Original** for that recording only. The next lossless recording uses your own choice again.

## Open a recording again

Open a recording that has a marker list or a CUE sheet beside it. The program shows the saved cuts, not the pauses that it finds. A bar above the waveform tells you this, with the number of tracks and the date of the list.

![The window with a bar above the waveform: Saved cuts loaded, 5 tracks, Dec 24, and the button Find cuts again](saved-cuts.png)

The demo recording as it looks with saved cuts.

- **Find cuts again** finds the pauses with your split settings. The bar then offers **Use saved cuts**. Each button is one step that **Undo** takes back.
- No file changes until you save.

The files give these things:

| What | Comes from |
| --- | --- |
| Cuts | The RX marker list `<name>.txt`, from this program or from iZotope RX. If that list is missing, does not fit or cannot be read, the CUE sheet `<name>.cue` |
| Titles | The titles file `<name>-tracks.txt`. A CUE sheet with the same number of tracks names the tracks that the file does not name. A line such as `Track 03` for track 3 is not a name |
| Artist - Album | The CUE sheet |

A list fits if no track ends after the recording and no two tracks overlap. Each track must be at least 0.2 s long.

A CUE sheet has no end for the last track. The program finds that end in the audio. The program writes LosslessCut projects, but it does not read them.

The bar can also show `Saved cuts don't fit this recording` or `Can't read saved cuts`. You then see new cuts.

## Settings

Click the gear in the top bar. Settings has the [Discogs token](titles-and-tags.md#getting-a-discogs-personal-access-token) and the location of [ffmpeg](installation.md#ffmpeg).

**Updates** shows your version and **Check now**. With **Check daily**, the program looks for a new version one time each day. If there is a newer version, the gear shows a dot. Settings then shows **Download** in the place of **Check now**, and **Skip**.

No setting changes until you click **Save settings**. Only **Check now**, **Download**, **Skip** and **Remind me** act immediately.

## Keyboard and mouse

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
| Move along the recording | Drag the waveform, `Shift` + wheel, or drag the small picture at the top |

## Output formats and CUE behavior

### Non-destructive cut lists

The program saves these files next to the source audio file. It does not change or re-encode the audio:

- **CUE sheet (`.cue`).** Players such as foobar2000 use it to show one recording as separate tracks. LosslessCut can import it. The performer and album fields come from `Artist - Album`.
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

The program then puts the threshold between the measured groove noise and the usual music level of the recording. It ignores a locked run-out groove, with a click on each turn, at the end of the recording. If you give a track count `N`, the program uses the `N - 1` pauses with the highest scores.

The reference set has 29 recordings. Each holds one record side. Automatic detection found the exact track count on 28 of them. It put 292 of 300 track starts and 291 of 300 track ends within ±1.5 s of the RX markers set by hand.

### Known limitations

- **Songs without a pause between them.** If the level does not go down to the groove noise, the program cannot find the cut. Split such songs by hand, with a double-click in the waveform or `M`.
- **The change of side in one file.** The program ignores a locked run-out groove only at the end of the recording. Between two sides, its clicks can count as music. Examine the cuts at the change of side.
- **Forward skips.** If the needle jumps forward, a piece of music is missing. **Find skips** marks the place only if the needle knocked (a thump). A crossfade can only hide the jump. To get the missing music, record that part again.
- **Very short tracks.** The program does not find a track that is shorter than `--min-track` (default 20 s). It also does not find a pause that is shorter than `--min-gap` (default 0.8 s). Decrease these values or set the cut by hand.

# Changelog

Every published version of Vinyl Slicer and what it changes, newest first.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
version numbers [Semantic Versioning](https://semver.org/): the third number for a
fix, the second for a new feature or a new look.

The section of a version becomes the text of its GitHub release. Write it for the
person using the program, not for developers.

## [Unreleased]

## [0.11.0] - 2026-12-24

### Added

- More than one side in a file: a name such as `Side A+B`, `Side C & D` or `Side AB` now
  gives the titles and tags of these sides. Before, `Side A+B` gave only side A.
- For albums with more than one record, **Sides in file** in **Titles** also offers `A+B`,
  `C+D` and so on. The release goes on to the next file from `Side A+B` to `Side C+D`.
- Command line: `--side A+B` takes more than one side.

### Changed

- The window and the command line say "recording" for the file you open, because it can
  hold one side or the full record. **Open side…** is now **Open recording…**.
- Command line: a message tells you if the release does not have the side of `--side`.

### Fixed

- A word such as "Inside" or "Besides" in a file name no longer counts as a side.

## [0.10.0] - 2026-12-24

### Added

- **Settings** shows the licenses of the program, its fonts and its libraries.

### Changed

- The download is only `vinyl-slicer.exe`, no zip file. To update, replace the old file.

## [0.9.1] - 2026-12-24

### Changed

- Blue buttons are a deeper blue with white text, which is easier on the eye.
- Text has its natural proportions. Small text looked too narrow before.

## [0.9.0] - 2026-12-24

### Added

- Your saved cuts come back when you open a side again. The program reads the RX
  marker list. If it cannot use one, it reads the CUE sheet. It also reads a marker
  list from iZotope RX. The CUE sheet also gives "Artist - Album" and the titles that
  the titles file does not give.
- A bar says **Saved cuts loaded**, with the number of tracks and the date.
  **Find cuts again** finds the pauses anew, and **Use saved cuts** goes back.
  Each is one step that you can undo.
- The bar also tells you if the saved cuts do not fit the side or cannot be read.
- Command line: `--use-saved` takes the saved cuts, also for `--split`.

### Changed

- Save tells you if an older marker list or CUE sheet with other cuts would count
  when you open the side again. It also tells you if a track is too short for the
  saved cuts to load again.
- If you split in a pause, the new track goes on to the next start. If you join it
  with the track before, that track gets its old end back.
- **Split again** is blue only after you change a split setting. Until then it is
  gray, but it still replaces your cuts.
- A release that is carried on to the next side does not replace the "Artist - Album"
  of its CUE sheet, unless that is only the file name.
- A normal command-line run tells you if the saved cuts differ from the found ones.
- A normal run writes no new marker list beside a CUE sheet with other cuts, so
  that your saved cuts still count. `--force` writes it.
- With `--force` and without `--use-saved`, a run replaces your saved cuts with the
  found ones. It now tells you: `Saved cuts replaced: 5 tracks, Dec 24`.
- A run without `--force` no longer replaces a titles file that holds more names than
  the run has tracks.
- The command line warns you about a marker list that it cannot read.

## [0.8.0] - 2026-12-24

### Added

- Every action works from the keyboard. Tab goes through the window in reading
  order, Enter presses what has the focus, Space plays or pauses, Esc closes one
  thing per press, and screen readers get a name for each control. On the
  waveform, Left and Right move the playhead by 1 s, with Shift by 0.1 s.
- One **Save cut list** for cut lists, track names and the fault list. The arrow
  beside it picks the file types. It is blue while something is not saved.
  **Saved files differ** in the bottom line warns that the files of a side hold other
  cuts than you see: cuts set by hand are not read back.
- A question before unsaved changes are lost, when you open another side, drop a
  file or close the window. The bottom line says what is unsaved.
- The Wave to Spectrum setting is remembered for the next start.
- An output level meter with a clip light that stays until you click it.
- Opening a side, looking for skips, loading a release and exporting can be
  canceled. Track files already written stay, and closing the window during an
  export asks first.
- A side that needs ffmpeg offers **Get ffmpeg** and **Choose ffmpeg…**, and opens
  after the choice.
- Titles says where the Discogs link comes from, and what to do with a link that
  stands for all versions of a record.
- **Reset** in the Split panel brings all split settings back to their defaults.

### Changed

- A new window layout: open, play, undo, export and save are in one bar on top. A
  strip on the right opens one panel at a time: Split, Repair, Titles and File
  info. A dot on it shows missing cuts or a change. The bottom line holds format,
  level, the Wave to Spectrum slider and zoom. Export and Settings open as dialogs.
- A new look: neutral dark grays with a sky blue accent, the Inter font with
  digits of equal width, and new icons. Buttons, checkboxes and choices look and
  work alike, and a disabled one says what is missing. Texts are much shorter.
- Short messages appear over the waveform and go away by themselves. Problems say
  what to do and stay at the top until solved or dismissed.
- A calmer waveform: the selected track or fault has a frame and a tint, the
  others keep their full picture. Flags carry the track number. The level curve,
  threshold and groove noise show only while Split is open. Pauses are no longer
  shaded in color.
- The track list has one set of buttons for the selected track instead of buttons
  in every row. Only an unclear start is marked, with "Check start". The list of
  shortcuts is now in the README.
- New Split and Repair panels: sliders that show their value (double-click resets,
  click the value to type), "Pauses: Leave out / Keep", and for the selected fault
  the buttons **Recorded**, **Repaired** and **Close-up**.
- New Titles panel with "Artist - Album", "Read from file", the Discogs release,
  "Side in file" and "Your own tags". A release with another track count offers
  "Split into N".
- New Export and Settings dialogs. In Settings nothing changes before "Save
  settings", and the Discogs token is never shown. What a new version changes is
  on its release page, no longer in the program.
- The guide (README) is rewritten for the new window, with new pictures, and
  explains how to check a skip or thump.
- The demo side is offered only on the start screen, before a side is open.
- A start that you move or type counts as set by hand.
- Dragging a flag or fault bracket moves it as far as the mouse moves, without
  jumping to the pointer first.
- Messages that were still German are now English.

### Fixed

- A cut can be moved earlier into the track before, by dragging or typing. Before,
  a hand-added cut, or any cut with pauses kept, could only be moved later.
- A joined track no longer takes in the pause behind it, also in exported files.
- Splitting a track keeps an end you set by hand.
- Splitting again no longer loses titles you typed: they stay with the track that
  starts at the same place, and names from the names file win over a release.
- A loaded release no longer titles and tags the next side by itself. It follows
  only to a file in the same folder whose name differs in the side ("Side A",
  "Side B"), as one step you can undo. For any other file you choose the side first.
- Track names that start with a number or a dash, end with a comma or are empty
  come back from the names file as typed, also from the command line.
- A file that cannot be written completely leaves the old one as it was, track
  files of an export too.
- **Original** cuts Ogg and Opus recordings where you set the cuts, to within a few
  hundredths of a second. Before, a track could begin up to a second too early, with
  the end of the song before it.
- Exported FLAC files have a correct header. Before, strict programs could refuse them,
  and this program could open them only with ffmpeg.
- An export can no longer replace the recording it is cut from.
- An export into a chosen folder that has since gone says so, instead of making
  the folder again.
- A program chosen as ffmpeg is taken only if it is ffmpeg, and a choice that
  cannot be remembered says so.
- Skips that are found, a release or a side that finishes loading while you drag a flag
  or a fault bracket wait until you let go. Before, the drag could go on with another
  fault and leave out a long piece of music, or Esc no longer put the flag back.
- Canceling the opening of a side, or a file that cannot be opened, no longer stops the
  search for skips or the release that is loading. Only another side does.
- A flag you dragged still counts as set by hand after Undo and Redo, or after Esc in
  the next drag. Before, the next split slider replaced your cut without a word,
  **Split again** was off, and Undo could need an extra press that did nothing.
- Moving or typing the start or end of a fault can no longer crash the program. A
  loaded fault list with faults that overlap or lie outside the side is made to fit,
  and a message says how many could not be loaded.
- The window no longer stutters while the spectrum is shown, above all during playback
  in a large window and when you move or zoom the view of a long side.
- **Track count** goes back to **Auto** when you open another side, and **Original**,
  chosen for a lossy side, gives way to your own format for the next lossless one.
  Before, both stayed and could join tracks or change the format of the next side.
- Settings stay open, with what you typed, when another side has loaded.
- A time typed wrongly says what to type, and a typed time that changes nothing is
  no step to undo.

## [0.7.0] - 2026-12-20

### Changed

- Waveform and spectrogram: one slider right above the waveform, from **Wave** to
  **Spectrum** with both in between, as in iZotope RX (the View menu is gone). Click
  a word to jump to that end; **Level** next to it switches the overlay of the track
  splitting.

### Added

- **Skip repair** explains how to check each fault: what to look for and what to
  listen for. **Close-up in the waveform** switches to the waveform and zooms in on
  it. A selected skip shows every turn of the record as a dashed line (1st play, 2nd,
  3rd …), so the repeating stretches can be compared by eye.
- Clicking a thump zooms in close enough to see it.
- The guide (README) shows a skip and a thump in close-up and how to check them.

## [0.6.0] - 2026-12-20

### Added

- **Find skips** now also finds **thumps**: the needle knocking as it lands after a
  jump forward (where a piece of music is missing) or on a deep scratch. A thump is a
  single hard knock in the low end, far louder than the music and over within about
  25 ms; bass drums and plosives ring longer or are much weaker against the music
  around them. Thumps are only marked, not left out – listen, and switch on **Leave
  this part out** if music is missing.
- The command line (`--skips`) lists thumps too.

## [0.5.2] - 2026-12-20

### Fixed

- Clearer group names in the inspector: **Detection** is now **Track splitting** (it
  splits the side into tracks at the pauses) and **Skips & faults** is now **Skip
  repair**. The button **Detect again** is now **Split again**. A side with one
  track no longer says "1 tracks".
- **Skip repair**: the trash icon in every row of the list is gone; it was not
  clear whether it deleted audio, and it repeated the button below. A mark is now
  removed in one place, with **Remove mark** in the fault's editor (or the Delete
  key while the fault is selected). The audio is never touched; Ctrl+Z brings the
  mark back. The rows keep play and loop.

## [0.5.1] - 2026-12-20

### Fixed

- **Find skips** now finds the whole skip when the needle stayed in the same groove
  for a long time (five plays or more). Before, it often marked only the last two or
  three plays, because the turntable's speed wobbles slightly and the repeats are
  never exactly 1.800 s apart.
- A skip found is now cut to the sample at the point where the same groove comes round
  again, so the music plays on seamlessly. **Fit to n turns** does the same after you
  move the start by hand.
- Parts marked by hand (for example where the needle jumped forward and a piece of
  music is missing) now join with an equal-power crossfade, so the join has no
  quieter dip.

## [0.5.0] - 2026-12-20

### Added

- **Skips & faults**: a new group in the inspector. **Find skips** looks for places
  where the needle jumped back and a piece of the groove plays again (two or three
  times), and marks each one as a fault to leave out.
- Faults are a second kind of region: rose and hatched in the waveform, with a `[`
  bracket at the start and a `]` bracket at the end. Drag the brackets to the exact
  millisecond (zoom in with the mouse wheel), or type the times.
- Click a fault: the playhead waits 5 s before it. **From 5 s before** plays it as
  recorded, **Loop without it** plays the surroundings again and again with the
  fault left out, and the loop follows the brackets while you drag them.
- Mark a fault by hand with Shift+drag across the waveform or **Mark at playhead**.
- Each fault has its own crossfade (10 ms by default, 0 ms for a sample-exact cut).
- Playback leaves the marked parts out (can be switched off). FLAC and WAV exports
  leave them out too; the audio file itself never changes.
- **Save fault list** writes `<name>-faults.txt` beside the side, in the iZotope RX
  marker format, and the list is read again when the side is opened.
- Command line: `--skips` lists possible skips as warnings and changes nothing.
## [0.4.1] - 2026-12-08

### Changed

- The downloaded package includes the current guide, with a picture of the demo side zoomed into a pause between two tracks.

## [0.4.0] - 2026-12-08

### Added

- **Check for updates**: the new Updates group in the inspector shows this version,
  asks GitHub for a newer one at the press of a button and lists what changed.
  The window stays usable while it asks.
- Automatic check in the background, at most once a day (on by default, can be
  switched off in the Updates group). A newer version is announced in the status
  bar; a click on the note opens the Updates group. "Skip this version" silences
  the note for that version.
- "Download" opens the release page in the browser. The program never downloads or
  installs anything by itself.
- This change log. Each release on GitHub now carries the notes of its version.

### Fixed

- Links in the program (for example "Get a token" for Discogs) now open in the
  browser; before, clicking them did nothing.

## [0.3.0] - 2026-12-08

### Added

- Undo (Ctrl+Z) and Redo (Ctrl+Y or Ctrl+Shift+Z) for every change to the cut
  list: dragged flags, typed times, splits, joins, titles, a new detection and the
  titles from Discogs or a names file. The toolbar buttons name the step they take
  back.

## [0.2.0] - 2026-12-07

### Changed

- New workstation look: dark studio theme, icons, one shared selection for the
  waveform, the track table and the inspector.
- The waveform shows the spectrogram blended in, with the detection overlay on.
- The window title shows the version number.

## [0.1.0] - 2026-12-07

### Added

- Finds the pauses between the tracks of a vinyl side, also when the pauses
  crackle and hiss.
- Flags to move each track start and end by hand, split and join tracks.
- Saves cut lists next to the side: CUE, iZotope RX marker list and LosslessCut
  project.
- Exports the tracks as FLAC, WAV or cut from the original without re-encoding
  (with ffmpeg), tagged with titles from Discogs.
- Command line for the same steps without the window.

[Unreleased]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.11.0...HEAD
[0.11.0]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.9.1...v0.10.0
[0.9.1]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.5.2...v0.6.0
[0.5.2]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/marcus-at-localhost/vinyl-slicer/releases/tag/v0.1.0

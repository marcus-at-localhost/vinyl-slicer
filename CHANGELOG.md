# Changelog

Every published version of Vinyl Slicer and what it changes, newest first.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
version numbers [Semantic Versioning](https://semver.org/): the third number for a
fix, the second for a new feature or a new look.

The section of a version becomes the text of its GitHub release. Write it for the
person using the program, not for developers.

## [Unreleased]

### Added

- Every action works from the keyboard: Tab goes through the window in reading
  order, a dialog takes the focus and gives it back, and screen readers get a name
  for each control. Space plays or pauses also while a button or checkbox has the
  focus (Enter presses those), held keys act once, and Esc closes one thing per
  press.
- The waveform is a Tab stop: there Left and Right move the playhead by 1 s, with
  Shift by 0.1 s, and the view follows. Esc also puts back a drag of the overview
  bar.
- One **Save** for cut lists, track names and the fault list; the arrow beside it
  picks the file types.
- A question before unsaved changes are lost: when you open another side or the
  demo side, drop a file or close the window. The footer says what is unsaved.
- The Wave to Spectrum setting is remembered for the next start.
- An output level meter with a clip light that stays until you click it.
- Opening a side can be canceled.
- Looking for skips can be canceled.
- Loading a release from Discogs can be canceled.
- An export can be canceled; the files of the tracks already written stay. Its
  progress is in the top bar, and closing the window asks first.
- Reset in the Split panel brings all split settings back to their defaults,
  the track count too.

### Changed

- A new window layout: open, play, undo, export and save are in one bar on top.
  A strip on the right opens one panel at a time (Split, Repair, Titles, File
  info); a dot on it shows missing cuts or a change. Format, level, the Wave to
  Spectrum slider and zoom are in a footer. Export and Settings (Discogs token
  and updates) open as dialogs; "Artist - Album" is in the Titles panel only.
- Results show as short messages over the waveform that go away by themselves.
  Problems say what to do and stay in a bar above it until solved or dismissed.
- New Split and Repair panels: sliders with the value beside the name
  (double-click resets, click the value to type), "Pauses: Leave out / Keep",
  and Split again only when it would change something. In Repair, a compact
  fault list and, for the selected fault, the tiles Recorded, Repaired and
  Close-up; Bypass plays the side as recorded. In a low window the main button
  stays at the bottom of the panel. How to check a skip or thump by ear and eye
  is in the README.
- A calmer waveform: the selected track or fault has a frame and a tint while the
  other tracks keep their full picture. Lines and labels stay readable on the
  spectrum. Flags carry the track number; the titles below the waveform and the
  frequency labels are gone. The level curve, threshold and groove noise show only
  while Split is open. The colored shading of pauses is gone; unclear starts
  are marked in the track table.
- The track table has one set of buttons for the selected track (play, play the
  transition, show, split at the playhead, join with previous) instead of buttons
  in every row and a second track section in the Split panel. Only an unclear
  start is marked, with "Check start". The list of shortcuts is in the README.
- New Titles panel: "Artist - Album", "Read from file" (before "Names from file"),
  the Discogs release with "Side in file", and "Your own tags", which stays open
  or closed as you left it. Enter or "Load release" loads; "Remove release" is in
  the header. A release with another track count offers "Split into N", and says
  so first if that replaces hand-set cuts. What can go wrong says what to do.
  "Discogs tags and names" and "Album folder" are in the Export dialog. "Your
  own tags" can be typed only when they are written: with a release and with
  Discogs tags on.
- New Export and Settings dialogs. Export shows the format, the folder by its
  name and what goes into the files; without ffmpeg, "Original" says where to
  choose it. In Settings nothing changes before "Save settings", and the Discogs
  token is never shown. The new version is named with "Download" and "Skip";
  what changed is on its release page, no longer in the program. The buttons
  "All changes" and "Releases" are gone.
- In a small or zoomed window the waveform keeps its height: at a large zoom the
  track table shows two rows and scrolls. The side name shows enough to be read or
  is left out, and it is also in File info. Dialogs keep their buttons in view.
- Selecting a track, by click or key, brings its whole row into view.
- File info shows the side's name, the format, the folder (the path is in its
  tooltip), where the titles are from, and the levels of groove noise, music and
  threshold.
- What is switched on, such as Bypass or the open tool, has a blue frame, so it
  no longer looks like what the mouse is merely over.
- A time typed wrongly changes nothing and says what to type.
- A start that you move or type now counts as set by hand.
- Dragging a flag, line or fault bracket moves it as far as the mouse moves,
  without jumping to the pointer first.
- A new look: neutral dark grays with a sky blue accent, the Inter font with
  digits of equal width, and new icons.
- Buttons, checkboxes and choices look and work alike. Buttons show text or an
  icon, keyboard focus has a ring around the control, and a disabled button says
  what is missing. Many tooltips and panel texts are shorter.
- Messages that were still German are now English: a file that cannot be opened,
  read or decoded, an unsupported or empty file, a failed FLAC export, an
  unreadable time in a marker list, missing sound output, the name of the demo
  side and the closing line of the command line.

### Fixed

- Splitting again no longer loses titles you typed: they stay with the track that
  starts at the same place, and names from the names file keep winning over a
  release.
- A file that cannot be written completely leaves the old one as it was, the
  track files of an export too.
- An export can no longer replace the file of the side it is cut from.
- Temporary files left behind by an export that was killed are removed by a later
  export into the same folder, once they are a day old.
- A program chosen as ffmpeg is taken only if it is ffmpeg, and a choice that
  cannot be remembered says so.
- An export into a folder you chose that has since gone says so, instead of
  making the folder again.
- In a very narrow or zoomed window the times no longer run into Undo, and the
  unsaved list in the footer no longer runs into the view controls.
- A panel, list or dialog that does not fit shows its scrollbar, so that you see
  there is more below.
- A double-click on a half-hidden track row stays on that track, and a window made
  lower keeps the selected track in view.
- A drag still held while another side opens no longer changes the new side.
- Track names that start with a number or a dash, end with a comma or are empty
  come back from the names file as typed, also from the command line.
- A cut can be moved earlier into the track before, by dragging or typing, also a
  hand-added one and with Gapless pauses. Before, it could only be moved later
  there.
- A joined track no longer takes in the pause behind it: it ends where the later
  of the two tracks ended. Times set by hand on the tracks after it stay.
- Splitting a track keeps an end you set by hand: the later part has it.
- A typed time that changes nothing is no step to undo.
- A start flag dragged far to the left and back leaves the pause as it was and
  no step to undo.
- A title you are typing when a release arrives comes back with Undo.
- "Artist - Album" or a fault time typed just before you switch panels is kept.
- A loaded release no longer titles and tags the next side by itself. It follows
  to a file in the same folder whose name differs only in the side ("Side A",
  "Side B"), as one step you can undo. For any other file it stays unused, and
  Titles says "Release not used yet", until you choose the side.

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

[Unreleased]: https://github.com/marcus-at-localhost/vinyl-slicer/compare/v0.7.0...HEAD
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

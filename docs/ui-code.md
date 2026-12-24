# Vinyl Slicer: the code behind the window

How the window is built, how mouse and edits behave, and how to take check pictures of
it. What the window shows and why is in [DESIGN.md](DESIGN.md), which wins where the two
differ. The person's view of it is the [README](../README.md).

Contents: [Code structure](#code-structure), [Shared controls](#shared-controls-srcuiwidgetsrs),
[Drawing](#drawing), [Icons and fonts](#icons-and-fonts), [Mouse, keys and edits](#mouse-keys-and-edits),
[Panels and dialogs](#panels-and-dialogs), [Export](#export), [Saving and leaving a side](#saving-and-leaving-a-side),
[Check screenshots](#check-screenshots).

## Code structure

- `src/ui/theme.rs` (semantic colours, type scale, spacing, metrics, fonts, the egui
  style), `src/ui/icons.rs` (icon code points), `src/ui/widgets.rs` (shared controls)
  are presentation only.
- `src/app.rs` holds the state and operations (loading, detection, boundaries, Discogs,
  export) and puts the frame together. `src/app/frame.rs` draws the top bar, strip,
  panel, footer, empty start, dialogs, toast and problem bar; `src/app/split.rs` the
  Split panel; `src/app/save.rs` Save, the unsaved state and leaving a side,
  `src/app/dialogs.rs` the dialogs; `src/app/table.rs` the track table;
  `src/app/wave.rs` the waveform workspace; `src/app/updates.rs` the update check, its part of Settings and links;
  `src/app/repairs.rs` the Repair panel, listening and the fault list file.
- `src/faults.rs` holds the fault regions, the skip search, the list format and the
  rendering with parts left out (shared by export and tests); `src/player.rs` jumps over
  the same removals with the same crossfade and can loop a range.
- `src/update.rs` asks GitHub for the releases (ETag cache, settings, version
  comparison) and knows nothing about the window.
- `src/app/titles.rs` the Titles panel, `src/app/info.rs` File info, `src/app/ui_tests.rs` the
  tests that work the window as a person does.
- `src/prefs.rs` knows the settings folder and remembers the view in `window.txt`.
- `src/history.rs` keeps the states of the cut list for Undo / Redo; it is generic
  and tested on its own, `SlicerApp` saves a `Doc` (cut list, titles, detection
  settings) in it and records a step after every edit.
- Decoding, detection, playback, tagging and export stay in their own modules and are
  not changed by presentation work.

## Shared controls (`src/ui/widgets.rs`)

- Actions: `button` / `button_wide` (primary, secondary or quiet), `icon_button`,
  `icon_toggle`, `dot_button`, `strip_button`, `save_button`, `tile`, `segmented` (one
  choice out of a few).
- Values: `slider` (`SliderSpec`), `checkbox`, `field_row`, `value_row`, `progress`,
  `problem`.
- Frame: `side_name`, `time_display`, `footer_text`, `footer_value`, `meter`,
  `clip_light`, `mix_slider`, `modal`.
- Structure: `panel_header`, `section`, `fold`.
- Table (the fault list uses `table_row` and `cell_text` too): `toolbar`, `table_head`, `table_row`, `cell_text`, `cell_field`, `cell_time`,
  `check_mark`. A cell field is as high as its cell and has the same inner room with and
  without its frame, so that nothing moves when it is hovered or edited.
- Messages: `note` (wrapped), `problem`, `problem_bar`, `toast`.
- Fields: `committed_field` applies its text only on Enter or when the field is left;
  Escape cancels. `cell_time` does the same in the table.

## Drawing

- Colors, type scale and metrics are listed in [DESIGN.md](DESIGN.md), section 4, and
  live in `src/ui/theme.rs`. A new raw color, font size or one-off button style belongs
  there, with a reason.
- The picture (`src/app/wave.rs`): every line over it has a `CANVAS` outline
  (`outlined_line`, `outlined_path`), every text a `CANVAS` backing (`Tag`, painted
  last). The part outside all tracks is dimmed; the selected track is tinted and
  framed (`selection_frame`), the others stay as they are. The level curve (solid),
  threshold (dashed) and groove noise (dotted) show only while Split is open and its
  checkbox is on (`SlicerApp::show_level`).
- The spectrum picture is made by `spectro_image` and kept with the egui context
  (`SpectroPicture`): it is made again only for another side, view or size. The opacity is
  a tint of the kept picture. Anything new the picture depends on belongs into that check.
  `time_per_frame` in `ui_tests.rs` measures a frame of a 25 minute side (ignored; run it
  in a release build).
- Status colours always come with a symbol or a text, never alone.
- A fault (skip) is a second kind of region, never a cut: a `[` bracket at its start
  and a `]` bracket at its end over the whole lane height, in `TEXT`. A part left out is
  also hatched, so the state is shown by pattern, not by color alone; the selected
  fault is tinted and framed like a track. Its number sits at the bottom of the region;
  the selected fault and a hovered or dragged bracket show their time to the millisecond
  (the end one row lower than the start). The overview shows faults as marks along its bottom.
- A track start is a pennant pointing right, a track end a pennant pointing left, each
  with the track number: they differ by direction. The selected track's flags (when
  the track is wide enough for both) and the hovered flag also show their time, but not
  one that would be cut off at the edge. On a narrow track the end flag loses its
  number first, then the start flag; the selected track keeps them. A start moved by
  dragging or typing counts as set by hand (`Cut::manual`), and its tooltip says so.
- Times and numbers use the faces of the text, whose digits are tabular. Text is never
  shrunk to make it fit; a narrow column drops secondary detail.

## Icons and fonts

- One bundled family: Phosphor Regular (`@phosphor-icons/web` 2.1.2, MIT license, see
  `assets/PHOSPHOR-LICENSE.txt`). A subset with the used icons is
  `assets/phosphor-subset.ttf`; `theme::apply` installs it as a fallback face, so an icon
  is plain text in the same string as its label, and as a family of its own for icons
  drawn alone (`theme::icon(size)`).
- `src/ui/icons.rs` lists the code points. To add an icon: take its code point from the
  package's `style.css`, add a constant and rebuild the subset with
  `assets/subset-fonts.py`, which also builds the two Inter faces.
- Important actions show the icon plus a visible label (`icons::label`). Icon-only
  controls have a tooltip and an accessible name (`widgets::icon_button`). No emoji,
  platform-dependent Unicode glyphs or network downloads.

## Mouse, keys and edits

- The README lists the shortcuts and the tooltip of a button names its own: Space, Home,
  M, Delete, Up / Down, Esc, Ctrl+Z (undo) and Ctrl+Y / Ctrl+Shift+Z (redo). With a
  fault selected, Delete removes that fault's mark. `SlicerApp::keys` (`app.rs`) takes
  them before anything is drawn:
  - **Space** has one rule: it plays or pauses once, whatever has the focus (button,
    checkbox, tile, segment, slider, closed drop-down), in a menu and in a dialog too.
    Only a text field or a slider's value field being typed in gets it as text. What
    has the focus is pressed with **Enter**, checkboxes in dialogs included.
  - While a field is typed in, every key is the field's (Ctrl+Z undoes the text). With
    a menu, a drop-down or a dialog, only Space and Esc are shortcuts. Up / Down move
    between tracks only while no control has the focus.
  - Held down, only the arrows and Ctrl+Z / Ctrl+Y go on; Space, Enter, Home, M,
    Delete and Esc act once.
  - A shortcut takes exactly its modifiers: with an extra Alt, Ctrl or Shift it is
    another key. While something is dragged, Ctrl+Z, Ctrl+Y, Delete and M do nothing.
    A running drag is the exception for Esc: it is canceled with any modifier.
  - Enter or Esc in a slider's value field gives the focus to its slider.
  - Only text entry counts as a field being typed in (Save and the close question wait
    for it). A button or the waveform keeps the focus through Esc, and after Enter in a
    field the next Tab goes on from that field.
  - **Left / Right** seek only while the waveform has the focus: 1 s, with Shift 0.1 s,
    held keys repeating, kept within the side. A seek is a click on the free waveform
    (`seek_to`: track selected, fault selection cleared, playback goes on from there, no
    undo step) and the view follows the playhead out of it, which is how to pan.
  - **Esc** closes one thing per press: a running drag (flag, line, bracket, view,
    overview bar, slider), else the topmost of menu, dialog, fault selection, panel. In a field it
    first ends typing and applies nothing. In a question it means Cancel, in
    `Cancel the export?` Keep exporting.
- Tab order is the reading order: top bar, waveform, table, panel, tool strip, footer.
  The waveform is one stop (`wave_stop`, a slider for screen readers) apart from what
  takes the pointer, so a click shows no focus ring; with the focus there the other keys
  act as with nothing focused. Flags and brackets have the time fields, "Split at
  playhead" and "Mark at playhead"; the overview takes no focus. `draw` builds the regions in that order into
  rectangles it computes first, and a panel with a pinned action draws the body before
  it. The focus ring (`widgets::ring`) is on every focusable control, and a control
  that gets the focus scrolls into view. A control that disappears leaves the focus to
  the next Tab; a dialog returns it to its opener.
- Every control has an accessible name that starts with its visible label and a click
  target of at least 24 by 24. The waveform says the playhead and the selected track.
- Every change to the cut list is one step of the edit history (`src/history.rs`):
  a drag of a flag records its step when the drag ends (putting it back is no step; a
  pause that a start was dragged past is where it was again),
  a typed time, a split, a join, a title, a new detection and titles from Discogs or
  the names file record at once. One slider gesture is one step, also while hand-set
  cuts keep it from splitting again: every change is coalesced under the slider's name
  and the next gesture (`Slid::began`) or the end of this one seals the step
  (`History::seal`). A gesture that ends where it began leaves no step. Reset and Pauses are
  steps. Undo / redo also restores the detection settings of that state, so nothing
  detects again on its own afterwards. Esc during a drag puts the flag back.
  A toast says "Undone: …" / "Redone: …" with the step's name.
- Flags are grabbed over all they show and at least 62 px, boundary lines 6 px to
  each side. Where two overlap, what is seen under the pointer comes first, then the
  one on top (selected, then hovered). A double-click on a flag does not split. A dragged
  cut or bracket is the one under the press and moves as far as the pointer does.
  A start, dragged or typed, may go into the track before until 0.2 s of that track are
  left (`limit_start`); its end gives way (`slices`), a hand-set one too, and comes back
  when the start does. A cut keeps the pause found before it (`Cut::pause`, none for a
  hand-set cut); where the pause begins is derived from it and the cut, so a start moved
  before its pause and back has the pause again. Fault brackets are grabbed inside the lane within 7 px and win over a track
  line there; Shift+drag in the lane marks a new fault (crosshair cursor, its length shown
  while dragging). A click on a fault selects it, opens Repair and puts the playhead 5 s
  before it; a click elsewhere clears the fault selection, Esc too. A click on a flag or
  in a track selects the track, a double-click splits it, a right-click on a start joins
  it with the one before, the wheel zooms at the pointer (sideways: scrolls), a drag on
  the picture pans. `ui_tests.rs` covers each through the window.
- Faults belong to the edit history like the cut list: found, marked, moved (one step
  per drag), typed, left out / kept, deleted and loaded are steps; a crossfade drag is one.
- Listening to a fault: the tile "Recorded" plays it as recorded (5 s before to 2 s
  after); "Repaired" loops 4 s before to 4 s after with it left out, follows the brackets
  while they move and stops on a second click. The tile of what plays is marked; another
  start, stop or jump ends it (`Player::run`). Playback leaves the parts marked for
  removal out unless Bypass is on; Bypass is for listening only and no export reads it.
- A search for skips can be canceled, and a side that arrives cancels it; its late result
  is never read. A fault list that cannot be loaded or saved is a problem, also in Repair.
  A loaded list is made to fit the side (`faults::fit`: in order, inside the side, no
  overlaps, the same audio left out), and a problem says how many faults had no place.
- Loading, Discogs and export show their progress next to the operation (the start
  screen, the Titles panel, the top bar). Unavailable actions are disabled with a reason in their tooltip.
- A result is a toast. A problem stays in the problem bar until it is solved,
  dismissed or replaced; what solves it is set by `frame::About`. Its fix line says
  what to do, the tooltip holds what the system said. Another side that opens ends the
  problems about opening, a typed time and a repeat that did not fit; the last one also
  ends when that fault changes. Replacing files is confirmed (see "Saving and leaving").
- The output meter reads while playing and falls to rest; nothing is redrawn after
  that. The clip light stays until clicked or another side opens.
- The Discogs token is stored in the Windows user environment, never in a project
  file; its field is masked and the stored one is never shown. Screenshots use the synthetic demo side only.
- Network work (Discogs, the update check) runs on a background thread and wakes the
  window when it is done; the window never waits for it. The automatic update check
  stays silent when it fails (it tries again an hour later); a check started with
  the button shows its error in Settings. `--screenshot` never goes on the network and
  reads no Discogs token.
- Links open in the standard browser through `SlicerApp::open_link`, only for http and
  https addresses.
- Minimum window 960 x 600, normal 1440 x 900, enlarged UI zoom: in the top bar the
  side name gives way (and where that is not enough, the length goes below the
  playhead), the footer drops the format and narrows the meter and the slider, the panel scrolls, and the track table narrows its columns, the title first.
  A name is never cut down to `…`: the side name shows at least 8 characters or is
  left out (its place keeps the tooltip), and a table cell too narrow for one
  character stays empty. A footer list of unsaved parts that does not fit becomes
  `Unsaved`, with the list as tooltip. A dialog scrolls its body and keeps its buttons.
  Whatever overflows shows its thin scrollbar all the time; in a dialog the bar stands
  beside the body. `problem_bar` takes buttons for what solves the problem; `Problem::needs_ffmpeg` holds the side that needs it, shows the two buttons for ffmpeg, and opens that side after a choice. In the problem bar each of the two lines takes two lines at most (the second only one
  in a window under 502 high), with the whole text as tooltip.

## Panels and dialogs

- Split, Repair and Titles end in their main action (`SlicerApp::panel_with_action`): in a
  window under 900 high the content above scrolls and that last section stays at the bottom.
- **Split**: the sliders keep the units of `detect::Settings` and convert at the edge
  (Sensitivity 5 to 75 % is 0.05 to 0.75). Another side keeps
  them, but Track count starts at Auto (`set_loaded`). "Split again" is enabled only while hand-set
  cuts exist; its note says that it replaces them.
- **Titles**: a side that arrives stops a load; one that fails or is canceled does not.
  A loaded release stays; it follows
  to a file in the same folder whose name differs only in the side, if it has that side
  (one step, "Titles from side B"; a names file still wins). Otherwise it is unused: no
  side chosen, "Release not used yet", a `BAD` dot, and nothing of it in titles, cut lists,
  tags or export until a side is chosen. The chosen side is part of the history, so Undo
  keeps it and the titles in step. "Read from file" looks for the names file when the side
  opens and when the window comes back. "Your own tags" keeps its fold as `own-tags` in
  the window settings.
- **Track table**: the rows scroll under the title bar and the head, in a height of whole
  rows. Every selection, by click or key, in the table or the waveform, scrolls its row
  fully into view once (after a click on a row, once no second click can follow, so that a
  double-click stays on that row; a press that becomes a drag holds nothing, so a finger
  scrolls the table by its rows). A table that gets lower keeps the selected row in view
  if it was.
- Skips found, a release and a loading side stay in their slots while a flag, a bracket or
  a new fault is dragged (`SlicerApp::dragging`), the first two also while a side is
  loading (`results_wait`). A drag whose end the waveform did not see, because it was not
  drawn, ends in the next frame without a button down (`end_drag`).
- **Dialogs** (`app/dialogs.rs`, `widgets::modal`): Esc, a click outside or Cancel leaves;
  Tab stays in the dialog; the editing keys do nothing meanwhile. A dialog takes the focus
  (its first field, in a question the safe button: Cancel or Keep exporting) and gives it
  back to the control that opened it.
- **Export**: `Original` is chosen by the program for a lossy side; `own_format` keeps the
  person's choice meanwhile and brings it back with the next side.
- **Settings** stay open when another side arrives. The token, ffmpeg and "Check daily" are a draft (`SettingsDraft`) that only
  "Save settings" applies; a token that cannot be saved applies nothing, and a setting that
  cannot be written keeps the dialog open with a problem. Nothing typed stays in the token
  field (`widgets::forget_row`). "Check now", "Download", "Skip" and "Remind me" act at
  once. What the dialogs ask of the system goes through `dialogs::System`, so that tests
  touch nothing.

## Export

`SlicerApp::start_export` takes along everything the thread needs, so another side can be
opened meanwhile; the result then names its side (`Side A: exported, 5 FLAC files`). One
export runs at a time: `Exporting 2 of 5` and `Cancel export` stand in place of `Export…`
(a bar too from 1200 wide). Each track goes to a temporary name in the target folder and
is renamed when complete (`export::write_track`), so a file to be replaced stays whole
until then; cancel is checked between and within tracks and stops ffmpeg. A chosen folder
that has gone, one that cannot be written and a track that would replace the side are
problems before the first track. Closing the window asks `Cancel the export?` first, then
about unsaved changes, and the window closes once the thread has stopped; an export that
ends while the question is open lets the close go on. An export that fails calls the close
off, also after `Cancel export`, so that the problem is seen. Its problem
(`About::ExportRun`) survives another side, naming its own, and steps back only for as long
as a later problem is shown; dismissing it or a successful export ends it.

Each track's temporary file is removed however the writing ends. An export from the window
also removes temporary files of killed runs from the target folder: exact names only
(`vinyl-slicer-PID-N.tmp[.ext]`), not of this process, and not written for a day.

## Saving and leaving a side

`app/save.rs`. The button is blue while `unsaved` is not empty or `on_disk` is `Missing`: no chosen cut list is there, or a file is not and the others hold the same. As soon as one file differs it stays gray, also when another type was just chosen. `compare_files` sets `on_disk` when a side opens and when the file types change; it compares the files with `saved`, never with later edits. **Save** writes the chosen cut lists, the titles file (always) and the
fault list (when chosen, and there are marks or the list held some). The arrow opens the
menu `CUE sheet`, `RX marker list`, `LosslessCut project`, `Fault list`; the choice lasts
while the program runs. With nothing chosen Save is off. Each file is written to a
temporary name and renamed over the old one; through a symbolic link it goes into the file
linked to. Several failures read `4 files not saved`, with the paths in the cause.

The titles file is plain, one title per line. Where a line would be read back differently
the lines are numbered, and where that is not enough (empty title, spaces at an end, a
last comma) they stand below `# Vinyl Slicer: exact titles` and are taken as they are.
A line break inside a title cannot be kept: the title stays unsaved, with a problem.

**Unsaved** is what differs from the side as it was opened (after a release followed to
it and a names file was read), or as far as it was written since. Undo history plays no
part; times are compared to half a sample. The tracks count as saved when every chosen
list and the titles file were written and at least one list was chosen, "Artist - Album"
only with a CUE sheet, faults only with the fault list. A CUE sheet holds every end but the
last track's: saved alone, a changed last end stays unsaved (`Last track's end not saved`).

**Replacing** needs no question when the file holds exactly what is about to be written,
or what this window wrote for this side, or the fault list read beside it or a names file
read, each only if writing what was read gives the same content (a names file may hold
fewer names than there are tracks); and only while the file is unchanged on disk. Only a
file that is not there needs no look. Everything else is asked about, before anything is
written.

**Leaving** (another side by Open, drop or command line, the demo side, closing the
window) asks while something is unsaved; the demo side never does. A search for
skips and a loading release end when the other side arrives; a running export goes on (closing the window asks about it). Save
from that question goes on only if everything is saved afterwards, else the side stays
with a problem that says which type to turn on. A file dropped while a question is open is
ignored (toast). A field still being typed in applies first. A close request is also caught
while the window is minimized (`eframe::App::logic`), and restores the window.

A side that finishes loading while such a question is open (or a save is due, or a drag is
held) waits for the answer. Cancel, or a save that does not get everything, drops it: the side with the
changes stays.

**A new split** keeps a title typed by hand with the track that starts at the same place
(within 1 s), else under its number if neither a release nor a names file names that
track. A names file keeps winning over the release unless a release was loaded after it.
Every step of one slider drag starts from the titles before the drag, unless something else
changed titles or starts in between; nothing of a drag is used after it ends.
"Artist - Album" stays as typed.

## Check screenshots

A change to detection (`src/detect.rs`) also runs the regression check on the reference
sides ([README](../README.md#detection-regression-check)).

`vinyl-slicer --screenshot FILE.png` opens the window without taking focus, draws the
demo side with track 3 selected and saves the picture (1440 x 900). The states
`titles`, `tags`, `info`, `export-dialog`, `settings` and `unsaved` show it as a
filled-in case for the README: a made-up release and file name, which is never read
or written. The pointer is
ignored, so that no tooltip is in the picture, and the toast about the loaded side is
left out. For design review
these environment variables select other states, without which nothing changes:

- `VINYL_SLICER_SHOT_SIZE=960x600` (minimum window)
- `VINYL_SLICER_SHOT_ZOOM=1.5` (enlarged UI zoom; 0.5-3)
- `VINYL_SLICER_SHOT_MIX=0.5` (the Wave to Spectrum slider, 0 to 1; anything else is
  ignored, nothing is saved)
- `VINYL_SLICER_SHOT_STATE` (comma separated): `empty`, `loading`, `error`, `none`
  (no selection), `gap` (timeline zoomed onto the longest pause, playhead in the
  gap, the track after it selected), `detection` (Split panel; level curve and
  blended spectrogram, which is the standard view; it wins over the panels of
  `titles`, `release`, `count`, `tags`, `info` and `faults`; `skip` and `thump` still show Repair), `fade` (the fade-out of track 4, no panel), `export` (Export dialog of the
  plain demo side), `export-dialog` (the same filled in),
  `original` (Export as Original with a fault left out), `exporting` (progress in the
  top bar), `closing` (the question on closing during an export), `settings`,
  `changed` (the demo
  side as if it had a file, with a cut and a fault not saved), `unsaved` and `replace` (the
  same with one of the two questions), `menu` (the Save menu), `history` (a start flag moved and undone again: Undo and Redo enabled; the
  "Undone: …" toast is in the picture only if it is taken within its 3.5 s),
  `focus` (title field of the selected row focused; egui paints keyboard focus only in a window that has
  the system focus, which a check window never has, so this state pretends it has),
  `skip` / `thump` (the demo side with a skip and a needle knock put in, found by
  Find skips and shown in the waveform close-up),
  `faults` (a skip left out and selected, a part only marked; the Repair panel with
  the selected fault),
  `titles` (the Titles panel with the release as just loaded: `Unsaved: titles`), `release` (a made-up release, side A as long as the demo
  side), `count` (the same with one track more), `tags` (the fold "Your own tags"
  open), `info` (the File info panel),
  `update` (a made-up newer version: the dot on Settings and the Settings dialog; no
  network).

After a UI change, look at the changed screen with the demo side: normal, 960 x 600, zoom
1.5 and the state in question. A picture that is not blank is not enough; say what was not
looked at.

### README pictures

All in `docs/`, under 400 KB each, cut to what their text explains. Sizes are the window
size; 1440 x 900 where none is given.

| Picture | State | Cut (width x height + left + top) |
| --- | --- | --- |
| `window.png` | `detection,titles` | whole window |
| `wave-spectrum.png` | `fade`, mix 0, 0.5 and 1, at 960 x 600 | 370 x 280 + 420 + 96 of each; a 40 high label band on top (`Wave`, `Both`, `Spectrum`) and 8 wide dividers give 1126 x 320 |
| `editor-gap.png` | `gap` | 1113 x 524 + 0 + 96 |
| `repair.png` | `faults`, at 1100 x 900 | 1100 x 576 + 0 + 44 |
| `skip-check.png`, `thump-check.png` | `skip`, `thump` | 1113 x 524 + 0 + 96 |
| `titles.png` | `titles`, at 960 x 900 | table (632 x 244 + 0 + 620) left of the panel (280 x 488 + 632 + 44), 16 apart on a 928 x 488 canvas |
| `export.png` | `export-dialog` | 392 x 359 + 524 + 271 |

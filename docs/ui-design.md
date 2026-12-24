# Vinyl Slicer UI design contract

The design rules are now in [DESIGN.md](DESIGN.md), which wins where the two differ.
This file describes the window up to 0.7.0 until the new design is built.

Status: implemented on 2026-12-07. The workstation layout is the live interface, built
from the shared components in `src/ui/` (theme, icons, widgets). New features reuse them
and follow the review checklist at the end. `design/vinyl-slicer-ui.html` in the
project workspace was only an information-layout sketch and is not the visual target.

## Product and task

Vinyl Slicer is a desktop audio tool. The main task is to open a side, check and adjust
its track boundaries, add names or metadata, and save cut lists or export tracks.
Preserve the CLI as an independent, supported way to use the same engine.

## Information hierarchy

- The waveform and track list are the main workspace. One selection is shared by the
  waveform and the track table; selecting in one shows the track in the other (the table
  scrolls, the waveform view follows).
- The frame, the track table and the four panels are built (see DESIGN.md, "Layout").
  The Export and Settings dialogs are built too.
- Saving cut lists (CUE, RX and LosslessCut) and exporting audio files are different
  operations: **Save** writes beside the side, **Export…** opens its dialog.

## Layout

- **Top bar** (44): `Open…` and the name of the side (cut with `…`, full in the tooltip),
  the transport in the middle of the window while there is room (music start, play or
  pause, position / length), then Undo, Redo, `Export…`, Settings and `Save` with its
  arrow. The name is the only thing that gives way. A newer version is a dot on
  Settings, and its name says so.
- **Strip** (48, right): Split, Repair, Titles, and File info at the bottom. A click
  opens the tool's panel, a second one closes it. The open tool, like an
  icon toggle that is on, has a `FOCUS` edge. A dot is `BAD` when cuts are missing
  and `FOCUS` when the tool changed something; the name says it in words.
- **Panel** (280): Split holds the detection settings and the "Level and threshold"
  checkbox; Repair the fault list and the selected fault; Titles the names and the
  Discogs release; File info facts about the side. It shows once a side is open.
  Split, Repair and Titles end in their main action
  (`SlicerApp::panel_with_action`): in a window under 900 high the content above
  scrolls and that last section stays at the bottom.
- **Split** (`src/app/split.rs`): header with Reset; Track count, Sensitivity, Shortest
  pause and Shortest track, with "N of M pauses found" when the count asked for was not
  reached; Pauses (Leave out, Keep) with Pre-roll and Post-roll; "Level and threshold";
  "Split again", enabled while hand-set cuts exist (its note says that it replaces
  them). The sliders keep the units of `detect::Settings` and convert at the
  edge (Sensitivity 5 to 75 % is 0.05 to 0.75).
- **Repair** (`src/app/repairs.rs`): header with Bypass and "Load fault list…"; the list
  (number, kind, start, scissors when left out, length; five rows, three under 900, then
  it scrolls and a selection scrolls its row into view); for the selected fault Start,
  End, Plays and Match or Above music, the off-turn problem with "Fit to N turns", the
  tiles Recorded, Repaired and Close-up, Leave out, Crossfade and Remove mark; above the
  list, the problem of a fault list that was not loaded or saved; last
  "Mark at playhead" and "Find skips", which shows its progress with Cancel in place.
- **Titles** (`src/app/titles.rs`): header with "Remove release" (a trash can; also stops a load;
  titles and album stay); "Artist - Album" and "Read from file" (its tooltip names
  `<name>-tracks.txt`, or says that there is none); "Discogs" with the Release field
  (Enter loads), the release on two lines, "Side in file" (segments up to four sides,
  choices counting "All", else a drop-down), "Release lists N tracks,
  found M" with "Split into N", which replaces hand-set cuts and says so first; the fold
  "Your own tags" (`own-tags` in the window settings; its fields rest without a release
  or with "Discogs tags and names" off); last "Load release", or
  "Loading release" with Cancel. A release that cannot be loaded is a problem in the
  problem bar. Opening another side stops a load at once. A loaded release stays; it
  follows to a file in the same folder whose name differs only in the side, if it has
  that side (one step, "Titles from side B"; a names file still wins). Otherwise it is
  unused: no side chosen, "Release not used yet", `Titles, release not used` with a
  `BAD` dot, and nothing of it in titles, cut lists, tags or export until a side is
  chosen. The chosen side is part of the history, so Undo keeps it and the titles in
  step. "Read from file" looks for the names file when the side opens and when the
  window comes back.
- **File info** (`src/app/info.rs`): Side (the whole name in the tooltip), Format, Folder (name; path in the tooltip), Titles
  from (Discogs, Names file, Typed by hand, Not named); "Levels" with Groove noise,
  Music and Threshold.
- **Workspace**: overview of the whole side with the visible range, time ruler, flag
  strip and waveform lane; the track table below, 244 high (180 in a window under
  760, two rows under 500, where the overview is 24 high and the margins around it
  are small). Track titles are in the table only. A drag still held when another side
  opens is dropped.
- **Track table** (`src/app/table.rs`): a title bar with Play track, Play transition,
  Show track, Split at playhead and Join with previous, all for the selected track; then
  column names and one row per track (number, title, start, end, length, check). The
  rows scroll under the other two, in a height of whole rows; every selection, by
  click or key, in the table or the waveform, scrolls its row fully into view once
  (after a click on a row, once no second click can follow, so that a double-click stays
  on that row). A table that gets lower keeps the selected row in view if it was. Only an unclear start is marked, `Check start` (a click shows
  the transition); a start set by hand says `Set by hand` in its tooltip. In a waveform
  area under 800 the columns narrow and the mark is its icon.
- **Footer** (36): format (not in a window under 1200), output meter and clip light;
  in the middle the save state (`No changes`, `Unsaved: tracks, faults`, `Saved`); the
  Wave to Spectrum slider (clicking a
  word jumps to that end, double-click = middle), zoom out, the factor, zoom in and
  Fit side.
- **Problem bar**: under the top bar, only while there is a problem.
- **Empty start**: "Drop a vinyl side here", "Open side…", "Try demo side". While a
  side opens: "Opening side" and Cancel, which drops the result.
- **Dialogs** (`app/dialogs.rs`, `widgets::modal`): Export, Settings, and the questions
  `Replace 2 files?` (Replace, Cancel), `Save changes to this side?` (Save, Don't save,
  Cancel) and `Cancel the export?` (Cancel export, Keep exporting). Esc, a click outside
  or Cancel leaves; Tab stays in the dialog; the editing keys do nothing meanwhile.
  A dialog takes the focus (its first field, in a question the safe button: Cancel or
  Keep exporting) and gives it back to the control that opened it.
- **Export** dialog: Format (FLAC, WAV, Original; Original is off without ffmpeg or a
  file, with the reason), Folder (name; path in the tooltip) with "Change…", "Fade
  cuts, 10 ms", "Leave out faults", "Discogs tags and names", "Album folder" (each off
  with its reason where it cannot apply), one note (Original with faults left out, or a
  lossy source), then `Export`. The choices last while the program runs.
- **Settings** dialog: Discogs token (masked; the stored one is never shown) with
  "Remove token" or "Get a token", ffmpeg with "Choose…", and Updates. The token,
  ffmpeg and "Check daily" are a draft (`SettingsDraft`) that only "Save settings"
  applies; a token that cannot be saved applies nothing, and a setting that cannot be
  written keeps the dialog open with a problem. Nothing typed stays in the token field
  (`widgets::forget_row`). "Check now", "Download", "Skip" and "Remind me" act at once. What the
  dialogs ask of the system goes through `dialogs::System`, so that tests touch nothing.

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

`app/save.rs`. **Save** writes the chosen cut lists, the titles file (always) and the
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
window) asks while something is unsaved; the demo side never does. It cancels a search for
skips and a loading release; a running export goes on (closing the window asks about it). Save
from that question goes on only if everything is saved afterwards, else the side stays
with a problem that says which type to turn on. A file dropped while a question is open is
ignored (toast). A field still being typed in applies first. A close request is also caught
while the window is minimized (`eframe::App::logic`), and restores the window.

A side that finishes loading while such a question is open (or a save is due) waits for
the answer. Cancel, or a save that does not get everything, drops it: the side with the
changes stays.

**A new split** keeps a title typed by hand with the track that starts at the same place
(within 1 s), else under its number if neither a release nor a names file names that
track. A names file keeps winning over the release unless a release was loaded after it.
Every step of one slider drag starts from the titles before the drag, unless something else
changed titles or starts in between; nothing of a drag is used after it ends.
"Artist - Album" stays as typed.

## Visual system

- One dark theme; the color roles, type scale and metrics are listed in
  [DESIGN.md](DESIGN.md), section 4, and live in `src/ui/theme.rs`. Waveform, level
  curve, flags, faults and playhead are neutral; the selection is `ACCENT` (tint) and
  `FOCUS` (frame, flags, brackets).
- The picture (`src/app/wave.rs`): every line over it has a `CANVAS` outline
  (`outlined_line`, `outlined_path`), every text a `CANVAS` backing (`Tag`, painted
  last). The part outside all tracks is dimmed; the selected track is tinted and
  framed (`selection_frame`), the others stay as they are. The level curve (solid),
  threshold (dashed) and groove noise (dotted) show only while Split is open and its
  checkbox is on (`SlicerApp::show_level`).
- Status colours always come with a symbol and a text (`widgets::Tone` + `status` /
  `note`), never with colour alone. `Tone::Update` (accent and the download symbol)
  marks a newer version of the program.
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
- Type scale (`theme::title` / `heading` / `body` / `small`): Inter, 15 and 13 SemiBold,
  13 and 12 Regular; times and numbers use the same faces, whose digits are tabular.
  Text is never shrunk to make it fit; a narrow column drops secondary detail.
- Spacing scale (`theme::space`): 4, 8, 12, 16, 24, 32. Control height 28 px, table rows
  28 px (`theme::metric`); labels in the panels use an 88 px label column.
- New raw colors, font sizes or one-off button styles need a design reason and an
  entry in `theme.rs`.

## Icons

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

## Shared controls (`src/ui/widgets.rs`)

- Actions: `button` / `button_wide` (primary, secondary or quiet), `icon_button`,
  `icon_toggle`, `dot_button`, `strip_button`, `save_button`, `tile`, `segmented` (one
  choice out of a few).
- Values: `slider` (`SliderSpec`), `checkbox`, `field_row`, `value_row`, `progress`,
  `problem`.
- Frame: `side_name`, `time_display`, `footer_text`, `footer_value`, `meter`,
  `clip_light`, `mix_slider`, `modal`, `dialog`.
- Structure: `panel_header`, `section`; `subheading` and `property` (label
  column + control) belong to the sections not rebuilt yet.
- Table (the fault list uses `table_row` and `cell_text` too): `toolbar`, `table_head`, `table_row`, `cell_text`, `cell_field`, `cell_time`,
  `check_mark`. A cell field is as high as its cell and has the same inner room with and
  without its frame, so that nothing moves when it is hovered or edited.
- Messages: `message` (symbol + text in a tone), `note` (wrapped), `busy`
  (spinner + text).
- Fields: `committed_field` applies its text only on Enter or when the field is left;
  Escape cancels. `cell_time` does the same in the table.

## Interaction rules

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
- A search for skips can be canceled and another side cancels it; its late result is
  never read. A fault list that cannot be loaded or saved is a problem, also in Repair.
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
  beside the body. In the problem bar each of the two lines takes two lines at most (the second only one
  in a window under 500 high), with the whole text as tooltip.

## Implementation boundary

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
- `src/history.rs` keeps the states of the cut list for Undo / Redo; it is generic
  and tested on its own, `SlicerApp` saves a `Doc` (cut list, titles, detection
  settings) in it and records a step after every edit.
- Decoding, detection, playback, tagging and export stay in their own modules and are
  not changed by presentation work.

## Review screenshots

`vinyl-slicer --screenshot FILE.png` opens the window without taking focus, draws the
demo side with track 3 selected and saves the picture (1440 x 900). The states
`titles`, `tags`, `info`, `export-dialog`, `settings` and `unsaved` show it as a
filled-in case for the README: a made-up release and file name, which is never read
or written. For design review
these environment variables select other states, without which nothing changes:

- `VINYL_SLICER_SHOT_SIZE=960x600` (minimum window)
- `VINYL_SLICER_SHOT_ZOOM=1.5` (enlarged UI zoom; 0.5-3)
- `VINYL_SLICER_SHOT_MIX=0.5` (the Wave to Spectrum slider, 0 to 1; anything else is
  ignored, nothing is saved)
- `VINYL_SLICER_SHOT_STATE` (comma separated): `empty`, `loading`, `error`, `none`
  (no selection), `gap` (timeline zoomed onto the longest pause, playhead in the
  gap, the track after it selected), `detection` (Split panel; level curve and
  blended spectrogram, which is the standard view), `export` (Export dialog of the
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
  Find skips and shown in the waveform close-up; the pictures in the README's Skip
  repair section),
  `faults` (a skip left out and selected, a part only marked; the Repair panel with
  the selected fault),
  `titles` (the Titles panel with the release as just loaded: `Unsaved: titles`), `release` (a made-up release, side A as long as the demo
  side), `count` (the same with one track more), `tags` (the fold "Your own tags"
  open), `info` (the File info panel),
  `update` (a made-up newer version: the dot on Settings and the Settings dialog; no
  network).

## Adding a feature

1. State the user task, how often it occurs and where it belongs in the workflow
   (see DESIGN.md, "Panels"; explain any permanent new control of the top bar).
2. Reuse the shared components, icons and semantic styles; extend the shared system
   instead of styling the feature on its own.
3. Check the empty, loaded, selected, busy, error and disabled states the feature
   affects, its keyboard operation and the minimum window size.
4. Capture and look at the changed screen with the demo side (normal, 960 x 600,
   zoom 1.5, and the state in question). A nonblank screenshot alone is not enough;
   report anything not inspected.
5. Run the checks for the behaviour changed. UI-only changes need the tests and the
   build; a detection change also runs the reference audio regression in README.md.
6. If the design system changes, update this guide in the same change.

## Review checklist for a UI change

- [ ] One accent; no new raw colours outside `theme.rs`; status colours with symbol and text.
- [ ] Icons from the bundled Phosphor subset, with labels on important actions.
- [ ] Top bar, panel, table and footer at 1440 x 900, 960 x 600 and zoom 1.5 without
      clipping or shrunk text.
- [ ] Start and end flags differ by direction; the selected track is visibly selected in the
      waveform and the table.
- [ ] Keyboard focus visible; Enter / Escape / Tab / arrow keys behave in the fields.
- [ ] Empty, loading, error and busy states show an understandable message.
- [ ] Tests and debug build run; `docs/ui-design.md` updated when the system changed.

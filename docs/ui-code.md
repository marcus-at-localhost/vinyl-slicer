# Vinyl Slicer: the code behind the window

This file tells you how the code builds the window, how the mouse and edits work, and how
to make check pictures. [DESIGN.md](DESIGN.md) tells you what the window shows and why. If
the two files differ, obey DESIGN.md. The [README](../README.md) and the [user guide](guide.md) are for the user of the
program.

Contents: [Code structure](#code-structure), [Shared controls](#shared-controls-srcuiwidgetsrs),
[Drawing](#drawing), [Icons and fonts](#icons-and-fonts), [Mouse, keys and edits](#mouse-keys-and-edits),
[Panels and dialogs](#panels-and-dialogs), [Export](#export), [Saved cuts](#saved-cuts),
[Saving and leaving a recording](#saving-and-leaving-a-recording), [Check screenshots](#check-screenshots).

## Code structure

These files are presentation only:

- `src/ui/theme.rs`: semantic colors, type scale, spacing, metrics, fonts, the egui style
- `src/ui/icons.rs`: icon code points
- `src/ui/widgets.rs`: shared controls

`src/app.rs` holds the state and the operations (loading, detection, boundaries, Discogs,
export). It also puts the frame together. The other parts of the window are in `src/app/`:

- `frame.rs`: top bar, strip, panel, footer, empty start, dialogs, toast and problem bar
- `split.rs`: the Split panel
- `save.rs`: Save, the unsaved state and leaving a recording
- `cutbar.rs`: the bar for saved cuts
- `dialogs.rs`: the dialogs
- `table.rs`: the track table
- `wave.rs`: the waveform workspace
- `updates.rs`: the update check, its part of Settings, and links
- `repairs.rs`: the Repair panel, listening and the fault list file
- `titles.rs`: the Titles panel
- `info.rs`: File info
- `ui_tests.rs`: the tests that use the window as a person does

Other modules:

- `src/faults.rs` holds the fault regions, the skip search and the list format. It also
  renders the audio with parts left out. Export and tests share this code.
- `src/player.rs` jumps over the same removals with the same crossfade. It can loop a range.
- `src/update.rs` asks GitHub for the releases (ETag cache, settings, version comparison).
  It does not use the window.
- `src/saved.rs` reads the cut lists beside a recording and decides which list counts. It does not
  use the window. The window and the command line share it.
- `src/prefs.rs` knows the settings folder and remembers the view in `window.txt`.
- `src/licenses.rs` holds the license texts. `assets/collect-licenses.py` builds the part for
  the libraries. Run it after each change of `Cargo.lock`.
- `src/history.rs` keeps the states of the cut list for Undo and Redo. It is generic and has
  its own tests. `SlicerApp` saves a `Doc` (cut list, titles, detection settings) in it and
  records a step after each edit.
- Decoding, detection, playback, tagging and export stay in their own modules. Presentation
  work does not change them.

## Shared controls (`src/ui/widgets.rs`)

- Actions: `button` / `button_wide` (primary, secondary or quiet), `icon_button`,
  `icon_toggle`, `dot_button`, `strip_button`, `save_button`, `tile`, `segmented` (one
  choice from a small number).
- Values: `slider` (`SliderSpec`), `checkbox`, `field_row`, `value_row`, `progress`,
  `problem`.
- Bars: `problem_bar`, `notice_bar`.
- Frame: `side_name`, `time_display`, `footer_text`, `footer_value`, `meter`,
  `clip_light`, `mix_slider`, `modal`, `text_modal` (a long text to read).
- Structure: `panel_header`, `section`, `fold`.
- Table: `toolbar`, `table_head`, `table_row`, `cell_text`, `cell_field`, `cell_time`,
  `check_mark`. The fault list also uses `table_row` and `cell_text`. A cell field is as high
  as its cell. Its inner space is the same with and without its frame. Thus nothing moves
  when the user hovers over it or edits it.
- Messages: `note` (wrapped), `problem`, `problem_bar`, `toast`.
- Fields: `committed_field` applies its text only when the user presses Enter or leaves the
  field. Escape cancels. `cell_time` does the same in the table.

## Drawing

- [DESIGN.md](DESIGN.md), section 4, lists the colors, the type scale and the metrics. They
  are in `src/ui/theme.rs`. Put a new raw color, font size or special button style there, and
  give the reason.
- In the picture (`src/app/wave.rs`), each line has a `CANVAS` outline (`outlined_line`,
  `outlined_path`). Each text has a `CANVAS` backing (`Tag`, painted last).
- The part outside all tracks is dimmed. The selected track has a tint and a frame
  (`selection_frame`). The other tracks do not change.
- The level curve (solid), the threshold (dashed) and the groove noise (dotted) show only
  while Split is open and its checkbox is on (`SlicerApp::show_level`).
- `spectro_image` makes the spectrum picture. The egui context keeps it (`SpectroPicture`).
  The code makes it again only for a different recording, view or size. The opacity is a tint of
  the kept picture. If the picture depends on a new value, add that value to this check.
- `time_per_frame` in `ui_tests.rs` measures a frame of a 25 minute recording. The test is
  ignored by default. Run it in a release build.
- A status color always has a symbol or a text with it.
- A fault (skip) is a second type of region, never a cut:
  - It has a `[` bracket at its start and a `]` bracket at its end, in `TEXT`, over the full
    lane height.
  - A part that is left out also has hatching. Thus a pattern shows the state, not only a
    color.
  - The selected fault has a tint and a frame, as a track has.
  - Its number is at the bottom of the region.
  - The selected fault, and a hovered or dragged bracket, show their time in milliseconds.
    The time of the end is one row lower than the time of the start.
  - The overview shows faults as marks along its bottom.
- A track start is a pennant that points right. A track end is a pennant that points left.
  Each has the track number, and the direction shows the difference.
- The hovered flag shows its time. The flags of the selected track also show their time, if
  the track is wide enough for both. A flag does not show a time that the edge would cut off.
- On a narrow track, the end flag loses its number first, then the start flag. The selected
  track keeps its numbers.
- A start that the user drags or types counts as set by hand (`Cut::manual`). Its tooltip
  says so.
- Times and numbers use the same fonts as the text. The digits of these fonts are tabular. Do
  not make text smaller to make it fit. A narrow column leaves out secondary detail.

## Icons and fonts

- There is one bundled icon family: Phosphor Regular (`@phosphor-icons/web` 2.1.2, MIT
  license, see `assets/PHOSPHOR-LICENSE.txt`). `assets/phosphor-subset.ttf` is a subset with
  the icons that the program uses.
- `theme::apply` installs the subset as a fallback font. Thus an icon is plain text in the
  same string as its label. It also installs the subset as a separate family for icons without
  a label (`theme::icon(size)`).
- `src/ui/icons.rs` lists the code points. To add an icon:
  1. Get its code point from `style.css` in the package.
  2. Add a constant.
  3. Build the subset again with `assets/subset-fonts.py`. This script also builds the two
     Inter fonts.
- Important actions show the icon and a visible label (`icons::label`). Controls with only an
  icon have a tooltip and an accessible name (`widgets::icon_button`).
- Do not use emoji, Unicode glyphs that depend on the platform, or network downloads.

## Mouse, keys and edits

### Shortcuts

The user guide lists the shortcuts, and the tooltip of a button gives its own: Space, Home, M,
Delete, Up / Down, Esc, Ctrl+Z (undo) and Ctrl+Y / Ctrl+Shift+Z (redo). If a fault is
selected, Delete removes the mark of that fault. `SlicerApp::keys` (`app.rs`) reads the
shortcuts before the code draws anything.

- **Space** has one rule: it plays or pauses one time, and the focus does not matter (button,
  checkbox, tile, segment, slider, closed drop-down). This is also true in a menu and in a
  dialog. Only a text field, or the value field of a slider, gets Space as text while the user
  types in it.
- **Enter** presses the control that has the focus. This includes checkboxes in dialogs.
- While the user types in a field, the field gets every key. Ctrl+Z then undoes the text.
- With a menu, a drop-down or a dialog, only Space and Esc are shortcuts.
- Up / Down move between tracks only while no control has the focus.
- If the user holds a key down, only the arrows and Ctrl+Z / Ctrl+Y repeat. Space, Enter,
  Home, M, Delete and Esc act one time.
- A shortcut needs exactly its modifiers. With an additional Alt, Ctrl or Shift it is a
  different key. Esc during a drag is the exception: it cancels the drag with any modifier.
- During a drag, Ctrl+Z, Ctrl+Y, Delete and M do nothing.
- Enter or Esc in the value field of a slider gives the focus to that slider.
- Only text entry counts as typing in a field. Save and the close question wait for it. A
  button or the waveform keeps the focus after Esc. After Enter in a field, the next Tab
  continues from that field.
- **Left / Right** seek only while the waveform has the focus: 1 s, or 0.1 s with Shift. Held
  keys repeat, and the playhead stays in the recording. A seek is the same as a click on the free
  waveform (`seek_to`):
  - It selects the track and clears the fault selection.
  - Playback continues from there.
  - It makes no undo step.
  - The view follows a playhead that goes out of it. This is how to pan with the keyboard.
- **Esc** closes one thing for each press. The first is a drag (flag, line, bracket, view,
  overview bar, slider). Without a drag, it closes the top item of menu, dialog, fault
  selection, panel. In a field, Esc first ends the typing and applies nothing. In a question
  it means Cancel. In `Cancel the export?` it means Keep exporting.

### Focus and accessibility

- The Tab order is the reading order: top bar, waveform, table, panel, tool strip, footer.
- `draw` builds the regions in that order. It first calculates their rectangles. A panel with
  a pinned action draws the body before the action.
- The waveform is one stop (`wave_stop`, a slider for screen readers). This stop is separate
  from the part that gets the pointer, so a click shows no focus ring. While it has the focus,
  the other keys act as they do without a focus.
- The user moves flags and brackets by keyboard with the time fields, "Split at playhead" and
  "Mark at playhead". The overview gets no focus.
- Each control that can have the focus has the focus ring (`widgets::ring`). A control that
  gets the focus scrolls into view. If a control goes away, the next Tab gets the focus. A
  dialog returns the focus to the control that opened it.
- Each control has an accessible name that starts with its visible label. Its click target is
  at least 24 by 24. The waveform tells the playhead and the selected track.

### Edit history

- Each change to the cut list is one step of the edit history (`src/history.rs`).
- The drag of a flag records its step when the drag ends. If the user puts the flag back,
  there is no step. A pause that the start went past is then where it was before.
- These changes record a step immediately: a typed time, a split, a join, a title, a new
  detection, and titles from Discogs or from the names file. Reset and Pauses are also steps.
- One slider gesture is one step, also while hand-set cuts prevent a new split. The history
  combines all changes under the name of the slider. The next gesture (`Slid::began`) or the
  end of this one closes the step (`History::seal`). A gesture that ends where it started
  leaves no step.
- Undo and Redo also restore the detection settings of that state. Thus no detection starts
  automatically after them. A toast says "Undone: …" / "Redone: …" with the name of the step.
- Esc during a drag puts the flag back.
- Faults are in the edit history, as the cut list is. These actions are steps: find, mark,
  move (one step for each drag), type, leave out or keep, delete and load. The drag of a
  crossfade is one step.

### Flags, lines and brackets

- The user can grab a flag at each point that it shows, with a width of at least 62 px. The
  user can grab a boundary line within 6 px to each side.
- If two of them overlap, the one that is visible under the pointer has priority. Then the one
  on top has priority (selected, then hovered).
- A dragged cut or bracket is the one under the press. It moves as far as the pointer moves.
- A dragged or typed start can go into the track before it, until 0.2 s of that track remain
  (`limit_start`). The end of that track moves with it (`slices`), also an end set by hand. The
  end comes back when the start goes back.
- A cut keeps the pause before it (`Cut::pause`). The pause comes from detection or from the
  saved list. A cut that the user adds has none. The code calculates the start of the pause
  from this value and the cut. Thus a start that moves before its pause and back has the pause
  again.
- A split in a pause gives the new track the rest of the pause (`pause_end`). Its end is stored
  at the next start and follows that start. The next cut keeps its pause. Thus a join gives the
  track before the pause its old end again. "Pauses" can change in between.
- The code refuses a split that would leave a track under 0.2 s (`add_cut`).
- The user can grab a fault bracket in the lane within 7 px. There it has priority over a track
  line.
- Shift+drag in the lane marks a new fault. The cursor is a crosshair, and the length shows
  during the drag.
- A click on a fault selects it, opens Repair and puts the playhead 5 s before it. A click
  outside the fault clears the fault selection, and Esc does the same.
- A click on a flag or in a track selects the track. A double-click in a track splits it. A
  double-click on a flag does not split.
- A right-click on a start joins the track with the one before it.
- The wheel zooms at the pointer. A sideways wheel scrolls. A drag on the picture pans.
- `ui_tests.rs` tests each of these through the window.

### Listening to a fault

- The tile "Recorded" plays the fault as recorded, from 5 s before it to 2 s after it.
- The tile "Repaired" loops from 4 s before the fault to 4 s after it, without the fault. It
  follows the brackets while they move. A second click stops it.
- The tile that plays has a mark. A different start, stop or jump ends the mark
  (`Player::run`).
- Playback leaves out the parts marked for removal, unless Bypass is on. Bypass is for
  listening only, and no export reads it.
- The user can cancel a search for skips. A new recording also cancels it. The code never reads a
  late result.
- A fault list that the program cannot load or save is a problem. The problem also shows in
  Repair.
- `faults::fit` makes a loaded list fit the recording: in order, in the recording, no overlaps, the same
  audio left out. A problem says how many faults had no place.

### Messages, meter and network

- Loading, Discogs and export show their progress near the operation (the start screen, the
  Titles panel, the top bar). A disabled action gives the reason in its tooltip.
- A result is a toast.
- A problem stays in the problem bar until the user solves it, dismisses it or a new problem
  replaces it. `frame::About` sets what solves it. Its second line tells the user what to do.
  Its tooltip holds the message of the system.
- A new recording ends the problems about opening, about a typed time, and about a repeat that did
  not fit. The last of these also ends when that fault changes.
- The program asks before it replaces files (see
  [Saving and leaving a recording](#saving-and-leaving-a-recording)).
- The output meter reads during playback and then falls to rest. After that, the window does
  not draw again. The clip light stays until the user clicks it or opens a different recording.
- The Windows user environment stores the Discogs token. Never put it in a project file. Its
  field is masked and never shows the stored token. Screenshots use only the synthetic demo
  recording.
- Network work (Discogs, the update check) runs on a background thread. It wakes the window
  when it is complete, and the window never waits for it.
- If the automatic update check fails, it shows nothing and tries again an hour later. A check
  that the button started shows its error in Settings.
- `--screenshot` never uses the network and reads no Discogs token.
- `SlicerApp::open_link` opens links in the standard browser, only for http and https
  addresses.

### Small windows

The minimum window is 960 x 600 and the normal window is 1440 x 900. In a small window, or with
a larger UI zoom:

- In the top bar, the recording name gets less space first. If that is not enough, the length goes
  below the playhead.
- The footer drops the format, and the meter and the slider become narrower.
- The panel scrolls.
- The columns of the track table become narrower, the title first.
- A name never becomes only `…`. The recording name shows at least 8 characters, or the window
  leaves it out and its place keeps the tooltip. A table cell that is too narrow for one
  character stays empty.
- If the footer list of unsaved parts does not fit, it becomes `Unsaved`, with the list as
  tooltip.
- A dialog scrolls its body and keeps its buttons.
- An area that overflows always shows its thin scrollbar. In a dialog, the bar is beside the
  body.
- In the problem bar, each of the two texts has two lines at most. In a window less than 502
  high, the second text has only one. The tooltip has the full text.

`problem_bar` can have buttons for the action that solves the problem.
`Problem::needs_ffmpeg` holds the recording that needs ffmpeg and shows the two buttons for it. After
a choice, it opens that recording.

## Panels and dialogs

- Split, Repair and Titles end in their main action (`SlicerApp::panel_with_action`). In a
  window less than 900 high, the content above scrolls and that last section stays at the
  bottom.
- **Split**: the sliders keep the units of `detect::Settings` and convert them only for the
  display (Sensitivity 5 to 75 % is 0.05 to 0.75). A new recording keeps the values, but Track count
  starts at Auto (`set_loaded`). "Split again" is enabled only while hand-set cuts exist. Its
  note says that it replaces them. It is Primary only while a split setting waits
  (`split_waits`), else Secondary.
- **Titles**:
  - A recording that arrives stops a load. A recording that fails, or that the user cancels, does not.
  - A loaded release stays. It follows to a file in the same folder if only the sides in the
    name differ and the release has these sides. This is one step, "Titles from side B". A
    names file still has priority. The "Artist - Album" of a CUE sheet stays,
    unless it is only the file name.
  - In all other cases the release is unused: no side is selected, and the panel shows "Release
    not used yet" and a `BAD` dot. Titles, cut lists, tags and export use nothing of it until
    the user selects the sides.
  - The selection of sides is part of the history. Thus Undo keeps the sides and the titles
    consistent.
  - "Read from file" looks for the names file when the recording opens and when the window becomes
    active again.
  - "Your own tags" keeps its fold as `own-tags` in the window settings.
- **Track table**:
  - The rows scroll below the title bar and the head. The height is a number of full rows.
  - Each selection scrolls its row fully into view one time. It can come from a click or a key,
    in the table or in the waveform.
  - After a click on a row, this scroll waits until no second click can follow. Thus a
    double-click stays on that row.
  - A press that becomes a drag holds nothing. Thus a finger can scroll the table by its rows.
  - If the table becomes lower, it keeps the selected row in view if the row was in view
    before.
- **Results during a drag**: while the user drags a flag, a bracket or a new fault, some
  results wait (`SlicerApp::dragging`). These are the skips found, a release and a loading
  recording. The first two also wait while a recording loads (`results_wait`). At the
  same times, the bar for saved cuts is off. The waveform cannot see
  the end of a drag if the code did not draw it. Such a drag ends in the next frame without a
  pressed button (`end_drag`).
- **Dialogs** (`app/dialogs.rs`, `widgets::modal`): Esc, a click outside or Cancel closes the
  dialog. Tab stays in the dialog, and the edit keys do nothing. A dialog puts the focus on its
  first field. In a question, it puts the focus on the safe button (Cancel or Keep exporting).
  Then it gives the focus back to the control that opened it.
- **Export**: the program selects `Original` for a lossy recording. `own_format` keeps the choice of
  the user during this time and restores it with the next recording.
- **Settings**:
  - They stay open when a new recording arrives.
  - The token, ffmpeg and "Check daily" are a draft (`SettingsDraft`). Only "Save settings"
    applies it.
  - If the program cannot save the token, it applies nothing. If it cannot write a setting, the
    dialog stays open with a problem.
  - No typed text stays in the token field (`widgets::forget_row`).
  - "Check now", "Download", "Skip" and "Remind me" act immediately.
  - The dialogs use `dialogs::System` for all requests to the system. Thus tests do not change
    anything.

## Export

`SlicerApp::start_export` copies everything that the thread needs. Thus the user can open a
different recording during an export. The result then names its recording (`Side A: exported, 5 FLAC
files`). Only one export runs at a time. During the export, `Exporting 2 of 5` and `Cancel
export` replace `Export…`. From 1200 wide, there is also a bar.

The thread writes each track to a temporary name in the target folder. It gives the track its
final name when the track is complete (`export::write_track`). Thus an old file stays complete
until then. The code checks for a cancel between and in tracks, and a cancel stops ffmpeg.

These are problems before the first track:

- a chosen folder that does not exist now
- a folder that the program cannot write to
- a track that would replace the recording

When the user closes the window, it first asks `Cancel the export?`, then about unsaved changes.
The window closes after the thread stops. If the export ends while the question is open, the
close continues. If the export fails, the window does not close, also after `Cancel export`.
Thus the user sees the problem.

The problem of an export (`About::ExportRun`) stays when a new recording opens, and names its own
recording. A later problem hides it only while that later problem shows. The user can dismiss it, and
a successful export also ends it.

The code removes the temporary file of each track in all cases, also after an error. An export
from the window also removes temporary files that stopped runs left in the target folder. Such a
file must agree with all of these conditions:

- It has exactly the name `vinyl-slicer-PID-N.tmp[.ext]`.
- It is not from this process.
- Nothing wrote to it for a day.

## Saved cuts

`load_saved_cuts` (`app.rs`) calls `saved::read` when a recording opens, after the detection.

- `saved::read` takes the marker list if it fits the recording, else the CUE sheet. It decodes
  UTF-8, UTF-16 with a byte order mark, and Windows-1252.
- `place_saved` puts the cuts in place of the found ones. They count as hand-set, so the
  sliders do not replace them.
- `from_saved` is true while the saved cuts are in use. It is part of the edit history. Thus
  the bar and the panel notes follow Undo and Redo.
- `found_starts` keeps the starts and the confidence that detection found when the recording opened.
  A saved start within 0.02 s of one of them takes its confidence and is not `manual`. Thus
  "Check start" comes back, also after "Use saved cuts".
- If each track of a list touches the next one, "Pauses" is "Keep" for this recording. Else it is
  "Leave out". `own_gapless` keeps the choice of the user for the next split.
- `take_names` merges the titles file and the CUE titles. A placeholder line takes the CUE
  title of its track. After a save of a cut list, `cue_titles` is empty, because the tracks can
  have other numbers.
- `CutBar` (`app/cutbar.rs`) says which bar shows. A button of the bar waits for a field that
  the user still types in.
- After a save, `next_opening` checks which cuts the next opening gives. If the lists do not
  load, a problem says so. If the cuts differ and their list was not written, a problem says so.

## Saving and leaving a recording

The code is in `app/save.rs`.

**The button** is blue while `unsaved` is not empty or `on_disk` is `Missing`. `Missing` means
that no chosen cut list exists, or that one does not exist and the others hold the same cuts. If
one file differs, the button stays gray, also after the user selects one more type.
`compare_files` sets `on_disk` when a recording opens and when the file types change. It compares the
files with `saved`, never with later edits.

**Save** writes these files:

- the chosen cut lists
- the titles file (always)
- the fault list, if it is chosen and there are marks or the list held some

The arrow opens the menu `CUE sheet`, `RX marker list`, `LosslessCut project`, `Fault list`. The
choice stays while the program runs. If nothing is chosen, Save is off. The code writes each file
to a temporary name and then renames it over the old one. For a symbolic link, it writes to the
file that the link points to. If more than one file fails, the text is `4 files not saved`, with
the paths in the cause.

**The titles file** is plain, with one title on each line. If the program would read a line back
differently, it writes numbered lines. For some titles that is not enough: an empty title, spaces
at an end, or a last comma. Then the titles are below `# Vinyl Slicer: exact titles`, and the
program reads them without changes. The file cannot keep a line break in a title. Such a title
stays unsaved, with a problem.

**Unsaved** is each difference from the recording as it opened, or from the last state that the program
wrote. "As it opened" means with its saved cuts, after a release followed to it and after the
program read a names file. The undo history has no effect. The code compares times to half a sample.

- The tracks count as saved when the program wrote each chosen list and the titles file, and at
  least one list was chosen.
- "Artist - Album" counts as saved only with a CUE sheet.
- Faults count as saved only with the fault list.
- A CUE sheet holds each end except the end of the last track. If it is the only list, a changed
  last end stays unsaved (`Last track's end not saved`).

**Replacing** a file needs no question in these cases, and only while the file on the disk did not
change:

- The file holds exactly the content that Save will write.
- This window wrote the file for this recording.
- The file is the fault list or the names file that the program read, and writing the read data
  gives the same content. A names file can hold fewer names than there are tracks.

A file that does not exist needs no check. In all other cases, the program asks before it writes
anything.

**Leaving** a recording is one of these actions: Open, a drop, the command line, the demo recording, or
closing the window. The program asks if something is unsaved. The demo recording never asks.

- A search for skips and a release that loads end when the new recording arrives. An export continues,
  and closing the window asks about it.
- Save in that question continues only if everything is saved after it. If not, the recording stays,
  with a problem that names the type to switch on.
- The program ignores a file that the user drops while a question is open (toast).
- Text that the user still types in a field applies first.
- The code also gets a close request while the window is minimized (`eframe::App::logic`). It then
  restores the window.
- A new recording can finish loading while such a question is open, while a save is due, or during a
  drag. The new recording then waits for the answer. Cancel, or a save that is not complete, drops the
  new recording. The recording with the changes stays.

**A new split** keeps a title that the user typed. The title stays with the track that starts at
the same place (within 1 s). If there is no such track, the title stays with its number, but only
if no release or names file names that track. A names file has priority over the release, unless
the user loaded a release after it.

Each step of one slider drag starts from the titles before the drag. The exception is a different
change of titles or starts during the drag. After the drag ends, the code uses nothing of it.
"Artist - Album" stays as typed.

## Check screenshots

If you change the detection (`src/detect.rs`), also run the regression check on the reference recordings
([development.md](development.md#detection-regression-check)).

`vinyl-slicer --screenshot FILE.png` opens the window without the focus. It draws the demo recording
with track 3 selected and saves the picture (1440 x 900). The states `titles`, `tags`, `info`,
`export-dialog`, `settings` and `unsaved` show a complete example for the user docs. The release and
the file name in it are artificial, and the program never reads or writes them. The code ignores the
pointer, so that the picture has no tooltip. It also leaves out the toast about the loaded recording.

For a design review, these environment variables select other states. Without them nothing changes:

- `VINYL_SLICER_SHOT_SIZE=960x600` (minimum window)
- `VINYL_SLICER_SHOT_ZOOM=1.5` (larger UI zoom, 0.5 to 3)
- `VINYL_SLICER_SHOT_MIX=0.5` (the Wave to Spectrum slider, 0 to 1). The program ignores all other
  values and saves nothing.
- `VINYL_SLICER_SHOT_STATE` (one or more states from this table, with commas between them)

| State | Picture |
| --- | --- |
| `empty`, `loading`, `error` | The start screen, a recording that loads, an error |
| `none` | No selection |
| `gap` | Zoom on the longest pause, with the playhead in it. The track after it is selected |
| `detection` | The Split panel with the level curve and the blended spectrogram (the standard view). It has priority over the panels of `titles`, `release`, `count`, `tags`, `info` and `faults`. `skip` and `thump` still show Repair |
| `fade` | The fade-out of track 4, no panel |
| `export` | The Export dialog of the plain demo recording |
| `export-dialog` | The same dialog with a complete example |
| `original` | Export as Original with a fault left out |
| `exporting` | Progress in the top bar |
| `closing` | The question when the user closes the window during an export |
| `settings` | The Settings dialog |
| `licenses` | The license texts |
| `changed` | The demo recording as if it had a file, with a cut and a fault not saved |
| `unsaved`, `replace` | The same with one of the two questions |
| `menu` | The Save menu |
| `history` | A start flag moved and then undone, with Undo and Redo enabled. The "Undone: …" toast is in the picture only during its 3.5 s |
| `focus` | The title field of the selected row with the focus. egui paints the focus only in a window that has the system focus. A check window never has it, so this state simulates it |
| `skip`, `thump` | The demo recording with an artificial skip and needle knock. Find skips found them, and the waveform shows the close-up |
| `faults` | A skip that is left out and selected, and a part with only a mark. The Repair panel shows the selected fault |
| `titles` | The Titles panel immediately after the release loaded: `Unsaved: titles` |
| `release` | An artificial release. Its side A is as long as the demo recording |
| `count` | The same with one more track |
| `tags` | The open fold "Your own tags" |
| `info` | The File info panel |
| `saved-cuts` | The demo recording as if its files held the cuts: the bar `Saved cuts loaded`, dated Dec 24 |
| `update` | An artificial newer version: the dot on Settings and the Settings dialog, no network |

After a UI change, look at the changed screen with the demo recording. Use the normal size, 960 x 600,
zoom 1.5 and the applicable state. It is not sufficient that a picture is not blank. Tell the user
what you did not look at.

### Pictures in the user docs

All pictures are in `docs/`, each less than 400 KB. Each shows only the part that its text explains.
Sizes are the window size. If there is no size, it is 1440 x 900.

| Picture | State | Cut (width x height + left + top) |
| --- | --- | --- |
| `window.png` | `detection,titles` | whole window |
| `wave-spectrum.png` | `fade`, mix 0, 0.5 and 1, at 960 x 600 | 370 x 280 + 420 + 96 of each. A 40 high label band on top (`Wave`, `Both`, `Spectrum`) and 8 wide dividers give 1126 x 320 |
| `editor-gap.png` | `gap` | 1113 x 524 + 0 + 96 |
| `repair.png` | `faults`, at 1100 x 900 | 1100 x 576 + 0 + 44 |
| `skip-check.png`, `thump-check.png` | `skip`, `thump` | 1113 x 524 + 0 + 96 |
| `titles.png` | `titles`, at 960 x 900 | table (632 x 244 + 0 + 620) left of the panel (280 x 488 + 632 + 44), 16 apart on a 928 x 488 canvas |
| `export.png` | `export-dialog` | 392 x 359 + 524 + 271 |
| `saved-cuts.png` | `saved-cuts`, at 960 x 600 | whole window |

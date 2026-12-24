# Vinyl Slicer: interface design

Read this before you change anything the user can see: a control, a text, a color, a layout. "Must" and "never" are rules. An exception needs a stated reason in [Exceptions](#8-exceptions).

[ui-code.md](ui-code.md) describes the code, the mouse and edit rules, and the check screenshots. Where the two differ, this file wins.

Sizes are in egui points.

## The idea

The sound is the interface. The waveform or spectrum gets the space, controls stay gray and quiet, and one tool shows at a time. A control that needs a paragraph gets a better label instead.

The main task is always the same: open a side, check the cuts, repair skips, add titles, save cut lists or export tracks. The panels follow that order.

## 1. Text

An explanation goes in the first place that works, and only there.

| Order | Place | For |
| --- | --- | --- |
| 1 | Nowhere | A label, icon or value already says it. Otherwise rename the control. |
| 2 | Tooltip | What the control does, plus its shortcut |
| 3 | Panel note | A consequence to know before acting, or an empty state with no obvious first step |
| 4 | README | How it works, why, how long it takes, which method is better |

A problem the user must solve also shows in the panel, and does not count as the note.

- At most one note per panel: one sentence, at most 60 characters. It disappears when its reason is gone. A problem may add one line on how to fix it.
- A new feature starts with no note.
- Never on screen: the same information twice, instructions for a visible control, internals the user does not set, shortcuts in panels or footer, features that do not exist yet, reassurance nobody asked for.
- All text is US English, error messages included.

| Kind | Rule | Example |
| --- | --- | --- |
| Label | One to three words, sentence case, no period | `Shortest pause` |
| Button | Verb first, one to three words. `…` only if a dialog follows. Download size included. | `Split again`, `Export…` |
| Tooltip | At most 60 characters, shortcut last. An icon button's starts with its name. | `Split at playhead (M)` |
| Disabled control | The tooltip says what is missing | `Mark a fault first` |
| Toast | The result, at most 40 characters | `Exported, 6 FLAC files` |
| Error | What went wrong, then what to do. Stays until solved or dismissed. | `Can't open Side B.opus` / `This format needs ffmpeg, a free helper program.` |

### Before and after

| Before | After | Where |
| --- | --- | --- |
| Settings changed – Split again replaces the cuts; Undo (Ctrl+Z) brings your hand edits back. | `Replaces your hand-set cuts.` | Note in Split, only while hand-set cuts exist |
| Only 5 of 6 pauses found – please set the missing cuts by double-clicking. | `5 of 6 pauses found` / `Double-click the waveform to add a cut.` | Problem in Split |
| Skip: 1.800 s of groove play 2 times (86 % alike) | `Plays` `2 times`, `Match` `86 %` | Value rows in Repair |
| 1 skip marked for leaving out, 1 thump only marked … Listen to each before exporting. | `Found 1 skip, 1 thump` | Toast |
| after pause (95 %) | Nothing. Unclear starts only: `Check start` | Track table, percentage in the tooltip |
| Changes not saved yet. | `Unsaved: faults` | Footer |
| No re-encoding: no quality loss and no fades. Cuts snap to the format's frame grid … | `Same format, not re-encoded` | Tooltip of Original; frame grid in the README |
| Splits the side into tracks at the pauses. The pauses are found with a click-proof level curve … | Nothing | README |

### Words

One word for one thing, everywhere.

| Use | For | Not |
| --- | --- | --- |
| side | The opened recording of one record side | file, recording, album |
| track | One piece between two cuts | song, segment, region |
| pause | The quiet part between tracks | gap, silence |
| cut | The boundary the app or the user sets | split point, marker |
| start, end | The two times of a track or fault | in, out |
| fault | Anything marked for repair | error, defect |
| skip | A fault where groove plays again | jump, repeat |
| thump | A fault where the needle knocks | bump, hit |
| leave out | Skip in playback and export | remove, delete, mute |
| cut list | Any saved list of cuts: CUE sheet, marker list, project | track list |
| release | An entry on Discogs | album, record |

## 2. Layout

```
┌ top bar 44 ─ Open, name │ start, play, time │ undo, redo │ Export, settings │ Save ▾ ┐
│ overview, ruler, flags                                  ┌ panel 280 ────┬ strip 48 ┐
│            waveform / spectrum                          │ Title   icons │ Split    │
│                                                         │ controls      │ Repair   │
├ track table 244 ─ play, transition, show, split, join   │               │ Titles   │
│                                                         │ main action   │ File info│
├ footer 36 ─ format, output level │ save state │ Wave–Spectrum, zoom ────┴──────────┤
└────────────────────────────────────────────────────────────────────────────────────┘
```

- The strip picks the tool. One panel is open at a time; clicking the active icon closes it. The open tool has a `HOVER` fill and a `TEXT` icon, never a `FOCUS` edge; a hovered one has a `BUTTON` fill.
- Transport, position, undo, redo, Save and Export are in the top bar only.
- Transport and output meter stay visible and usable with every panel. Playback continues while controls change.
- The footer shows state, never instructions.
- Nothing floats over the waveform except playhead, selection, flags, fault marks, the level curve, progress and toasts.
- Actions on a track sit once above the table and act on the selected track. Never repeat them in rows.
- The table edits title, start and end in place. There is no separate track panel.
- The first start shows waveform and spectrum blended, with the slider in the middle. The spectrum keeps fade-outs visible even on a very noisy side. After that the app remembers the last `Wave` to `Spectrum` setting.
- The demo side is offered on the empty start only.
- File info has a `Side` row with the side's name, because the top bar may have no room for it.
- A panel header never has an `X` for another action: it reads as closing the panel.

### Panels

| Panel | Task | Main action |
| --- | --- | --- |
| Split | Find the pauses, set pre-roll and post-roll | `Split again` |
| Repair | Find, check and leave out faults, load a fault list | `Find skips` |
| Titles | Artist, titles and tags, from Discogs or a file | `Load release` |
| File info | Facts about the side | None |

A release and the sides of a record:

- A release follows by itself to the next side only if that file is in the same folder and its name differs only in the side. It is one step that Undo takes back.
- Otherwise it stays loaded but unused: Titles shows the problem `Release not used yet` and a `BAD` dot, and nothing of it is written or exported until a side is chosen.

In Repair, `Repaired` leaves its fault out even while Bypass is on: it asks for just that spot.

Where a new feature goes:

1. Set once, such as an account, a helper program or updates: Settings.
2. Decided at export: the Export dialog.
3. Part of a task above: that panel.
4. A separate task with its own controls: a new strip icon. This is rare.

### Inside a panel

1. Header: title left. Icon buttons for the whole panel right, such as Bypass and Reset.
2. Sections in the order of the work, divided by a thin line. No boxes, no cards. The first has no heading; others only if the content needs a name.
3. Main action last.

Rarely used sections fold, start closed and remember their state. Hide controls that can never apply to this side. Disable those that would work after another step.

The level curve and threshold show only while Split is open, because only that task uses them. A checkbox in Split turns them off.

### Window size

The smallest window is 960 × 600. A panel fits a 900-high window without scrolling. Below that:

| Condition | Change |
| --- | --- |
| Window under 900 high | The panel scrolls; its last section, with the main action, stays pinned at the bottom |
| Window under 760 high | The table is 180 high and scrolls |
| Window under 500 high (a large zoom) | The table shows its head and two rows, and the waveform gives up margins, so that the wave stays 120 high (at least 60 while a problem bar is shown) |
| Window under 1200 wide | The footer drops the format (it is in File info) and export progress drops its bar |
| Window under 800 wide (a large zoom) | `Save cut list` shows `Save`, with the whole as accessible name |
| No room for the words above the table | `Split at playhead` and `Join with previous` are icons |
| Waveform area under 800 wide | Table columns narrow, and `Check start` shows only its icon with the text as tooltip and accessible name |

Long names end in `…`, but never shrink to only `…`: then they are left out, and the tooltip keeps them. Nothing else is hidden, and the waveform takes all remaining space.

## 3. Controls

One shared widget per job. Never style a control inside a panel. A test must fail when a panel sets a color, font size, radius or style of its own.

| Job | Control |
| --- | --- |
| A number | Slider row: label left, value right, full-width track below |
| An exact time | Field row: label left, field right |
| 2 to 4 modes with short names | Segmented control |
| 2 to 4 tools an icon explains | Tiles: icon over label |
| 5 or more choices, or long names | Drop-down |
| On or off | Checkbox; icon toggle in a toolbar |
| A fact | Value row: label left, value right |

- **Sliders** all look the same: no icon, no unit in the label, no reset button. Double-click resets, a click on the value lets the user type, one drag is one undo step. The unit follows the value: `0.80 s`, `10 ms`, `−44 dB`. Show `+` or `−` when the range goes both ways. Time ranges are logarithmic where that matches hearing.
- **Buttons:** Primary (accent fill, at most one per panel or dialog; Save is separate), Secondary (gray fill), Quiet (no fill until hovered). Text buttons have no icon and icon buttons no text. What corrects a cut above the table has words, because a newcomer cannot guess the icons. Tiles are the only mix.
- **Save** is labeled `Save cut list`, because a bare `Save` would promise the tracks. It is blue while something is not saved (`Not saved yet`, `Unsaved: titles`), and gray with `Saved`. It is gray too with `Saved files differ`: the files may hold better cuts, which are not read back. Without a type that holds cuts the footer says `No cut list chosen`. It writes the chosen cut lists, titles and fault list. The arrow beside it picks the file types. What the chosen types cannot hold stays unsaved, with a problem that names the type to add: a CUE sheet has no end for the last track, so a hand-set one gives `Last track's end not saved`.
- **Confirmation:** only before replacing files and before closing or leaving a side with unsaved changes. Never for what Undo can take back. Closing during an export asks `Cancel the export?` (`Cancel export`, `Keep exporting`) first; an export that fails keeps the window open, so that the problem is seen.
- **Status:** a dot on a strip icon is `BAD` when something is missing and `FOCUS` when the tool changed something. The accessible name says it in words: `Split, cuts missing`. No badges.
- **A problem** the app can help with has the buttons for it beside the text, such as `Get ffmpeg` and `Choose ffmpeg…`.
- **Progress** shows where the action started, with Cancel if it takes over two seconds. The rest of the app stays usable.
- **Dialogs** are for decisions or setup, never information: a title, the choices, and Cancel beside one primary button named after the action, `Export` and not `OK`.
- **No imitation hardware:** no knobs, metal, wood, LEDs or glow, and no turning record.

### Waveform and meter

| Element | Look |
| --- | --- |
| Waveform | `LABEL`, one color |
| Outside all tracks | Dimmed with `CANVAS` at 60 % |
| Selected track or fault | `ACCENT` at 20 to 28 %, with a 2-point `FOCUS` frame on all four sides |
| Track flags | `LABEL` with the track number; `FOCUS` when selected |
| Fault | Brackets in `TEXT`; `FOCUS` when selected |
| Fault that is left out | The same, plus hatching |
| Level curve | `TEXT` line; threshold dashed, groove noise dotted |
| Playhead | Thin `TEXT` line |
| Spectrum | Its own level colors, dark to blue, green, yellow, red |

- Lines over the spectrum have a 1-point `CANVAS` outline on both sides. Without it, neither `FOCUS` nor `TEXT` reaches 3:1 on green, yellow and red.
- Tracks never get different colors. The number tells them apart.
- Hand-set cuts get no color of their own. The tooltip says `Set by hand`.
- The meter shows the peak in `OK`, `WARN` and `BAD`, with a scale and a value. The clip indicator stays until clicked.
- Digits do not jump: tabular figures and fixed-width value fields.
- Animation shows sound or state only. Drawing never disturbs playback.

## 4. Look

All values are named constants in `src/ui/theme.rs`. Shared controls are in `src/ui/widgets.rs`, icon code points in `src/ui/icons.rs`. No other file sets a color, font size or radius.

| Role | Value | Use |
| --- | --- | --- |
| `CANVAS` | `#121213` | Behind the waveform |
| `CHROME` | `#1E1E1F` | Bars, panels, strip |
| `FIELD` | `#161617` | Inputs, segmented control, tiles |
| `BUTTON` | `#303032` | Gray buttons |
| `HOVER` | `#3B3B3E` | Hovered, selected tool, row or segment |
| `LINE` | `#2D2D2F` | Section lines |
| `EDGE` | `#4A4A4D` | Outline of drop-downs and popups |
| `TRACK` | `#707074` | Slider track |
| `TEXT` | `#E4E4E5` | Titles, values, button text |
| `LABEL` | `#BDBDC0` | Control labels, icons, waveform |
| `DIM` | `#A0A0A4` | Notes, footer; not on `HOVER` |
| `OFF` | `#636367` | Disabled |
| `ACCENT` | `#2AABEE` | Primary button with `CANVAS` text, selection tint |
| `ACCENT_HOVER` | `#4DB9F1` | Primary button, hovered |
| `FOCUS` | `#7CCBF5` | Focus ring, selection frame, selected tiles, edge of an icon toggle that is on, "changed" dot |
| `OK` | `#5FBF8A` | Status and meter only |
| `WARN` | `#E3A83C` | Status and meter only |
| `BAD` | `#F0706A` | Status and meter only |

- The accent means "do this", "selected" or "changed". It never decorates.
- Color is never the only signal. Text contrast is at least 4.5:1. Icons, slider tracks, focus and selection marks reach 3:1. Button fills and outlines may be fainter, because the text identifies the control. Disabled controls are exempt.

### Why sky blue

It is bright and friendly on the gray window, and no status color is blue. The spectrum does use blue for quiet sound, so a tint alone nearly disappears there. The selection therefore always has its outlined frame. Do not dim the other tracks instead: that would hide their fade-outs.

White text on this blue is only 2.6:1, so text and icons on it are `CANVAS`.

| Check | Sky blue | Needed |
| --- | --- | --- |
| `CANVAS` text on `ACCENT` | 7.3:1 | 4.5:1 |
| `CANVAS` text on `ACCENT_HOVER` | 8.5:1 | 4.5:1 |
| `ACCENT` on `CHROME` | 6.5:1 | 3:1 |
| `FOCUS` on `HOVER` | 6.2:1 | 3:1 |
| `FOCUS` on its `CANVAS` outline | 10.5:1 | 3:1 |

### One theme

The app has one dark theme and no theme or color setting. A light theme would need its own waveform, spectrum, selection and status colors, and every later change would have to be checked twice. All colors still go through the theme file, so the accent can be changed in one place: three values, which must pass the checks above and stay distinct from the status colors.

### Type, sizes and icons

| What | Value |
| --- | --- |
| Font | Inter Regular and SemiBold, bundled with the app |
| Title | 15 SemiBold |
| Heading, button text | 13 SemiBold |
| Body | 13 Regular |
| Small: notes, footer, tile labels, tooltips, table head | 12 Regular |
| Spacing steps | 2, 4, 6, 8, 12, 16, 20 |
| Panel margins | 20 at the sides, 14 above and below section lines |
| Heights | Buttons 28; primary, full-width and icon buttons 32; strip icons 36; tiles 54; table rows 28 |
| Corner radius | 6 for controls, 8 for popups and dialogs |
| Icons | Phosphor Regular, bundled: 19 in bars, 21 in the strip, 16 in panels, dialogs and the table |

## 5. Keyboard and accessibility

| Key | Action |
| --- | --- |
| Space | Play, pause; except while typing |
| Home | Go to music start |
| Left, Right | On the focused waveform: move the playhead 1 s, with Shift 0.1 s |
| M | Split at playhead |
| Delete | Remove the selected fault's mark, otherwise join the track with the previous one |
| Up, Down | Previous, next track |
| Ctrl+Z | Undo |
| Ctrl+Y, Ctrl+Shift+Z | Redo |
| Enter | Press the focused button |
| Esc | Cancel a running drag. Otherwise close the topmost thing: menu, dialog, fault selection, then the panel |

- Every action works from the keyboard. The focus ring is always visible and sits 2 points outside the control, because `FOCUS` on `ACCENT` is only 1.4:1.
- Arrow keys change a focused slider and do nothing else at the same time.
- Every control has an accessible name that starts with its visible label.
- Click targets are at least 24 × 24.

## 6. Names

Name no other software products or brands in the interface, docs, comments or commits. Exceptions: required credits, supported file formats, services and devices, and helper programs the user has to choose, such as ffmpeg.

## 7. Check before you finish

- [ ] Can any text be removed? Is every remaining note a problem, a consequence or an empty state?
- [ ] Is anything said twice, including in the footer?
- [ ] Is there at most one accent button per panel or dialog, not counting Save?
- [ ] Does every icon button have a tooltip, and every disabled control a reason?
- [ ] Do all controls of one kind come from the shared widget?
- [ ] Does it work by keyboard, with playback always reachable?
- [ ] Does it still work at 960 × 600, and at 150 % zoom?
- [ ] Is the selection visible on the waveform, the spectrum and the blended view?

## 8. Exceptions

| Exception | Reason |
| --- | --- |
| The track table takes 244 below the waveform | Checking the cuts means comparing all tracks with the waveform at once |
| The footer shows no selection length | The table shows it |
| The accent is close to the blue of the spectrum | The owner chose it. The outlined selection frame keeps the selection visible |
| The spectrum is in color | Color carries the level; gray would hide quiet hum beside music |
| The Wave to Spectrum slider has no label row | The words at its ends name it |
| The save state does not tell lossless from destructive | The app never changes the source audio |
| The note in Titles says `your record's page` | The person has a record in hand and does not know the word release yet |
| The Save menu always says `Text files next to the audio` | Without it Save is taken for the way to get the tracks |
| The meter shows no loudness | The app does not measure it |
| The fill of the open tool is below 3:1 | The open panel beside it carries the tool's name. A `FOCUS` edge would read as selection or keyboard focus |

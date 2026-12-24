# Vinyl Slicer: interface design

Read this before you change anything that the user can see: a control, a text, a color, a layout. "Must" and "never" are rules. For each exception, give the reason in [Exceptions](#8-exceptions).

[ui-code.md](ui-code.md) describes the code, the mouse and edit rules, and the check screenshots. If the two files differ, obey this file.

Sizes are in egui points.

## The idea

The sound is the interface. The waveform or spectrum gets the space. Controls are gray and do not attract attention. Only one tool shows at a time. If a control needs a paragraph of explanation, give it a better label.

The main task is always the same: open a recording, check the cuts, repair skips, add titles, save cut lists or export tracks. The panels follow that order.

## 1. Text

An explanation goes in the first place that works, and only there.

| Order | Place | For |
| --- | --- | --- |
| 1 | Nowhere | A label, icon or value already says it. Otherwise rename the control. |
| 2 | Tooltip | What the control does, plus its shortcut |
| 3 | Panel note | A consequence to know before acting, or an empty state with no obvious first step |
| 4 | [User guide](guide.md) | How it works, why, how long it takes, which method is better |

A problem the user must solve also shows in the panel, and does not count as the note.

- At most one note per panel: one sentence, at most 60 characters. It goes away when its reason is gone. A problem can have one more line that tells the user how to solve it.
- A new feature starts with no note.
- Never show these on the screen:
  - the same information twice
  - instructions for a visible control
  - internal values that the user does not set
  - shortcuts in panels or in the footer
  - features that do not exist yet
  - assurances that nobody asked for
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
| Settings changed – Split again replaces the cuts; Undo (Ctrl+Z) brings your hand edits back. | `Replaces your hand-set cuts.` | Note in Split, only while hand-set cuts exist. For saved cuts see [Saved cuts](#saved-cuts) |
| Only 5 of 6 pauses found – please set the missing cuts by double-clicking. | `5 of 6 pauses found` / `Double-click the waveform to add a cut.` | Problem in Split |
| Skip: 1.800 s of groove play 2 times (86 % alike) | `Plays` `2 times`, `Match` `86 %` | Value rows in Repair |
| 1 skip marked for leaving out, 1 thump only marked … Listen to each before exporting. | `Found 1 skip, 1 thump` | Toast |
| after pause (95 %) | Nothing. Unclear starts only: `Check start` | Track table, percentage in the tooltip |
| Changes not saved yet. | `Unsaved: faults` | Footer |
| No re-encoding: no quality loss and no fades. Cuts snap to the format's frame grid … | `Same format, not re-encoded` | Tooltip of Original. The frame grid is in the user guide |
| Splits the recording into tracks at the pauses. The pauses are found with a click-proof level curve … | Nothing | User guide |

### Words

One word for one thing, everywhere.

| Use | For | Not |
| --- | --- | --- |
| recording | The opened audio, with one or more sides of a record | file, side, album |
| side | One side of a record, as in `Sides in file` | recording |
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

- The strip picks the tool. One panel is open at a time. A click on the active icon closes it. The open tool has a `HOVER` fill and a `TEXT` icon, never a `FOCUS` edge. A hovered tool has a `BUTTON` fill.
- Transport, position, undo, redo, Save and Export are in the top bar only.
- Transport and output meter stay visible and usable with every panel. Playback continues while controls change.
- The footer shows state, never instructions.
- Nothing floats over the waveform except playhead, selection, flags, fault marks, the level curve, progress and toasts.
- Actions on a track sit once above the table and act on the selected track. Never repeat them in rows.
- The table edits title, start and end in place. There is no separate track panel.
- The first start shows waveform and spectrum blended, with the slider in the middle. The spectrum keeps fade-outs visible even on a very noisy recording. After that the app remembers the last `Wave` to `Spectrum` setting.
- The demo recording is offered on the empty start only.
- File info has a `File` row with the name of the recording, because the top bar may have no room for it.
- A panel header never has an `X` for another action, because users think that it closes the panel.

### Saved cuts

A recording opens with the saved cuts if a marker list or a CUE sheet beside it fits. A gray bar above the waveform says what happened:

| State | Text | Buttons |
| --- | --- | --- |
| Saved cuts in use | `Saved cuts loaded`, `5 tracks, Dec 24` | `Find cuts again`, close |
| New cuts in use | `New cuts found`, `6 tracks` | `Use saved cuts`, close |
| No list fits the recording | `Saved cuts don't fit this recording` | close |
| No list can be read | `Can't read saved cuts` | close |

- The bar stays until the user closes it, saves a cut list or opens another recording.
- A problem goes before the notice. The bar waits while the problem bar shows.
- The bar has no status color. A date of another year shows the year.
- Saved cuts count as hand-set. The note in Split and Titles is `Replaces your saved cuts.`
- `Split again` is gray while saved or hand-set cuts exist and no split setting differs from the last split. It still works. After a split setting changes, it is blue. `Pauses` does not count, because it acts at once.
- Loading saved cuts alone gives the Split icon no "changed" dot.
- A saved start that detection also finds can show `Check start`. A start that the user moved is `Set by hand`.
- Each button of the bar is one undo step. The text follows the cuts, also after Undo and Redo.
- Opening a recording changes no file.

### Panels

| Panel | Task | Main action |
| --- | --- | --- |
| Split | Find the pauses, set pre-roll and post-roll | `Split again` |
| Repair | Find, check and leave out faults, load a fault list | `Find skips` |
| Titles | Artist, titles and tags, from Discogs or a file | `Load release` |
| File info | Facts about the recording | None |

A release and the sides of a record:

- A release automatically follows to the next side only if that file is in the same folder. The name of the file can differ only in the sides, such as `Side A+B` and `Side C+D`. This is one step that Undo takes back.
- If not, it stays loaded but unused. Titles shows the problem `Release not used yet` and a `BAD` dot. The app does not write or export any part of it until the user selects the sides.
- `Sides in file` offers each side and `All`. If the release has more than two sides, it also offers the two sides of each record, such as `A+B`.

In Repair, `Repaired` leaves out its fault also while Bypass is on, because the user asks for that one place.

Where a new feature goes:

1. Set once, such as an account, a helper program or updates: Settings.
2. Decided at export: the Export dialog.
3. Part of a task above: that panel.
4. A separate task with its own controls: a new strip icon. This is rare.

### Inside a panel

1. Header: title left. Icon buttons for the whole panel right, such as Bypass and Reset.
2. Sections in the order of the work, divided by a thin line. No boxes, no cards. The first has no heading. Others have one only if the content needs a name.
3. Main action last.

Sections that users do not need often can fold. They start closed and remember their state. Hide controls that can never apply to this recording. Disable controls that work only after another step.

The level curve and threshold show only while Split is open, because only that task uses them. A checkbox in Split turns them off.

### Window size

The smallest window is 960 × 600. A panel fits a 900-high window without scrolling. Below that:

| Condition | Change |
| --- | --- |
| Window under 900 high | The panel scrolls. Its last section, with the main action, stays at the bottom |
| Window under 760 high | The table is 180 high and scrolls |
| Window under 500 high (a large zoom) | The table shows its head and two rows. The waveform has smaller margins, so that the wave stays 120 high (at least 60 while a problem bar or the bar for saved cuts shows) |
| Window under 1200 wide | The footer drops the format (it is in File info) and export progress drops its bar |
| Window under 800 wide (a large zoom) | `Save cut list` shows `Save`, with the whole as accessible name |
| No room for the words above the table | `Split at playhead` and `Join with previous` are icons |
| Waveform area under 800 wide | Table columns narrow, and `Check start` shows only its icon with the text as tooltip and accessible name |

Long names end in `…`, but never become only `…`. If there is no room, leave out the name and keep it in the tooltip. Do not hide anything else. The waveform gets all the space that remains.

## 3. Controls

One shared widget per job. Never style a control inside a panel. A test must fail when a panel sets a color, font size, radius or style of its own.

| Job | Control |
| --- | --- |
| A number | Slider row: label left, value right, full-width track below |
| An exact time | Field row: label left, field right |
| 2 to 4 modes with short names | Segmented control |
| 2 to 4 tools an icon explains | Tiles: icon over label |
| 5 or more choices, or long names | Drop-down |
| On or off | Checkbox, or icon toggle in a toolbar |
| A fact | Value row: label left, value right |

- **Sliders** all look the same: no icon, no unit in the label, no reset button. A double-click resets the slider. A click on the value lets the user type. One drag is one undo step. The unit follows the value: `0.80 s`, `10 ms`, `−44 dB`. Show `+` or `−` when the range goes both ways.
- **Time ranges** are logarithmic where that agrees with human hearing.
- **Buttons:** Primary (`PRIMARY` fill, at most one per panel or dialog, not counting Save), Secondary (gray fill), Quiet (no fill until hovered). Text buttons have no icon, and icon buttons have no text. Only tiles have both. The buttons above the table that correct a cut have words, because a new user cannot guess the icons.
- **Save** has the label `Save cut list`, because `Save` alone seems to promise the tracks. It writes the chosen cut lists, the titles and the fault list. The arrow beside it selects the file types.
  - It is blue while something is not saved (`Not saved yet`, `Unsaved: titles`).
  - It is gray with `Saved`.
  - It is also gray with `Saved files differ`. Save would change a file. The files can come from another program, so Save does not invite a change.
  - If no chosen type holds cuts, the footer says `No cut list chosen`.
  - Data that the chosen types cannot hold stays unsaved, and a problem names the type to add. For example, a CUE sheet has no end for the last track. A last end that the user set by hand thus gives `Last track's end not saved`.
  - A list that Save did not write can count when the recording opens again. If it holds other cuts, a problem says so, such as `Older marker list has other cuts`.
  - Cut lists with a track under 0.2 s do not load. A problem says so: `Saved cuts won't load again`, `Make every track at least 0.2 s long.`
  - Only one of these problems shows. The order is: last end, title, lists that will not load, older list.
- **Confirmation:** only before replacing files and before closing or leaving a recording with unsaved changes. Never ask about a change that Undo can take back. If the user closes the window during an export, first ask `Cancel the export?` (`Cancel export`, `Keep exporting`). If an export fails, the window stays open, so that the user sees the problem.
- **Status:** a dot on a strip icon is `BAD` when something is missing and `FOCUS` when the tool changed something. The accessible name says it in words: `Split, cuts missing`. No badges.
- **A problem** the app can help with has the buttons for it beside the text, such as `Get ffmpeg` and `Choose ffmpeg…`.
- **Progress** shows at the place where the action started. It has Cancel if the action takes more than two seconds. The user can continue to use the rest of the app.
- **Dialogs** are for decisions or setup, never for information. A dialog has a title, the choices, and Cancel beside one primary button. The button has the name of the action, for example `Export` and not `OK`.
- **No imitation hardware:** no knobs, metal, wood, LEDs or glow, and no turning record.

### Waveform and meter

| Element | Look |
| --- | --- |
| Waveform | `LABEL`, one color |
| Outside all tracks | Dimmed with `CANVAS` at 60 % |
| Selected track or fault | `ACCENT` at 20 to 28 %, with a 2-point `FOCUS` frame on all four sides |
| Track flags | `LABEL` with the track number, `FOCUS` when selected |
| Fault | Brackets in `TEXT`, `FOCUS` when selected |
| Fault that is left out | The same, plus hatching |
| Level curve | `TEXT` line. The threshold is dashed, the groove noise is dotted |
| Playhead | Thin `TEXT` line |
| Spectrum | Its own level colors, dark to blue, green, yellow, red |

- Lines over the spectrum have a 1-point `CANVAS` outline on both sides. Without it, neither `FOCUS` nor `TEXT` reaches 3:1 on green, yellow and red.
- Tracks never get different colors. The number tells them apart.
- Hand-set cuts get no color of their own. The tooltip says `Set by hand`.
- The meter shows the peak in `OK`, `WARN` and `BAD`, with a scale and a value. The clip indicator stays until clicked.
- Digits do not move when a value changes. Use tabular figures and value fields with a fixed width.
- Animation shows sound or state only. Drawing never interrupts playback.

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
| `DIM` | `#A0A0A4` | Notes and footer, but not on `HOVER` |
| `OFF` | `#636367` | Disabled |
| `PRIMARY` | `#0B78B0` | Primary button and Save, with `ON_PRIMARY` text |
| `PRIMARY_HOVER` | `#08699B` | The same, hovered |
| `ON_PRIMARY` | `#FFFFFF` | Text and icons on `PRIMARY` |
| `ACCENT` | `#2AABEE` | Selection tint, checked box, progress |
| `ACCENT_HOVER` | `#4DB9F1` | Checked box, hovered |
| `FOCUS` | `#7CCBF5` | Focus ring, selection frame, selected tiles, edge of an icon toggle that is on, "changed" dot |
| `OK` | `#5FBF8A` | Status and meter only |
| `WARN` | `#E3A83C` | Status and meter only |
| `BAD` | `#F0706A` | Status and meter only |

- The accent means "do this", "selected" or "changed". It never decorates.
- Color is never the only signal. Text contrast is at least 4.5:1. Icons, slider tracks, focus and selection marks reach 3:1. Button fills and outlines can have less contrast, because the text identifies the control. These limits do not apply to disabled controls.

### Why sky blue

It is bright and friendly on the gray window, and no status color is blue. The spectrum does use blue for quiet sound, so a tint alone is almost not visible there. Thus the selection always has its outlined frame. Do not dim the other tracks, because that hides their fade-outs.

White text on this blue is only 2.6:1, and dark text on it looks heavy. Thus buttons have `PRIMARY`, a deeper blue of the same hue, with white text. A hovered button gets darker, because white does not reach 4.5:1 on a lighter blue. `ACCENT` holds no text, only the check mark in `CANVAS`.

| Check | Sky blue | Needed |
| --- | --- | --- |
| `ON_PRIMARY` text on `PRIMARY` | 4.9:1 | 4.5:1 |
| `ON_PRIMARY` text on `PRIMARY_HOVER` | 6.0:1 | 4.5:1 |
| `PRIMARY` on `CHROME` | 3.4:1 | 3:1 |
| Check mark in `CANVAS` on `ACCENT` | 7.3:1 | 3:1 |
| `ACCENT` on `CHROME` | 6.5:1 | 3:1 |
| `FOCUS` on `HOVER` | 6.2:1 | 3:1 |
| `FOCUS` on its `CANVAS` outline | 10.5:1 | 3:1 |

### One theme

The app has one dark theme and no theme or color setting. A light theme needs its own waveform, spectrum, selection and status colors. It also makes two checks necessary for each later change. All colors are in the theme file, so you can change the accent in one place. The accent has five values: `PRIMARY`, `PRIMARY_HOVER`, `ACCENT`, `ACCENT_HOVER` and `FOCUS`. They must pass the checks above and must be different from the status colors.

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
| Heights | Buttons 28. Primary, full-width and icon buttons 32. Strip icons 36. Tiles 54. Table rows 28 |
| Corner radius | 6 for controls, 8 for popups and dialogs |
| Icons | Phosphor Regular, bundled: 19 in bars, 21 in the strip, 16 in panels, dialogs and the table |

## 5. Keyboard and accessibility

| Key | Action |
| --- | --- |
| Space | Play or pause, but not while the user types |
| Home | Go to music start |
| Left, Right | When the waveform has the focus: move the playhead 1 s, with Shift 0.1 s |
| M | Split at playhead |
| Delete | Remove the selected fault's mark, otherwise join the track with the previous one |
| Up, Down | Previous, next track |
| Ctrl+Z | Undo |
| Ctrl+Y, Ctrl+Shift+Z | Redo |
| Enter | Press the focused button |
| Esc | Cancel a drag. If there is no drag, close the top item: menu, dialog, fault selection, then the panel |

- Every action works from the keyboard. The focus ring is always visible and sits 2 points outside the control, because `FOCUS` on `PRIMARY` is only 2.7:1.
- In `Licenses`, Up, Down, Page Up, Page Down, Home and End scroll the text.
- Arrow keys change a focused slider and do nothing else at the same time.
- Every control has an accessible name that starts with its visible label.
- Click targets are at least 24 × 24.

## 6. Names

Name no other software products or brands in the interface, docs, comments or commits. Exceptions: required credits, supported file formats, services and devices, and helper programs the user has to choose, such as ffmpeg.

## 7. Check before you finish

- [ ] Can any text be removed? Is every remaining note a problem, a consequence or an empty state?
- [ ] Is anything said twice, including in the footer?
- [ ] Is there at most one primary button per panel or dialog, not counting Save?
- [ ] Does every icon button have a tooltip, and every disabled control a reason?
- [ ] Do all controls of one kind come from the shared widget?
- [ ] Does it work by keyboard, with playback always reachable?
- [ ] Does it still work at 960 × 600, and at 150 % zoom?
- [ ] Is the selection visible on the waveform, the spectrum and the blended view?

## 8. Exceptions

| Exception | Reason |
| --- | --- |
| `Licenses`, opened from Settings, is a dialog with only a text and `Close` | The program is one file. The licenses ask that each copy carries their texts |
| The track table takes 244 below the waveform | Checking the cuts means comparing all tracks with the waveform at once |
| The footer shows no selection length | The table shows it |
| The accent is close to the blue of the spectrum | The owner chose it. The outlined selection frame keeps the selection visible |
| The spectrum is in color | Color shows the level. Gray hides quiet hum beside music |
| The Wave to Spectrum slider has no label row | The words at its ends name it |
| The save state does not tell lossless from destructive | The app never changes the source audio |
| The note in Titles says `your record's page` | The person has a record in hand and does not know the word release yet |
| The Save menu always says `Text files next to the audio` | Without it, users think that Save gives them the tracks |
| The meter shows no loudness | The app does not measure it |
| The fill of the open tool is below 3:1 | The open panel beside it shows the name of the tool. A `FOCUS` edge looks like selection or keyboard focus |

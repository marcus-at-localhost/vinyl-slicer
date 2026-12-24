# Command line

## Examples

Analyze a recording and write `<name>.cue` and `<name>.txt` (RX marker list) next to it:

```powershell
vinyl-slicer "Artist - Album.flac"
```

Preview detected cuts without writing any files:

```powershell
vinyl-slicer "Artist - Album.flac" --print
```

Example output:

```text
Artist - Album.flac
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

## Usage

```text
vinyl-slicer                         open the desktop editor
vinyl-slicer --gui FILE.flac         open FILE.flac in the desktop editor
vinyl-slicer FILE.flac [...] [opts]  analyze files in CLI mode
vinyl-slicer FOLDER [...] [opts]     analyze all audio files in FOLDER (non-recursive)
```

If you drop an audio file or folder on `vinyl-slicer.exe`, it runs in CLI mode with the default outputs (`--cue` and `--markers`). The program replaces existing cut lists and audio files only with `--force`.

The text file with the titles, `<name>-tracks.txt`, is different. Each run writes it, except with `--print`. If the titles differ, for example with `--discogs` or `--names`, the run replaces the file also without `--force`. There is one exception. If the file holds more names than the run has tracks, only `--force` replaces it. A line such as `Track 03` for track 3 is not a name.

Folder arguments scan `.wav`, `.flac`, `.aif`, `.aiff`, `.mp3`, `.ogg`, `.m4a`, `.caf`, and `.mka` files. For other formats that `ffmpeg` supports (such as `.opus` or `.wma`), give the file name directly.

## Output and metadata options

| Option | Description |
| --- | --- |
| `--cue` | Write CUE sheet `<name>.cue` (default when no output flag is set) |
| `--markers` | Write iZotope RX marker list `<name>.txt` (default when no output flag is set) |
| `--llc` | Write LosslessCut project `<name>-proj.llc` |
| `--split DIR` | Export one audio file per track into `DIR` (relative paths resolve next to the source file) |
| `--format flac\|wav\|copy` | Export format for `--split`: `flac` (default), `wav`, or `copy` (stream copy via `ffmpeg`) |
| `--names FILE` | Read track titles (one per line) from `FILE`. The default is `<name>-tracks.txt`, if it exists |
| `--use-saved` | Use the [saved cuts](#saved-cuts-on-the-command-line) beside the recording, not new ones |
| `--discogs REF` | Fetch titles and tags from a Discogs release ID (`25004809`, `[r25004809]`) or URL |
| `--side X` | Select the vinyl sides in the file for `--discogs`: one (`A`) or more (`A+B`). Without this option, the program reads the sides from the file name. If there is no side letter, it uses all tracks. If the release does not have these sides, the program shows a warning and uses all tracks |
| `--print`, `--dry-run` | Print analysis and detected tracks without writing files |
| `--force` | Overwrite existing cut lists and audio files. `<name>-tracks.txt` needs it only if the file holds more names than the run has tracks |
| `--skips` | Also look for skips and thumps and list them as warnings with their times. This option does not write or change anything |
| `--gui` | Open the input file in the desktop editor instead of running headless |
| `--screenshot FILE.png` | Render the demo recording to `FILE.png` and exit (used for automated UI checks) |

## Detection options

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

## Saved cuts on the command line

A normal run finds the pauses again. If the saved cuts differ, it tells you:

```text
Saved cuts not used: 5 tracks, Dec 24 (--use-saved takes them)
```

With `--use-saved`, the run takes the saved cuts for the printed list, the cut lists and `--split`:

```powershell
vinyl-slicer "Artist - Album.flac" --use-saved --split tracks
```

The files give the same things as [in the window](guide.md#open-a-recording-again). `--names` and `--discogs` replace the titles. With `--names`, the run does not read CUE titles. The detection options do not move saved cuts, except the last end from a CUE sheet.

The run also writes the cut lists that are missing. With `--use-saved`, a recording fails if it has no marker list and no CUE sheet. It also fails if no list fits and can be read. The program then continues with the next recording.

The program protects your saved cuts:

- Do not use `--force` without `--use-saved` if you want to keep your cuts. Such a run replaces the cut lists with the cuts that it finds. It then prints `Saved cuts replaced: 5 tracks, Dec 24`.
- A normal run can find a CUE sheet with other cuts and no marker list. It then writes no marker list, because the new list would count first. `--force` writes it.
- With `--use-saved --force`, a marker list that did not give the cuts stays as it is.
- If the marker list is damaged, the run prints `Warning: marker list not readable` and the reason.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | All files processed |
| `1` | One or more files failed to load/export, had no usable saved cuts for `--use-saved`, or Discogs lookup failed |
| `2` | Invalid arguments or no matching audio files found |

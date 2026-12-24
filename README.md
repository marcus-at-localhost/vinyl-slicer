# Vinyl Slicer

[![Latest Release](https://img.shields.io/github/v/release/marcus-at-localhost/vinyl-slicer?label=release)](https://github.com/marcus-at-localhost/vinyl-slicer/releases/latest)
[![Release Build](https://github.com/marcus-at-localhost/vinyl-slicer/actions/workflows/release.yml/badge.svg)](https://github.com/marcus-at-localhost/vinyl-slicer/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Vinyl Slicer cuts vinyl transfers into single, tagged tracks. Open a recording, ideally with both sides of the record in one file, and it finds the pauses between the songs and sets a region for each track. Adjust the regions where needed, load the titles from Discogs, and export.

It's a portable Windows program with a graphical editor and a command line for scripts and batch jobs.

![The Vinyl Slicer window: waveform and spectrum with a numbered region for each track, the track list below, the split settings on the right](docs/window.png)

## Features

- **Finds pauses on noisy vinyl.** Detection adapts to the groove noise of each recording, so crackle and hiss don't hide the gaps. [How it works](docs/guide.md#how-pause-detection-works)
- **Visual editing.** Drag track starts and ends on a waveform, a spectrum or a blend of both, and listen to each transition.
- **Discogs titles and tags.** Paste a release link to fill in the track list. Exported FLAC files get full tags and file names.
- **Splits without re-encoding.** Cut MP3, M4A, Ogg, Opus and FLAC files in their original format (needs [ffmpeg](#optional-ffmpeg)), or export to FLAC or WAV.
- **Skip repair.** Finds spots where the needle jumped back and leaves the repeated part out of FLAC and WAV exports.
- **Cut lists.** Save the cuts as a CUE sheet, iZotope RX marker list or LosslessCut project instead of splitting the file. Saved CUE sheets and marker lists load again with the recording.
- **Command line.** Detect, tag and split single files or whole folders.

Your original recording is never changed.

## Installation

Download `vinyl-slicer.exe` from the [latest release](https://github.com/marcus-at-localhost/vinyl-slicer/releases/latest) and run it. There is no installer.

The program isn't code-signed, so Windows SmartScreen may warn you on the first start. Click **More info**, then **Run anyway**.

### Optional: ffmpeg

WAV, FLAC, AIFF, MP3, M4A/AAC and Ogg Vorbis files open without any extra software. You need `ffmpeg` to split files without re-encoding and to open other formats such as Opus or WMA:

```powershell
winget install "FFmpeg (Essentials Build)"
```

Restart Vinyl Slicer afterwards. You can also put `ffmpeg.exe` in the same folder as `vinyl-slicer.exe`. The [installation guide](docs/installation.md#ffmpeg) has the details.

## Quick start

1. Drag a recording into the window. No recording at hand? Click **Try demo recording**.
2. Check the regions. Drag a flag to move a cut, double-click the waveform to add one, right-click a start flag to remove one.
3. Open **Titles** on the right, paste the Discogs release link and click **Load release**.
4. Click **Export…** for one audio file per track, or **Save cut list** to keep the recording in one piece.

## Command line

```powershell
# Show the detected tracks without writing anything
vinyl-slicer "Artist - Album.flac" --print

# Split into tagged FLAC files in the folder "tracks"
vinyl-slicer "Artist - Album.flac" --discogs 25004809 --split tracks

# The same for the second record of a double album
vinyl-slicer "Artist - Album - Side C+D.flac" --discogs 25004809 --split tracks

# Split an MP3 without re-encoding (needs ffmpeg)
vinyl-slicer "Artist - Album.mp3" --split tracks --format copy

# Write a CUE sheet and an RX marker list for every recording in a folder
vinyl-slicer "D:\Vinyl"
```

All options are in the [command-line reference](docs/command-line.md).

## Documentation

- [User guide](docs/guide.md): editing, skip repair, export, keyboard shortcuts, known limitations
- [Titles and tags](docs/titles-and-tags.md): Discogs and track list files
- [Command line](docs/command-line.md): options and exit codes
- [Installation and settings](docs/installation.md): ffmpeg, updates, where settings are stored
- [Changelog](CHANGELOG.md)

## Development

Vinyl Slicer is written in Rust. Build it with `cargo build --release` and run the tests with `cargo test`. See the [development notes](docs/development.md) for the detection check and the release steps.

Found a bug or a recording that splits badly? [Open an issue](https://github.com/marcus-at-localhost/vinyl-slicer/issues).

## License

[MIT](LICENSE). The program includes the [Inter](https://rsms.me/inter/) font ([SIL Open Font License 1.1](assets/INTER-LICENSE.txt)) and [Phosphor](https://phosphoricons.com/) icons ([MIT](assets/PHOSPHOR-LICENSE.txt)). All license texts are also in the program under **Settings** > **Licenses**.

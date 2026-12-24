# Installation and settings

The [README](../README.md#installation) tells you how to install the program.

## Updating

Close Vinyl Slicer and replace the old `vinyl-slicer.exe` with the new one. SmartScreen can show the warning again.

An update does not change your settings, because they are not in the folder of the program (see [Configuration](#environment-variables-and-local-files)). It also does not change your cut lists and track files. [CHANGELOG.md](../CHANGELOG.md) lists the changes.

## ffmpeg

Vinyl Slicer decodes WAV, FLAC, AIFF, MP3, M4A/AAC, and Ogg Vorbis natively. Install `ffmpeg` only if you need:

- **Additional input formats** such as Opus or WMA.
- **Original-format export** (`Original` in the Export dialog, `--format copy` on the command line), which cuts MP3, M4A, Opus, or FLAC without re-encoding. See [Save and export](guide.md#save-and-export).

### Option A: Download `ffmpeg.exe` from GitHub Releases (portable)

1. Open [GyanD/codexffmpeg Releases](https://github.com/GyanD/codexffmpeg/releases/latest) (or [FFmpeg-Builds Releases](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/latest)).
2. Under **Assets**, download the static 64-bit `.zip` archive:
   - On `GyanD/codexffmpeg`, select **`ffmpeg-...-essentials_build.zip`**. Use a `.7z` archive only if you have 7-Zip. Do not use a `-shared` build, because it needs more `.dll` files.
   - On `FFmpeg-Builds`, select **`ffmpeg-master-latest-win64-gpl.zip`**.
3. Open the `.zip`, open its `bin` folder, and copy **`ffmpeg.exe`** into the same folder as `vinyl-slicer.exe`. You do not need `ffplay.exe` and `ffprobe.exe`.
4. If a recording did not open before, open it again.

You can also keep `ffmpeg.exe` in a different folder and select it one time. There are two ways:

- Click **Choose ffmpeg…** in the message about a recording that needs it.
- Open **Settings** (the gear). Click **Choose…** next to **ffmpeg**, then click **Save settings**.

### Option B: Install via Winget (Windows 10/11)

```powershell
winget install "FFmpeg (Essentials Build)"
```

Then start Vinyl Slicer again (or open a new terminal), because it must read the new `PATH`. Open the recording again.

## Environment variables and local files

| Path or variable | Purpose |
| --- | --- |
| `DISCOGS_TOKEN` | Discogs personal access token. The program reads it from the process or the Windows user/system environment. The window saves it to `HKCU\Environment` |
| `VINYLPIPE_CACHE` | Optional directory override for cached Discogs JSON responses |
| `%LOCALAPPDATA%\vinyl-slicer\discogs-cache\` | Default cache for Discogs release and artist JSON responses |
| `%LOCALAPPDATA%\vinyl-slicer\github-releases.json` | Cached GitHub Releases API response for update checks |
| `%APPDATA%\vinyl-slicer\discogs-tags.txt` | Remembered **Encoded by** and **Rating** |
| `%APPDATA%\vinyl-slicer\window.txt` | The Wave to Spectrum slider and which folding sections are open |
| `%APPDATA%\vinyl-slicer\ffmpeg-path.txt` | Path to a manually selected `ffmpeg.exe` |
| `<name>-faults.txt` beside the recording | Marked faults in iZotope RX marker format. The name column keeps `[remove]` / `[keep]`, the repeat length and the crossfade |
| `%APPDATA%\vinyl-slicer\updates.txt` | Update check preferences (auto-check toggle, last check timestamp, ETag, skipped version) |

## Update checks

When **Check daily** is on in **Settings** (default), the program queries `api.github.com/repos/marcus-at-localhost/vinyl-slicer/releases` in the background. It does this a maximum of one time in 24 hours. Later checks send `If-None-Match` (ETag). If nothing changed, GitHub answers `304 Not Modified`, and the check does not count against the anonymous rate limit.

The program sends only its version, in `User-Agent`. Vinyl Slicer never downloads or installs updates automatically. **Download** opens the GitHub release page in your browser.

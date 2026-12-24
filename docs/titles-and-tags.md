# Titles and tags

## Sidecar track lists (`<name>-tracks.txt`)

If there is a UTF-8 text file `<name>-tracks.txt` next to `<name>.flac`, Vinyl Slicer automatically loads its lines as track titles:

```text
01. Walking In Jerusalem
02. The Glory Road
03. I'll Live On
```

The program reads the lines as follows:

- It removes track numbers (`01.`, `1)`, `01 `) and `-` at the start of a line.
- It ignores empty lines.
- It ignores all text after a tab character, such as a track duration.

**Save cut list** writes the titles back to `<name>-tracks.txt`. Some titles need numbered lines, for example a title that starts with a number or a dash. Empty titles, or titles with a space at an end, need the first line `# Vinyl Slicer: exact titles`. After that line, the program reads the text behind each number without changes.

## Discogs integration

In the **Titles** panel (or with `--discogs`), enter a release ID or paste a `discogs.com/release/...` URL:

- **Sides in the file.** The program reads the sides from the file name:
  - No side letter: the tracks of all sides.
  - One side, such as `Side B`, `Seite B`, `- B`, `_B`, or `(B)`: the tracks of that side.
  - More than one side, such as `Side A+B`, `Side A & B`, `Side AB`, `Seite A und B`, or `(C+D)`: the tracks of these sides. The letters must follow each other in the alphabet.

  You can change the sides with **Sides in file** or, on the command line, with `--side`.
- **Track count check.** If the detected track count differs from the Discogs track list, **Split into N** splits the recording again for that number.
- **Metadata and filenames.** The file name of an exported track is `[disc.]NN - Artist - Title.<ext>`. **Album folder** in the Export dialog adds an `Artist\Artist - Year - Album` subfolder. WAV files get the Discogs file names, but no tags. FLAC and `Original` (stream copy) files get these tags:
  - `ALBUM`, `ALBUMARTIST`, `ARTIST`, `TITLE`, `DATE`
  - `TRACKNUMBER` (continuous across sides), `DISCNUMBER`
  - `ORGANIZATION`, `GENRE`, `STYLE`, `DISCOGS_*`
- **Own fields.** Titles that you type in the track list replace the Discogs titles. Set **Encoded by** and **Rating** under **Your own tags**. The program remembers them.

### Getting a Discogs personal access token

Discogs works without a token, but with a lower limit of 25 requests/minute. A free personal access token increases the limit to 60 requests/minute. It prevents pauses for albums with many artists and for CLI runs with many files. To get a token:

1. Sign in to (or create) a free account at [discogs.com](https://www.discogs.com/).
2. Open [Discogs Developer Settings](https://www.discogs.com/settings/developers) (also **Get a token** in **Settings**, while no token is there).
3. Click **Generate new token**. Do **not** click "Create an App" and do not enter OAuth details. A personal access token is sufficient.
4. Copy the generated token string.
5. **In the window:** open **Settings** (the gear), paste the token into **Discogs token**, and click **Save settings**. The program stores it as `DISCOGS_TOKEN` in your Windows user environment (`HKCU\Environment`). The window and the command line both use it. The field never shows the stored token. To delete the token, click **Remove token**, then **Save settings**. You cannot change a token here if you set it outside the program.
6. **From PowerShell (without opening the window):**
   ```powershell
   [Environment]::SetEnvironmentVariable("DISCOGS_TOKEN", "paste_your_token_here", "User")
   ```
   Then open a new terminal window. For the current session only, set `$env:DISCOGS_TOKEN = "paste_your_token_here"`.

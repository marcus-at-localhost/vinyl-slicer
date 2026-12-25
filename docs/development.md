# Development

## Build from source

Requires [Rust](https://www.rust-lang.org/) 1.95 or newer.

```powershell
cargo build --release
```

Cargo writes the binary to `target/release/vinyl-slicer.exe`. On Windows, `build-release.cmd` also copies the finished program to `dist/vinyl-slicer.exe`.

If you only need the published program, a local release build is not necessary. `get-release.cmd` downloads the newest release to `dist/vinyl-slicer.exe` and compares its SHA-256 checksum with the value from GitHub.

### Old build output

Cargo keeps the program and the test program of each version. This output becomes many gigabytes. Remove it with this script:

```powershell
powershell -ExecutionPolicy Bypass -File clean-builds.ps1
```

`build-debug.cmd` and `build-release.cmd` start the script after a successful build. The script does these steps:

- It keeps the newest program and the newest test program, so the next build is fast.
- It removes all of `target` if that folder is larger than 8 GB. The next build then compiles all libraries again.
- It removes temporary folders of the tests that are older than one day.

The script does not touch `dist`. Add `-WhatIf` to see the folders before you remove them.

## Tests

Run the test suite:

```powershell
cargo test
```

The design rules of the window are in [docs/DESIGN.md](DESIGN.md), its code in [docs/ui-code.md](ui-code.md). The main dependencies are:

- `eframe`/`egui`: UI
- `cpal`: playback
- `symphonia`: native audio decoding
- `hound`: WAV
- `flacenc`: FLAC
- `rfd`: file dialogs
- `ureq`: Discogs and GitHub API with native OS TLS
- `png`: headless screenshots

## Detection regression check

If you change `src/detect.rs`, compare the detection accuracy before and after your change. Use a folder of recordings with reference iZotope RX marker files (`<name>.txt`):

```powershell
vinyl-slicer FOLDER --print
```

If `<name>.txt` exists beside an audio file, a run without `--use-saved` prints the start and end deviations of each track (`Start vs RX`, `End vs RX`). It also prints a summary for all recordings:

- the recordings with the exact track count
- the starts and ends within ±1.5 s
- the mean deviation

Compare the totals with the baseline before you commit a detection change.

## Cutting a release

1. Update `version` in `Cargo.toml` (used by the window title and update checker).
2. Move the entries from `## [Unreleased]` in [CHANGELOG.md](../CHANGELOG.md) into `## [X.Y.Z] - YYYY-MM-DD`. Update the comparison links. `cargo test` makes sure that `CHANGELOG.md` has a section with text for the version in `Cargo.toml`.
3. Run `cargo build` to update `Cargo.lock`, then commit.
4. Start `publish.cmd`. It needs the [GitHub CLI](https://cli.github.com/) (`gh`) with a login.

`publish.cmd` examines the version and asks before it publishes. Then it does these steps:

1. It runs the tests.
2. It sets the annotated tag `vX.Y.Z` and pushes `main` and the tag.
3. It waits for the GitHub run and makes sure that the release has `vinyl-slicer.exe`.
4. It downloads the program to `dist`.

If the script stops too early, start it again. It continues with the same version. `publish.ps1` does the same without the question.

A push to `main` that changes `Cargo.toml`, `Cargo.lock` or the workflow also starts the workflow. That run fills the build cache for the next tag and publishes nothing.

Pushing a `v*` tag triggers [`.github/workflows/release.yml`](https://github.com/marcus-at-localhost/vinyl-slicer/blob/main/.github/workflows/release.yml), which does these steps:

1. It runs the tests.
2. It builds `vinyl-slicer.exe`.
3. It uses the applicable `CHANGELOG.md` section as release notes.
4. It publishes `vinyl-slicer.exe` to GitHub Releases.

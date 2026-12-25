# Vinyl Slicer contributor instructions

Read `E:\WEB\AGENTS\AGENTS-GLOBAL.md` when available.

User-facing text is US English: the window, command line, README, user docs, and changelog.

## Documentation and comments

Write all documentation and all code comments in ASD-STE100 Simplified
Technical English (STE), with US spelling.

- Use the active voice and simple tenses: present, past, future.
- Use a maximum of 20 words in an instruction and 25 words in a description.
- Put one idea in each sentence. Use a vertical list for complex text.
- Use a maximum of 6 sentences in a paragraph.
- Use one word for one meaning. Follow "Words" in
  [docs/DESIGN.md](docs/DESIGN.md#words) for the terms of the program.
- Do not use idioms, slang, contractions or semicolons.
- Start a warning with a clear command or condition.
- Keep technical names exact: code, file names, labels, options, messages.

This rule applies to new text and to text that you change. It does not apply
to the text in the window, which follows DESIGN.md, or to README.md. Do not rewrite the
changelog of a published version, a license or a quotation.

README.md is for a person who sees the project for the first time. Write it in
natural, plain English. Keep it short: what the program does, its features,
installation, quick start and links. Put all details in the user docs, and
state each detail in one file only:

- `docs/guide.md`: the window, export, cut lists, detection, limitations
- `docs/titles-and-tags.md`: Discogs and track list files
- `docs/command-line.md`: options and exit codes
- `docs/installation.md`: ffmpeg, updates, stored settings
- `docs/development.md`: build, tests, detection check, releases

Keep the README heading "Optional: ffmpeg". The program links to it.

In all user-facing text, the opened file is a "recording". It can hold one side
or the full record. Use "side" only for a side of the record.

Required before any UI change: read [docs/DESIGN.md](docs/DESIGN.md) and follow
it. It covers text, layout, controls, colors and keyboard use.
[docs/ui-code.md](docs/ui-code.md) describes the code of the window, the mouse
and edit rules, and the check screenshots. If the two files differ, obey
DESIGN.md.

Do not change audio or command-line behavior during presentation
work. Look at each important UI change on the screen. Report the checks that
you did not run.

If the UI changed, refresh the screenshots in `docs/` from the demo side before
publishing. When a release adds a new feature, add more pictures only
if the text alone does not make the feature clear.

Use the detection regression procedure in docs/development.md before and after detection
changes. Never terminate the user's running app to replace a locked executable.

Never commit credentials, tokens, local toolchain paths, build output, or
personal audio files. Keep `.gitignore` covering them. The repository is public.

## Local program

Cargo writes workshop builds to `target/debug` (fast to compile) and
`target/release` (optimized). The finished local program is
`dist/vinyl-slicer.exe`. After you publish a version, run `get-release.ps1`. It
downloads the exe of the newest release to `dist`. Do not make a local release
build for this. Use `build-release.cmd` only if the user wants an optimized
program with changes that are not published. If the file in `dist` is locked,
tell the user and do not stop the running app.

`build-release.cmd` and `build-debug.cmd` also start `clean-builds.ps1`. If you
use `cargo` directly, start that script when the work is finished. It removes
old builds and old temporary folders of the tests.

## Versions and pushes

Commit finished work, push `main` to `origin`, and publish a new version
without asking each time.

- Use the next patch number (`0.2.1`) for a fix or a small change.
- Use the next minor number (`0.3.0`) for a new feature or a new look.
- Push a change to the text files only without a new version.
- Record every change to the program under `## [Unreleased]` in `CHANGELOG.md`
  (Keep a Changelog: Added / Changed / Fixed / Removed), in plain words for
  the person using the program. They become the text of the GitHub release.
- To publish a version:
  1. Set the number in the `version` line of `Cargo.toml`. The window title and
     the update check read it there.
  2. Change `## [Unreleased]` in the changelog to `## [X.Y.Z] - YYYY-MM-DD`.
  3. Put an empty `## [Unreleased]` above it.
  4. Update the compare links at the bottom.
  5. Run `cargo build` to update `Cargo.lock`. If a library changed, also run
     `python -I assets/collect-licenses.py`.
  6. Run `cargo test`. It fails if the version has no changelog section.
  7. Commit the change.
  8. Set an annotated tag `vX.Y.Z` with the message "Vinyl Slicer vX.Y.Z".
  9. Push `main` and the tag.
- `release.yml` then builds `vinyl-slicer.exe`. It uses the changelog
  section of the version as release text and attaches both to a GitHub release.
- Never mark a release as pre-release or draft, unless users must not get it.
  The update check ignores such releases.
- Never publish a version whose build or tests failed. Say in the summary which
  number was published and what it changes.
- After publishing, check that the "Release" run succeeded and that the release
  carries `vinyl-slicer.exe` before calling the version published:
  `https://api.github.com/repos/marcus-at-localhost/vinyl-slicer/releases` and
  `.../actions/runs`. If the API cannot be reached, ask the user to look at the
  Releases page. Then run `get-release.ps1` to update `dist`.

## Commit messages

Every agent writes the message the same way. English. Plain words. The tool
that wrote the commit stays out of the subject and the body.

The subject starts with a type and a colon. Refined GitHub draws that type as
a label on the commit list. Only these types get a label, written in
lowercase: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`,
`build`, `ci`, `chore`, `revert`. A word outside that list, such as `README:`,
stays ordinary text.

```
feat: check for updates (0.4.0)

- What a person using the program would notice.
- What the next agent needs: files, tests, a limit.

Version 0.4.0.
```

- `feat` is a new feature or a new look (the next minor number). `fix` is a
  fix or a small change (the next patch number). `docs` is text only and gets
  no version. `style` means formatting of the code, not the
  look of the program.
- An optional scope sits in parentheses and gets its own label:
  `docs(readme): LosslessCut loads the -proj.llc project file itself`.
- A blank line, then the body. Dash bullets when there are several points.
  First what the person would notice, then the files and tests.
- A published version ends the body with `Version X.Y.Z.` A text-only commit
  ends with `Text only; the program and its version (X.Y.Z) are unchanged.`
- One commit per finished change. Never put credentials, tokens, local paths
  or personal files in the message.
- Write the message to a temporary file. Commit with `git commit -F` and that
  file, because PowerShell can damage the line breaks.
- The tool can add a `Co-authored-by` trailer. The trailer does not replace the
  body.

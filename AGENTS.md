# Vinyl Slicer contributor instructions

Read `E:\WEB\AGENTS\AGENTS-GLOBAL.md` when available.

User-facing text is US English: the window, command line, README, and changelog.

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
to the text in the window, which follows DESIGN.md. Do not rewrite the
changelog of a published version, a license or a quotation.

Required before any UI change: read [docs/DESIGN.md](docs/DESIGN.md) and follow
it. It covers text, layout, controls, colors and keyboard use.
[docs/ui-code.md](docs/ui-code.md) describes the code behind the window,
the mouse and edit rules, and the check screenshots. Where the two differ,
DESIGN.md wins. Keep audio and command-line behavior unchanged during presentation work. Inspect
meaningful UI changes visually and report checks that were not run.

If the UI changed, refresh the README screenshots from the demo side before
publishing. When a release adds a new feature, add extra README pictures only
if the feature is hard to follow from text alone.

Use the detection regression procedure in README.md before and after detection
changes. Never terminate the user's running app to replace a locked executable.

Never commit credentials, tokens, local toolchain paths, build output, or
personal audio files. Keep `.gitignore` covering them. The repository is public.

## Local program

Cargo writes workshop builds to `target/debug` (fast to compile) and
`target/release` (optimized). The finished local program is
`dist/vinyl-slicer.exe`. After a successful release build, copy the optimized
exe there; `build-release.cmd` does this. If that file is locked, say so and
leave the running app alone.

## Versions and pushes

Commit finished work, push `main` to `origin`, and publish a new version
without asking each time.

- Next patch number (`0.2.1`) for a fix or a small change; next minor number
  (`0.3.0`) for a new feature or a new look. A change to the text files only
  is pushed without a version.
- Record every change to the program under `## [Unreleased]` in `CHANGELOG.md`
  (Keep a Changelog: Added / Changed / Fixed / Removed), in plain words for
  the person using the program. They become the text of the GitHub release.
- To publish: set the number in the `version` line of `Cargo.toml` (the window
  title and the update check take it from there), turn `## [Unreleased]` into
  `## [X.Y.Z] - YYYY-MM-DD` (keep an empty `## [Unreleased]` above it and update
  the compare links at the bottom), run `cargo build` so `Cargo.lock` follows,
  run `cargo test` (it fails when the version has no changelog section), commit,
  set an annotated tag `vX.Y.Z` ("Vinyl Slicer vX.Y.Z") and push `main` and the
  tag. `release.yml` then builds `vinyl-slicer-windows.zip`, takes the version's
  changelog section as release text and attaches both to a GitHub release. Never
  mark a release as pre-release or draft unless it must not reach the people
  using the program: the update check ignores those.
- Never publish a version whose build or tests failed. Say in the summary which
  number was published and what it changes.
- After publishing, check that the "Release" run succeeded and that the release
  carries `vinyl-slicer-windows.zip` before calling the version published:
  `https://api.github.com/repos/marcus-at-localhost/vinyl-slicer/releases` and
  `.../actions/runs`. If the API cannot be reached, ask the user to look at the
  Releases page.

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
  fix or a small change (the next patch number). `docs` is text only and is
  pushed without a version. `style` means formatting of the code, not the
  look of the program.
- An optional scope sits in parentheses and gets its own label:
  `docs(readme): LosslessCut loads the -proj.llc project file itself`.
- A blank line, then the body. Dash bullets when there are several points.
  First what the person would notice, then the files and tests.
- A published version ends the body with `Version X.Y.Z.` A text-only commit
  ends with `Text only; the program and its version (X.Y.Z) are unchanged.`
- One commit per finished change. Never put credentials, tokens, local paths
  or personal files in the message.
- Write the message to a temporary file and commit with `git commit -F` that
  file, so the line breaks survive PowerShell. A `Co-authored-by` trailer the
  tool adds is fine; it does not replace the body.

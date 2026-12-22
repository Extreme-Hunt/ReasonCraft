# Review fixes (2026-12-22)

> Executed subagent-driven, one task at a time, each followed by a task review. Paths are under `app/reasoncraft/src/` unless they start with another top folder.

**Goal:** fix every finding of the full code and UI review of 2026-12-22 (made at `6bd5326`).

**Spec:** the findings themselves, stated per task. No separate spec.

## Global Constraints

- `AGENTS.md` holds: `-j 4`; no OS input, no system clipboard, no real profile; no network; files under about 400 lines; colours from theme tokens; clean room; never publish or push.
- Every UI string goes into `en.ftl` and `nl.ftl` together, every help change into `help/en/` and `help/nl/`. Dutch: informal "je", terms of `docs/glossary-nl.md`.
- A bug fix gets a test that fails without it. Existing tests are not deleted, weakened or ignored; a test that asserts behaviour this plan changes on purpose is updated to the new behaviour, and the report names it.
- A choice someone could take for a bug gets a ruling in `docs/rulings.md`, under "Made in the review fixes (2026-12)", numbered `RF-<task>-<n>`. User-visible changes get a line in `CHANGELOG.md` under `## [Unreleased]`.
- No new dependency unless the task names it. No drive-by refactoring.
- Line numbers are from the review and may have moved: find the code by its description. If a finding turns out to be wrong, show the evidence in the report instead of changing code for it.

## Task 1: Core data integrity

Files: `crates/reasoncraft_core/src/{edit/fragment.rs,edit,file/*,model.rs,package.rs}`, `actions/clipboard.rs`.

1. **Critical.** Pasting a copied *parked claim* (Argdown import makes one for each extra top-level statement) under the root claim, a premise or a category gives a map that saves but does not reopen ("damaged: … cannot be under box …"). `Fragment::new_item()` calls a claim a `Note`. Rule: a claim pasted onto a claim, premise or card becomes the premise of a new reason card, its children kept where the structure rules allow; under a category it becomes a category if its children allow that, otherwise paste is not allowed there; with nothing selected it stays a parked claim. `can_paste` agrees with what paste does. Cut then paste loses nothing.
   Tests: paste a parked claim (with and without cards under it) under each kind of parent; `validate()` holds and save then open gives the same map; an app-level test importing `[A]: …\n\n[B]: …`.
2. `save_package` and `save_package_private` run `validate()` first. An invalid document is refused by `save_package` with a `FileError` whose message (both languages) says the map has an internal fault and the file was not changed. The recovery writer must still write what it can: recovery data must never be lost to this check.
3. Non-finite or non-positive `aspect` and `width` values of images are replaced by sane values on open (`"aspect": 1e300` is written as `null` and then does not reopen).
4. Two unknown zip entries that decode to the same name make every save fail ("Duplicate filename"): on open keep the first, drop later ones and set `cut_on_open`.
5. An image whose bytes do not match its hash is dropped silently: set `cut_on_open`. An image entry of the file that no known field references is kept through open and save, as it may belong to a newer version's field.
6. `atomic_write` fails for a 245-character file name because the temporary name is longer: use a short temporary name in the same folder.
7. `mailto:a%0Abcc:x@y`: refuse percent-encoded control characters in mail addresses and headers.
8. Remove `EditError::LastPremiseOfRoot` (never constructed) and correct ruling B5-3's mention.
9. `refused_relations_at_depth_are_linear` compares two sizes instead of a fixed 1 s limit.

## Task 2: Window close, hidden window, several tabs

Files: `app.rs`, `app/`, `file_ops.rs`, `file_ops/save_job.rs`, `recovery*`, `instance*`.

1. **Critical.** eframe 0.37 calls only `App::logic` while the window is minimised or hidden, so a close from the taskbar skips the unsaved-changes prompt, autosave stops, and files handed over wait and open a second window. Implement `eframe::App::logic` with the job polls, `instance::poll`, the recovery tick and close handling; what is moved runs once per frame, not twice, when `ui` also runs. On a close request with unsaved work (or saves, exports or prepared images pending): send `CancelClose`, un-minimise and focus the window, queue `CloseWindow`. With nothing unsaved the close goes through and recovery shuts down as for a normal exit. A handed-over file un-minimises the window. egui's input time stands still while hidden: time autosave with `Instant` (tests need a way to set the clock).
   Read `eframe-0.37.0/src/epi.rs` and `native/epi_integration.rs` in the cargo registry first. Test `logic` directly with an `egui::Context::run_logic`-style harness.
2. Closing the window with several tabs: while a later tab is being saved the user can still edit an earlier one, and `ask_from(i + 1)` never looks back, so that edit is lost. Look at all tabs again before the window goes, skipping only tabs discarded at the revision they still have.

## Task 3: Settings, recovery and handover robustness

Files: `settings*`, `settings_store.rs`, `recovery/*`, `instance*`, `file_ops/open_job.rs`, `file_ops/open.rs`, `settings/recent.rs`, `jobs.rs`.

1. An unreadable settings file is silently replaced by defaults, and the personal dictionary goes with it. Keep the unreadable file beside it as `<name>.bad`, tell the user in the status bar, and keep the personal dictionary in a file of its own written with `atomic_write`, migrated from the settings once. One field of a wrong type costs that field only.
2. The recovery metadata cannot be written when a path is not valid Unicode or a modification time is before 1970, so that map is never autosaved. Store both losslessly (or `None` when that is impossible); old metadata still loads.
3. A recovery copy with missing or unreadable metadata is offered under a fallback title instead of staying hidden on disk for ever.
4. A panic in the recovery worker ends autosave unnoticed and leaves `busy()` true: catch it as `jobs.rs` does, report a failed send.
5. Read a file's modification time from the open handle before its content (`open_job.rs`), so a change in between is noticed.
6. The Windows pipe server ignores its read timeout: a stalled client may hold it for at most 2 s. Correct the comment.
7. No `canonicalize` or other disk access on the UI thread when an open file is activated again or a tab is restored.

## Task 4: Crash diagnosis

New `crash_log.rs`. A panic hook writes version, OS, architecture, thread, location, the panic message only when it is a static string, and a backtrace to `crash.log` in the recovery folder's parent (user-only permissions, at most 256 KB, newest kept). Never map text, file names or paths: strip the user's home folder from backtraces. It runs the previous hook too. A renderer failure after the window opened writes the same and shows a message box through `rfd`. `jobs.rs` records a worker's panic there. The next start after a crash says in the status bar where the log is; About gets **Open log folder**. README, SECURITY.md and the bug template mention the file. Tests: content, cap, stripping, no message for non-static text.

## Task 5: Canvas and editing correctness

Files: `canvas/*`, `actions/*`, `shell/text_panel/snippets.rs`.

1. **High.** Esc during a drag performs the drop (`canvas/drag.rs`: egui reports `drag_stopped()` on Esc). Drop only when the primary button was released; Esc cancels and leaves the map unchanged. The same for reordering snippets, and check the building panel's and snippet chip's drags. Tests: Esc with the button still down, then its release.
2. Limit the inline editor (`canvas/editor.rs`) to `MAX_BOX_CHARS` and the comment field to a sane limit with `char_limit`, keeping the "text was cut" note, so pasting 10 MB does not lay it all out first. Check the snippet and essay fields too.
3. Pasting more than 50,000 characters onto the map shows the "text was cut" note like typing does.
4. The inline editor's undo history is cleared when an edit session starts.
5. Paste that is enabled but refused (a reason card with a category selected) says why in the status bar.
6. `is_enabled` for moves clones the whole document every frame: add a non-mutating `can_move` to core that agrees with `move_item` (property test over random documents).
7. One `DocTab::selected_box` and one `Layout::item_rect` instead of the copies; move comment presets and link helpers so `actions` no longer imports from `canvas::comments` or `shell::link_modal`.

## Task 6: Speed on large maps

Files: `scene/*`, `canvas/{paint,minimap,measure}.rs`, core `connector/stagger.rs`, `argdown/titles.rs`.

1. Elbow connectors: `levels()` is quadratic and runs every frame. Cache the turns with the layout and make the pass near-linear; the drawing stays the same.
2. Box text is laid out though it is too small to be drawn: skip `fonts.rows()` when the font is under the drawing limit (screen scenes only).
3. Links are validated for every box each frame before culling: cull first, or cache per revision.
4. `marks_leads` measures every box each frame with numbers on: visible boxes only.
5. The minimap is tessellated anew each frame: cache its shapes or mesh.
6. The measure cache clears itself above 20,000 texts shared by all tabs: evict by age instead.
7. Argdown titles: `unique()` restarts at 2 for every box (26 s for 16,000 boxes with the same text). Keep the next suffix per base; the titles stay the same.
   Tests compare work counts or two sizes, never fixed times.

## Task 7: Export

Files: `export/*`, core `argdown/*`, `docs/argdown.md`.

1. An image used by many boxes is embedded once per use. Embed each once (`<defs>`/`<use>` if usvg, svg2pdf and common viewers draw it; otherwise cap the total) and refuse, with a clear error, when embedded images pass 512 MiB. Check the PNG size before building the SVG.
2. Copy as image holds the clipboard lock while rendering, so Paste freezes the window: render first, lock after.
3. Word outline indentation stops at 15 levels.
4. Exports to the same path run in order: the later request wins.
5. The PDF page-limit detail is translated.
6. A lone CR in text cannot start a new Markdown line.
7. Maps nested over 64 deep, over 5,000 boxes or over 2 MiB export to Argdown the app then refuses. Raise the nesting limit for relation lines to `MAX_DEPTH` if parsing stays iterative; for what is still not importable, say so after the export. Correct `docs/argdown.md`.
8. PDF and print orientation: add **Automatic**, the new default, which takes landscape for maps wider than tall. Saved choices are kept.
9. README and SECURITY say that print files stay in the temporary folder for up to a day.

## Task 8: Spelling

Files: `crates/reasoncraft_spell/*`, `spell/*`, `actions/meta.rs`, `shell/backstage/*`.

1. British English: bundle the en-GB dictionary of https://github.com/wooorm/dictionaries (the source of the others), unmodified with its licence, entry in `THIRD-PARTY.md` and About › Licences. An English word is right when either dictionary has it; suggestions come from both, without doubles. If its licence is not on `deny.toml`'s list, stop and report. Say so in the languages help page.
2. File → Settings lists the personal dictionary with **Remove** per word. Removal must survive merging settings from another copy (`settings_store.rs`).
3. Changing the document language restarts the spelling pass.
4. Combining marks and soft hyphens belong to the word; look it up normalised to NFC without soft hyphens. Replacing still covers the original range.
5. Words in other scripts than Latin, and bare domains, are not checked.
6. `nl-NL` in a file is checked as Dutch.

## Task 9: Shell behaviour and accessibility

Files: `shell/*`, `canvas/input.rs`, `a11y.rs`, `help/`, `i18n/`.

1. The Essay tab names role and rating in words, visible and for screen readers; Outline rows name their rating.
2. Ctrl+F or Ctrl+H on the find bar selects the old query.
3. Notes about data safety (autosave off, content cut on open) stay until dismissed; all notes get a tooltip with the full text.
4. Undo and redo work while a button or list row has the focus (not in text fields).
5. Margin and page-scale fields have full accessible names; an accessibility test opens the PDF and Page setup dialogs.
6. Snippets get **Move up** and **Move down**, by keyboard too.
7. Only real toggles are announced as toggles.
8. An invalid snippet link stays in its field, with the hint, until corrected.
9. "No problems found" is only said when every check is on and nothing is ignored; otherwise say what was left out.
10. F1 help wording matches what it does; `evaluate.clear_map` has one tooltip; `nl.ftl` uses "woordenboek" throughout and its header does not cite a task report.
11. English says "hints" wherever Dutch says "tips" (status bar, Check tab, tooltips, help).

## Task 10: Visual design

Files: `theme.rs`, `canvas/{mod,camera,plus}`, `shell/*`, core `examples/*`. Load the `flawless-ui-ux` skill first. Render before and after with an `egui_kittest` harness (feature `wgpu`) in a scratch copy, not in the repo, and look at the results.

1. Opening a map fits it, but never below 75 %: when it does not fit, the main claim is centred horizontally near the top (for the layout direction in use). Fit and Fit selection still show everything.
2. Selected choices and toggles have at least 4.5:1 text contrast in both themes (now 3.4 and 3.7); add the pair to the theme tests.
3. Dialog buttons have one order everywhere: the confirming button first, Cancel last at the right edge, as Save changes has it. Export, Page setup and Link follow. The default button is visibly primary (accent), not grey.
4. The + button never covers the selected box's text, at any zoom.
5. Unselected choices and toggles have a visible edge; text fields in the light theme are white with an edge, not grey.
6. The Building panel starts closed when the window is under 1100 points wide. A user's own choice during the session stands.
7. Buttons, toggles, tabs' close buttons and the theme button are at least 24 points high (the ribbon's stacked rows too, within the present ribbon height if possible).
8. Backstage commands that open a dialog all end in "…".
9. The stray line through the status bar under the Text panel's edge at 200 % in a small window (683×384 points) is gone.
10. The two example maps give no hints of their own, in both languages, by better wording rather than by ignoring hints.

## Task 11: Fonts for other scripts

egui's fonts have no Chinese, Japanese, Korean, Hebrew, Arabic, Thai or Devanagari. When text holds a character no loaded font has, look for a system font that has it (`fontdb`, already in the tree through `resvg`), on a worker, and add it as a fallback for the screen and for PNG, SVG and PDF exports alike; measure caches follow. egui does no right-to-left shaping: document that limit in README and the languages help. No system font: nothing changes. Tests use a small test font, not the machine's.

## Task 12: Toolchain, CI, packaging, docs

Files: `.github/workflows/ci.yml`, `packaging/*`, `README.md`, `CONTRIBUTING.md`, `docs/*`, `Cargo.lock`, `deny.toml`.

1. CI also builds and tests with `x86_64-pc-windows-gnu`; workflow actions stay pinned by SHA.
2. README and CONTRIBUTING name the build tools: MSVC build tools, or for GNU a MinGW-w64 with `windres`. Releases are MSVC, because only that exe gets `/DEPENDENTLOADFLAG`. `docs/release.md` says how to use MSVC from a GNU host.
3. `pe-checks.ps1` also refuses `msvcrt.dll`.
4. A weekly scheduled `cargo deny check`.
5. `cargo update -p` for the yanked `serde`, `serde_core`, `serde_derive` and `pin-project-lite`; `yanked = "deny"`; refresh `crates.txt`.
6. Reproducible Linux packages: the build date is the commit's date, tar with sorted names and fixed times and owners.
7. `CHANGELOG.md` and `docs/todo.md` state truthfully that the 0.1.0 and 0.2.0 files were rebuilt on 2026-12-21 and have no provenance attestation. No release or tag is touched.

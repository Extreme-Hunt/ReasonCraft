# Open items from docs/todo.md — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Close every open item in `docs/todo.md` that needs neither money nor a Mac: signing/notarization, the macOS items and the owner's Dutch glossary review stay open.

**Architecture:** Thirteen independent fixes on branch `fix/open-items`, one commit each (a task may be several commits), in an order where the only dependency is Task 11 on Task 10. Each task ships its own tests, strings (en + nl), ruling and todo tick.

**Tech Stack:** Rust 2024, egui/eframe 0.37, egui_kittest, accesskit, fluent-bundle 0.16, IndexMap, PowerShell/WiX packaging, GitHub Actions.

**Spec:** `docs/todo.md` (Open section) and the rulings it cites in `docs/rulings.md` (RR-2, B6-5, B7-8, PK-1). Design notes per item came from four read-only investigations on 2026-11-29; the decisions they made are recorded in each task below.

## Global Constraints

- Builds and tests always with `-j 4`.
- Every UI string in `app/reasoncraft/i18n/en.ftl` and `nl.ftl` together; Dutch informal "je", terms from `docs/glossary-nl.md`.
- Files under about 400 lines; colours from theme tokens; comments say what and why, never which plan.
- Never inject OS keyboard/mouse input or touch the real clipboard, settings, recovery files or registry; tests that start the exe set `REASONCRAFT_PROFILE_DIR` and kill on timeout.
- A deliberate choice gets a ruling in `docs/rulings.md`, in a new section "Made in the open-items pass (2026-11)", ids `OI-n`.
- New dependency licences must be on the `deny.toml` list; after dependency changes run `cargo deny check` and `cargo xtask notices`.
- Gate per task (crates touched) and for the branch (whole workspace): `cargo fmt --check`, `cargo clippy --workspace --all-targets -j 4 -- -D warnings`, `cargo test --workspace -j 4`, `cargo check --workspace --release --all-targets -j 4`, `cargo deny check`.

## Review Focus

1. **Stale layout cache** — any code path that changes `tab.doc` without `bump_revision()` draws an old map. Task 8 audits direct `tab.doc` mutations and adds an equality test (cached layout == fresh layout after an edit).
2. **A file opened twice or over restored work** — two Opens of one file, or an open landing after Recover restored that file, must give one tab and never overwrite restored edits (Task 10 tests both).
3. **Close racing a handover** — close requested while a forwarded file waits or is still being read must not lose the file (Task 11, three tests).
4. **Recovery files written by the chrono build** must still load after the jiff switch (Task 5, fixture test).
5. **Big maps** — 500+ boxes must stay responsive with every item in the screen-reader tree (Task 9 test with 500 boxes; access names cached per revision).

---

### Task 1: Split `shell/icons/mod.rs` (401 lines)

**Files:** Create `app/reasoncraft/src/shell/icons/file.rs`; Modify `app/reasoncraft/src/shell/icons/mod.rs` (arms `Icon::New` … `Icon::Copy`, lines ~133–207).

- [ ] Move those arms into `pub(super) fn paint(pen: &Pen, icon: Icon, fg: Color32, t: &Tokens)` in `file.rs` (same shape as `icons/find.rs`); dispatch `Icon::New | … | Icon::Copy => file::paint(&pen, icon, fg, t)`.
- [ ] Existing icon tests pass unchanged; `wc -l` of mod.rs ≤ 340.
- [ ] Todo: drop the "Split files" item. Commit `refactor(icons): move the file and clipboard icons to their own module`.

### Task 2: Linear branch delete

**Files:** Modify `crates/reasoncraft_core/src/edit/move_remove.rs:155-165`, `crates/reasoncraft_core/src/essay/mod.rs:239-243`; Test `crates/reasoncraft_core/src/edit/tests.rs`, Create `crates/reasoncraft_core/tests/remove_scale.rs`.

- [ ] Test `remove_branch_keeps_survivor_order`: `sample_iot_like(300)`, remove the root's first card as a branch; `boxes.keys()`/`cards.keys()` equal the originals minus the branch in original order; `ignored_hints` and `essay.unplaced` equal a reference built by removing one item at a time. (Passes before and after — it pins equivalence.)
- [ ] Timing test `deleting_a_huge_branch_is_linear` (`#[ignore = "timing: run in release"]`): `deep_chain(100_000)`, remove the root's first child as a branch in < 1 s, `boxes.len() == 1`. Run in release: FAIL (times out) before.
- [ ] Implement: collect `doomed` into a `HashSet<Item>`, then one `retain` each on `ignored_hints`, `boxes`, `cards`; salvage builds unplaced notes in `doomed` order with `get`, then one `paragraphs.retain`.
- [ ] Both tests pass (`cargo test -p reasoncraft_core --release -j 4 -- --ignored deleting_a_huge_branch`). Todo tick. Commit `perf(edit): delete a branch in one pass`.

### Task 3: Recent paths without `\\?\UNC`

**Files:** Modify `app/reasoncraft/Cargo.toml` (`dunce = "1"`, already in Cargo.lock via `open`), `app/reasoncraft/src/settings.rs:319-332` (`recent_form`) and `push_recent`.

- [ ] `#[cfg(windows)]` test `unc_paths_lose_the_verbatim_prefix` on new `fn plain(p: &Path) -> PathBuf`: `\\?\UNC\srv\share\m\a.rcraft` → `\\srv\share\m\a.rcraft`, `\\?\C:\x` → `C:\x`; and `push_recent` replaces (not duplicates) a stored verbatim entry for the same file.
- [ ] Implement `plain` with `dunce::simplified`; use it in `recent_form` and when comparing in `push_recent`.
- [ ] `cargo deny check`, `cargo xtask notices` (expect no change). Commit `fix(recent): show network paths without the verbatim prefix`.

### Task 4: Profile warning visible in the GUI

**Files:** Modify `app/reasoncraft/src/profile.rs:29-41`, `app/reasoncraft/src/main.rs`, i18n.

- [ ] `Profile` gets `pub ignored: Option<OsString>` (set when the value is non-empty and not absolute); extend `unset_empty_or_relative_keeps_the_defaults` to assert it.
- [ ] Test `a_relative_profile_says_so_in_the_status_bar`: `new_for_test`, `profile::announce`, `status_note` contains the value and `REASONCRAFT_PROFILE_DIR`.
- [ ] `pub fn announce(app: &mut ReasonCraftApp, profile: &Profile)` sets the note (appended after an existing note such as `recovery-unavailable`); called in `main.rs` after `ReasonCraftApp::new`.
- [ ] Strings: en `profile-not_absolute = REASONCRAFT_PROFILE_DIR ({ $value }) is not an absolute path, so the usual settings and recovery folders are used.` / nl `profile-not_absolute = REASONCRAFT_PROFILE_DIR ({ $value }) is geen absoluut pad, dus worden de gewone mappen voor instellingen en herstel gebruikt.`
- [ ] Commit `fix(profile): say in the status bar when the profile folder is ignored`.

### Task 5: Replace chrono with jiff

**Files:** Root `Cargo.toml:23`, `crates/reasoncraft_core/Cargo.toml`, `app/reasoncraft/Cargo.toml:39`, `crates/reasoncraft_core/src/model.rs:3,24`, `app/reasoncraft/src/recovery/{store.rs:29,49, session.rs:9,97, tests.rs:5,15}`, `app/reasoncraft/src/shell/modal.rs:152-153`, `app/reasoncraft/src/export/docx_props.rs:21-48`, `deny.toml`, `assets/licences/crates.txt`.

- [ ] Tests first: `recovery_meta_written_by_chrono_still_reads` (deserialize `"saved_at":"2026-11-29T10:11:12.123456789Z"` equals the parsed `jiff::Timestamp`); `now_is_rfc3339_seconds_utc` (matches `^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$`); move `dates_are_utc_w3cdtf` into core using `Timestamp::from_second`.
- [ ] `jiff = { version = "0.2", default-features = false, features = ["std", "tz-system", "tzdb-zoneinfo", "tzdb-bundle-platform"] }` (app adds `serde`). `now_rfc3339()` = `Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ")`; `saved_at: jiff::Timestamp`; modal shows `saved_at.to_zoned(TimeZone::system()).strftime("%Y-%m-%d %H:%M")`; `now_w3cdtf` calls `now_rfc3339`, delete `w3cdtf`/`civil_from_days`.
- [ ] Remove the RUSTSEC-2026-0543 ignore; `cargo deny check`, `cargo xtask notices`, commit `crates.txt`. Ruling OI-1 (jiff, not `time`: `time` gives no local offset on Unix in a multithreaded process). Update rulings' "chrono for timestamps" line and drop the todo item.
- [ ] Commit `deps: replace chrono with jiff`.

### Task 6: Thousands separators

**Files:** Create `app/reasoncraft/src/i18n/numbers.rs`; Modify `app/reasoncraft/src/i18n/bundles.rs:41`, `app/reasoncraft/src/export/mod.rs:83`, `en.ftl:613`, `nl.ftl:614`.

- [ ] Tests (`i18n/tests.rs`): `counts_are_grouped_per_language` — `status.boxes` 1234 → en "1,234 boxes", nl "1.234 vakken"; 999 → "999". Unit test `group_digits`: "-1234567" en → "-1,234,567"; "1234.5" nl → "1.234,5"; "0" → "0".
- [ ] `pub fn group_digits(plain: &str, lang: &str) -> String`, `pub fn format_count(n: u64, lang: &str) -> String`; per-language formatter via `FluentBundle::set_formatter` returning `None` for non-numbers and when `useGrouping` is false (plural selection keeps the raw number).
- [ ] Export size text uses `format_count`; hard-coded "12000 × 12000" → en "12,000 × 12,000", nl "12.000 × 12.000". Ruling OI-2 (numbers follow the UI language's grouping; map text follows the document language as ruling I3).
- [ ] Commit `feat(i18n): group digits per language`.

### Task 7: No Fluent formatting per frame in the scene

**Files:** Create `app/reasoncraft/src/scene/words.rs`; Modify `scene/boxes.rs:80,105,136`, `scene/build.rs:217,255`, `scene/rating.rs:81-93`, `canvas/comments.rs:177`, `canvas/links.rs:109`.

- [ ] Test `scene_words_match_fluent` (`scene/tests.rs`): for en and nl every field equals `t_lang` of its key, incl. all `SourceType::ALL` and the 3×4 ratings; `ptr::eq(SceneWords::of("nl-NL"), SceneWords::of("nl"))`. Test `empty_claim_follows_ui_language` in `tests/ui_language/`.
- [ ] `pub struct SceneWords` with `pub fn of(lang: &str) -> &'static SceneWords` (one `OnceLock` per UI language; bundles are compiled in, so no invalidation), `source_type(&SourceType) -> &str`, `rating(Role, Option<CardStrength>) -> &str`. Scene words use the document language, the empty-claim placeholder `ui_language()`. `rating_label` stays as a wrapper. Badge/link labels are built lazily (`widget_info` closure, `on_hover_ui`).
- [ ] Todo: strike "per-frame Fluent lookups". Commit `perf(scene): look up the map's words once per language`.

### Task 8: Layout cache per revision

**Files:** Create `app/reasoncraft/src/canvas/layout_cache.rs`; Modify `canvas/mod.rs:73-76`, `doc_tab.rs:96` (field + doc comment), `canvas/measure.rs:56` (`fonts_stamp()` getter); tests that mutate `tab.doc` directly: `tests/ui/spelling.rs:286`, `export_formats.rs:17,38`, `doc_tabs.rs:133`, `ui_language/main.rs:321`.

- [ ] Unit test `makes_a_layout_once_per_key`: same key twice → `runs() == 1`; changing revision, params, direction or font stamp each adds one.
- [ ] Test `layout_runs_once_while_idle` (`tests/ui/canvas_scene.rs`): `sample_iot_like(100)`; 10 idle frames, zoom and pan → runs unchanged; `AddReason` → +1 and the cached layout equals a fresh `layout(...)`; toggling `show_numbers` → +1; `set_pixels_per_point(2.0)` → +1.
- [ ] `pub struct LayoutCache` with `get(&mut self, doc: &Document, revision: u64, m: &EguiMeasure, p: &LayoutParams) -> Arc<Layout>` and `runs() -> u64`; key `{revision, direction, params, fonts}` in a `memo::Memo`. Returns `Arc` so `show` can keep mutating `tab`.
- [ ] Add `tab.bump_revision()` in the tests above that change `tab.doc` and then render. Ruling OI-3 (anything that changes a document bumps its revision; the layout cache depends on it). Todo tick.
- [ ] Commit `perf(canvas): lay out once per revision`.

### Task 9: Every item in the screen-reader tree

**Files:** Modify `app/reasoncraft/src/canvas/access.rs` (~71 and module doc 1–11), `canvas/mod.rs:176`, `doc_tab.rs` (`access_cache`); Test `app/reasoncraft/tests/ui/accessibility/map.rs`.

- [ ] Tests: `off_screen_items_are_nodes_too` (camera moved far: TreeItem count == boxes + cards, all three sample texts present); `screen_reader_focus_selects_and_reveals` (`node.focus()` on "They scratch" → selected, node rect overlaps the canvas, canvas focused); `scroll_into_view_reveals_without_selecting`; `five_hundred_boxes_each_get_a_node`. Rename `boxes_on_screen_are_nodes…`.
- [ ] Drop the off-screen `continue`; never set `clips_children`; items get `Focus`, `Click`, `ScrollIntoView`. `expose(ui, tab: &mut DocTab, layout, view, pending: &mut Vec<Action>)` handles `Event::AccessKitActionRequest`: Focus/Click → `Select(Some(item))` + `RevealSelection` and focus back to `canvas_id()`; ScrollIntoView → `tab.camera.reveal(world, view, REVEAL_MARGIN)` + repaint. Names cached in `access_cache: Memo<(u64, &'static str), Vec<(Item, String)>>` keyed on revision and `ui_language()`.
- [ ] Update ruling B7-8 (cost: none; off-screen items carry bounds and scroll into view on request). Todo tick. Commit `feat(a11y): expose every map item to screen readers`.

### Task 10: Open on a worker (amends B6-5)

**Files:** Create `app/reasoncraft/src/file_ops/open_job.rs` (modelled on `save_job.rs`); Modify `file_ops/open.rs:148-179`, `app.rs` (`poll_opens` after `poll_saves`; `background_busy` at 269), `shell/statusbar.rs:143`, `recovery/prompt.rs:43`, `open_paths`; Test Create `app/reasoncraft/tests/ui/opening.rs`, recovery test in `tests/recovery/`; ~45 existing call sites in 29 files that assert right after an open.

- [ ] Tests (with `app.opens.hold`, `common::settle`): `opening_shows_status_and_keeps_the_window_live`; `opening_the_same_file_twice_gives_one_tab`; `an_open_error_waits_behind_a_dialog`; `a_file_landing_while_the_export_dialog_is_open_waits`; `a_restored_copy_is_not_replaced_by_a_late_open`.
- [ ] `pub enum OpenFrom { Dialog, Recent, CommandLine, HandedOver }`; `pub struct OpenJobs { … pub hold: Option<Hold> }` with `busy()`, `pending()`, `pub(crate) from_command_line()`; `start_open(app, path, from)` (absolute path; exact-path tab → activate; same path running → nothing; else queue); worker returns `Result<(Package, Option<PathBuf>, Option<SystemTime>), (FileError, bool)>` incl. the `is_dir` check; `poll_opens` applies results in start order only while `!dialog_open()`, re-checks `shows_file` with the resolved path, then today's body (`open_note`, `as_unsaved_copy`, `place_tab`, `push_recent`, `log_opened`); failure → `show_error`, `Recent` + gone → drop the entry; `wait_for_opens(app)` bounded like `SAVE_CLOSE_WAIT`.
- [ ] Status bar spinner `status-opening` (en `Opening…`, nl `Openen…`), saving keeps priority. `open_paths` defers the recovery offer; `resume_offer` also waits for command-line opens. Argdown import stays synchronous (capped at 2 MiB).
- [ ] Add `wait_for_opens` / `settle` to the existing call sites (adds a wait, weakens nothing). Ruling OI-4 (amends B6-5). Todo tick.
- [ ] Commit(s) `feat(open): read files on a worker`.

### Task 11: A close never drops handed-over files (refines RR-2)

**Depends on:** Task 10 (`app.opens.pending()`).
**Files:** Modify `app/reasoncraft/src/instance.rs`, `app/reasoncraft/src/actions/export.rs` (`confirm_close` call sites ~107, 265, 293); Test `app/reasoncraft/src/instance/tests.rs`.

- [ ] Tests: `a_close_behind_an_error_opens_the_waiting_file_and_stays`; `a_close_with_the_export_dialog_open_keeps_waiting_files`; `discarding_unsaved_work_does_not_close_over_waiting_files`; `a_close_while_a_handed_over_file_is_read_stays`. Each: `!close_confirmed()`, a tab shows the file, `status_note == t("instance.close_stopped")`.
- [ ] `pub(crate) fn files_to_open(app: &ReasonCraftApp) -> bool` (`waiting` non-empty or `opens.pending()`); `fn let_go(app)` replaces the three `confirm_close()` calls: with files to open it clears the modal and sets the note, else confirms.
- [ ] Strings: en `instance-close_stopped = The window stayed open: files were handed to it while it was closing.` / nl `instance-close_stopped = Het venster is open gebleven: er zijn bestanden aan doorgegeven terwijl het sloot.` Ruling OI-5 (refines RR-2, R2-3). Todo tick.
- [ ] Commit `fix(instance): a close waits for files handed to the window`.

### Task 12: Licence notices (PK-1)

**Files:** Modify `xtask/src/notices.rs`, `THIRD-PARTY.md`, `assets/licences/crates.txt`; Test `app/reasoncraft/src/shell/about/licences.rs`.

- [ ] Test `noto_emoji_ships_so_its_ofl_entry_stays`: `FontDefinitions::default().font_data.contains_key("NotoEmoji-Regular")`.
- [ ] `cargo xtask notices` also appends each shipped crate's `NOTICE`/`NOTICE.txt`/`NOTICE.md` (next to `manifest_path`) as an entry `NOTICE file / Used by: <crate> <ver>`; regenerate `crates.txt` (expect subsetter, svg2pdf; cfg_aliases is build-only).
- [ ] THIRD-PARTY.md names svg2pdf's MPL-2.0 portions (from resvg, unmodified, `src/util/helper.rs`, `src/render/path.rs`) and its CC0 ICC profiles. Ruling OI-6 (supersedes the PK-1 todo). Todo tick.
- [ ] Commit `licences: collect NOTICE files and name svg2pdf's MPL code`.

### Task 13: Automate the release checks that need no Mac

**Files:** Create `packaging/windows/install-msi-smoke.ps1`, `packaging/windows/check-licence-page.ps1`, `app/reasoncraft/tests/ui_language/scale_200.rs`; Modify `.github/workflows/release.yml` (`windows-run`, new `wayland` job), `.github/workflows/ci.yml` (ubuntu leg), `packaging/windows/package.ps1`, `app/reasoncraft/tests/ui_language/main.rs`, `docs/release.md` (checklist).

- [ ] **MSI smoke** (all three arches in `windows-run`, arm64 on `windows-11-arm`): `install-msi-smoke.ps1 -Msi <msi> -Version <v>` installs per user `/qn`, checks `%LOCALAPPDATA%\Programs\ReasonCraft\reasoncraft.exe`, runs `--version` (profile dir, 60 s kill), uninstalls `/x`, checks the folder is gone, uninstalls in `finally`. Pass line: `PASS reasoncraft-<v>-windows-<arch>.msi: ReasonCraft <v> (installed, ran, uninstalled)`.
- [ ] **Licence page** check run by `package.ps1` on real MSIs: `InstallUISequence` has `WelcomeEulaDlg`; `WelcomeEulaDlg`/`LicenseText` contains `MIT License` and `Apache License, Version 2.0`; `ExitDialog`/`Finish` → `DoAction LaunchReasonCraft`.
- [ ] **LibreOffice** in `ci.yml` ubuntu leg: `RC_EXPORT_OUT=$PWD/target/docx cargo test -p reasoncraft --test ui -j 4 export_sample_docx -- --ignored`, install `libreoffice-writer-nogui`, convert each `.docx` to UTF-8 text, assert `task-10-essay.txt` contains "Slimme sensoren in huis" and "Lekkages worden vroeg gemeld" and `task-10-outline.txt` is non-empty (soffice exits 0 even on failure).
- [ ] **200 %**: `scale_200.rs` (with the language lock), en and nl, 1280×800, `ui_scale = 2.0`, every ribbon tab, File pages, side panels, Settings: no text galley outside its clip rect, none elided, no two text rects on one layer overlapping > 0.5 px; a short named allow-list for deliberate shortening (canvas box text, long paths). Real layout bugs it finds are fixed in this task.
- [ ] **Wayland** job (`ubuntu-24.04`, `release.yml`): headless sway (`WLR_BACKENDS=headless WLR_RENDERER=pixman`, lavapipe), `DISPLAY` unset, start the shipped binary with a profile dir and `timeout`; `swaymsg -t get_tree` lists the window, `grim` screenshot uploaded, process alive after 15 s.
- [ ] Ruling OI-7: image copy uses arboard's X11 path, so on Wayland it needs XWayland (cost: no image copy on a Wayland session without XWayland). Checklist in `docs/release.md`: the automated parts become CI references; still human: open in Word, the installer's scope clicks, desktop text copy/paste with another app on Wayland, and the Mac.
- [ ] Commits per check (`ci: …`, `packaging: …`, `test: …`).

### Finish

- [ ] Whole-workspace gate (Global Constraints) plus `cargo test --workspace --release -j 4 -- --ignored` for the timing tests.
- [ ] `docs/todo.md`: tick what closed; open items left: signing/notarization, macOS, glossary review, the human release checks, the R2-6 tripwire. Review section with what ran.
- [ ] Push `fix/open-items`, open a PR, wait for CI.

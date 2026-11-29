# ReasonCraft — Status

**Active:** none. The [open items pass](dev/plans/2026-11-29-open-items.md) (2026-11-29) closed every item below except signing, macOS, the glossary review and the human release checks; its decisions are in [rulings.md](rulings.md) ("Made in the open-items pass"). The pre-release review (2026-11, seven seats, all approved) is merged; its decisions are in [rulings.md](rulings.md) ("Made in the pre-release review").
**Done:** steps 1–6, packaging and the full code review are merged into `main`. Their plans, the long status log and the lessons are in [docs/dev/](dev/README.md): [todo-history.md](dev/todo-history.md), [lessons.md](dev/lessons.md) (review it at session start).

## Open
- [x] Before the first release: create the repo as exactly `Extreme-Hunt/ReasonCraft`, follow "First-time GitHub setup" in [release.md](release.md) (incl. private vulnerability reporting), then the dry run. Done 2026-11-08: public repo, settings and rulesets (admin bypass on `main` and `release`) set with `gh`; CI and Packaging lint green on all three platforms; the Release dry run on `main` passed all 18 jobs (13 artifacts, 19 files in `SHA256SUMS.txt`, unsigned, no draft, provenance only on `release` by design). It took three fixes: the WiX extension install (`-g` splatted per character) and two macOS-only test assumptions (`/var` link in recent files, no drawn window buttons)
- [x] Published v0.1.0 on 2026-11-09 (built 2026-11-08 from `0890f3f` on `release`: 18 jobs green, 19 files whose checksums match, provenance verified, unsigned); the hands-on checks (items 6–9) were not done before it, see below
- [x] A file handed to the running window while an error, export or link dialog is open waits for that dialog; a close then stops and opens it (done 2026-11-29, ruling OI-5)
- [ ] Signing and notarization once the secrets exist (the dry run and CI on all three platforms are green: the macOS code compiles and its tests pass, the DMG's app starts with `--version` on CI)
- [ ] Release checklist in [release.md](release.md): ~~licence and finish page of the MSI~~ (`check-licence-page.ps1` in `package.ps1`), ~~an install smoke test of each MSI, arm64 on `windows-11-arm`~~ (`install-msi-smoke.ps1` in `windows-run`), ~~200 % UI-scale check~~ (test `scale_200`), ~~LibreOffice open check~~ (CI, Linux), ~~starting on Wayland~~ (release job `wayland`) (done 2026-11-29); still by hand: the installer's scope clicks in the VM (no admin prompt for "Only for me"), opening the Word exports in Word, text copy/paste with another app on a Wayland desktop (image copy there needs XWayland, ruling OI-7), and a real Mac check of the DMG
- [ ] macOS: open a double-clicked `.rcraft` (Apple Event, ruling S6-T11-2), custom app menu (Hide/Quit through the unsaved prompt), Dock-quit prompt; a DMG background (needs a design)
- [x] Consider collecting Apache NOTICE files (ruling PK-1; done, ruling OI-6); drop the Noto Emoji OFL entry if the font isn't compiled in
- [ ] Owner review of the Dutch glossary ([glossary-nl.md](glossary-nl.md))
- [x] Split files at ~400 lines before the next feature (canvas/input.rs, shell/icons/mod.rs) (done 2026-11-29)
- [x] Open still runs on the UI thread (ruling B6-5); save is a background job (done 2026-11-29, ruling OI-4)
- [x] Screen-reader tree only covers items on screen (B7-8) (done 2026-11-29)
- [x] Replace `chrono`, now unmaintained (RUSTSEC-2026-0543), with `jiff` (done 2026-11-29, ruling OI-1)
- [x] Deleting a very large branch is quadratic (edit/move_remove.rs `shift_remove`), a one-off cost (done 2026-11-29: one `retain` pass per map)
- [x] Layout reruns every frame (linear in map size); caching per revision would cut idle-redraw cost on huge maps (done 2026-11-29, ruling OI-3)
- [x] Smaller: ~~Recent shows `\?\UNC` paths for network shares~~ (done 2026-11-29); ~~profile warning invisible in GUI builds~~ (done 2026-11-29); ~~per-frame Fluent lookups in the scene~~ (done 2026-11-29); ~~thousands separators~~ (done 2026-11-29)
- [ ] If a test-run abort ever appears on CI hardware, ruling R2-6 no longer holds

## Review — open-items pass (2026-11-29)
- **Closed:** the Smaller items (UNC paths in Recent, visible profile warning, Fluent lookups, thousands separators), Open and screen-reader tree (OI-4, B7-8), `chrono` to `jiff` (OI-1), branch delete, layout caching (OI-3), NOTICE files (OI-6), file splits, the handover queue (OI-5), the release checks for the MSI, 200 % scale, LibreOffice and Wayland start.
- **Stays open:** signing and notarization, macOS items, the Dutch glossary review, the human release checks (opening the Word exports in Word, the installer's scope clicks, text copy/paste on a Wayland desktop, the Mac check of the DMG), and the R2-6 tripwire.
- **Ran:** the whole-workspace gate including the release-mode ignored tests; actionlint; local Docker runs of the LibreOffice and Wayland scripts. The release-workflow checks are pending their first run in a Release dry run.

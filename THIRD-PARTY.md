# Third-party components

## spellbook (MPL-2.0)

Pure-Rust Hunspell-compatible spell checker, used unmodified from crates.io and confined to the `reasoncraft_spell` crate.
Source: https://github.com/helix-editor/spellbook. Licence: Mozilla Public License 2.0.

## svg2pdf (MIT OR Apache-2.0, with MPL-2.0 and CC0 parts)

Used unmodified from crates.io for the PDF export. Its `NOTICE` names two parts under other licences, and About › Licences carries that file in full:

- MPL-2.0: the `image_rect`, `fit_view_box` and `calc_node_bbox` functions in `src/util/helper.rs` and parts of `draw_path` in `src/render/path.rs`, taken from resvg (https://github.com/RazrFalcon/resvg). They stay in svg2pdf's source files as published; we change none of them.
- CC0 1.0: the ICC colour profiles in `src/icc/`, compiled in with `include_bytes!`.

Its `NOTICE` also carries a CC BY-SA 4.0 licence for a test-only SVG that is not compiled in. cargo-deny reads only the crate's declared `MIT OR Apache-2.0`, so these two are named here. The NOTICE file of subsetter 0.2.6 (MIT code adapted from ttf-parser and fonttools) is carried the same way.

## WordCraft (used under MIT OR Apache-2.0)

The ribbon's group fitting (groups shrink to compact, then collapse into a drop-down, from the right; `app/reasoncraft/src/shell/ribbon/fit.rs`) and its scroll edge cues (`app/reasoncraft/src/shell/ribbon/overflow.rs`) are adapted from WordCraft, and changed. So are, from WordCraft's commit `aadb077`, the workspace version command (`xtask/src/version.rs`), the Windows installer's licence page (`xtask/src/licence.rs`, ported from its `packaging/windows/package.ps1`), and the Windows installer source, its install-policy checks and its build scripts (`packaging/windows/reasoncraft.wxs`, `install-policy.wxi`, `install-policy.json`, `check-install-policy.ps1`, `test-install-policy.ps1`, `package.ps1`, `sign.ps1` and `test-packaging-script.ps1`), the shared packaging setup (`.shellcheckrc` and `packaging/env.sh`), the Linux packaging (`packaging/linux/package.sh`, `nfpm.yaml`, `postinst.sh`, `io.github.Extreme_Hunt.ReasonCraft.metainfo.xml.in`, `flatpak-bundle.sh` and `flatpak/io.github.Extreme_Hunt.ReasonCraft.bundle.yml`) the macOS packaging (`packaging/macos/Info.plist.in`, `entitlements.plist`, `import-cert.sh` and `package.sh`), and the install-policy job of `.github/workflows/packaging-lint.yml`; each file's header says what changed, except `install-policy.json`, which as JSON has no comments: it keeps WordCraft's format with ReasonCraft's IDs, GUIDs and registry keys. Source: https://github.com/storytold/wordcraft. Its NOTICE reads:

> WordCraft
> Copyright (c) 2026 ArtCraft Team and the WordCraft contributors.
> Licensed under the MIT License or the Apache License, Version 2.0, at your option
> (LICENSE-MIT, LICENSE-APACHE).

## craft-launcher (used under MIT OR Apache-2.0)

The macOS release check (`packaging/macos/verify.sh`) is adapted from craft-launcher's `packaging/macos/verify.sh` at commit `deccd0a`, and changed; its header says how. Source: https://github.com/storytold/craft-launcher. Its NOTICE reads:

> ArtCraft Launcher
> Copyright (c) 2026 ArtCraft Team and the ArtCraft Launcher contributors.
> Licensed under the MIT License or the Apache License, Version 2.0, at your option
> (LICENSE-MIT, LICENSE-APACHE).

## Fonts

Bundled with egui (the `epaint_default_fonts` crate) and used unmodified. Ubuntu Light is also embedded in PDF exports, and its glyph outlines draw the text of outlined SVG exports.

- Ubuntu Light: Ubuntu Font Licence 1.0 (https://ubuntu.com/legal/font-licence).
- Hack Regular: MIT, with the Bitstream Vera licence for the parts from Bitstream Vera (https://github.com/source-foundry/Hack).
- egui-icons, a five-glyph subset of emoji-icon-font by John Slegers: MIT (https://github.com/jslegers/emoji-icon-font).

For scripts these fonts lack, ReasonCraft uses fonts installed on the user's computer. None of them ships with it. A PDF export holds the letters it uses, and an SVG export their outlines; a font whose OS/2 `fsType` forbids embedding or subsetting is not used at all.

The test font `app/reasoncraft/tests/fonts/scripts.ttf` is made by `make.py` beside it, copies no other font, is under ReasonCraft's own licence (MIT OR Apache-2.0) and is not in the app.

## Dictionaries

Bundled in `crates/reasoncraft_spell/dict/<lang>/`, taken unmodified from https://github.com/wooorm/dictionaries
at commit `8cfea406b505e4d7df52d5a19bce525df98c54ab`. Each directory carries its licence as `LICENSE`, and `dict/SHA256SUMS` has the SHA-256 of every file (`sha256sum -c SHA256SUMS`).

- American English (`dict/en`): dictionary-en 4.0.0, the en_US word list of SCOWL 2020.12.07.
- British English (`dict/en-GB`): dictionary-en-gb 3.0.0, the en_GB-ise word list of SCOWL 2020.12.07.
- Licence of both English dictionaries: the texts are the same but for the name, build date and build command. The packages call it MIT AND BSD, but no MIT text is in it. It holds the permissive notices of SCOWL and VarCon (Kevin Atkinson, Benjamin Titze), of WordNet (Princeton University) and of UKACD (Copyright (c) J Ross Beresford 1993-1999. All Rights Reserved.), and a BSD-style licence for the parts from Ispell (Geoff Kuenning), which asks to mark modified versions; other lists in it are in the public domain. ReasonCraft changes neither dictionary.
- Dutch (`dict/nl`): dictionary-nl 2.0.0 (OpenTaal), dual-licensed BSD-3-Clause OR CC-BY-3.0. We use it under BSD-3-Clause.

## Windows installer

The MSI is built with the WiX Toolset 5.0.2 (https://github.com/wixtoolset/wix), under the Microsoft Reciprocal License (MS-RL). The MSI carries WiX's code and data: the WixUI dialogs and bitmaps (`WixToolset.UI.wixext`) and the WixUtilCA custom action that starts ReasonCraft from the finish page (`WixToolset.Util.wixext`). Neither is changed; their source is at WiX's `v5.0.2` tag. The licence text is in `app/reasoncraft/assets/licences/wix.txt`.

## Linux AppImage

The AppImage starts through the AppImage type2-runtime, release `20251108` (https://github.com/AppImage/type2-runtime), under the MIT licence. It was built on Alpine 3.21 and links these libraries statically; their licence texts, as upstream has them at these tags, are in `app/reasoncraft/assets/licences/appimage-runtime/`:

- musl 1.2.5 (Alpine `musl-dev` 1.2.5-r9), MIT: `musl-COPYRIGHT.txt`, from https://git.musl-libc.org/cgit/musl/plain/COPYRIGHT?h=v1.2.5
- libfuse 3.15.0, built by the runtime with a small patch (`patches/libfuse/mount.c.diff`), LGPL-2.1 for its library: `libfuse-LICENSE.txt` and `libfuse-LGPL2.txt`, from https://github.com/libfuse/libfuse at tag `fuse-3.15.0`. The runtime's source at its tag `20251108` fetches that libfuse, applies the patch and builds the runtime, so it can be rebuilt and relinked with a changed libfuse.
- squashfuse 0.5.2, BSD-2-Clause: `squashfuse-LICENSE.txt`, from https://github.com/vasi/squashfuse at tag `0.5.2`
- zstd 1.5.6 (Alpine `zstd-static` 1.5.6-r2), BSD-3-Clause OR GPL-2.0, used under BSD-3-Clause: `zstd-LICENSE.txt`, from https://github.com/facebook/zstd at tag `v1.5.6`
- zlib 1.3.1 (Alpine `zlib-static` 1.3.1-r2), Zlib: `zlib-LICENSE.txt`, from https://github.com/madler/zlib at tag `v1.3.1`
- mimalloc 2.1.7 (Alpine `mimalloc2-dev` 2.1.7-r0), MIT: `mimalloc-LICENSE.txt`, from https://github.com/microsoft/mimalloc at tag `v2.1.7`; the runtime's own notice does not name it

The runtime's own licence is `type2-runtime-LICENSE.txt` (its `LICENSE` at tag `20251108`). The versions come from the runtime's build scripts at that tag and the version strings in the pinned binaries.

## Licence texts

The app shows the full licence texts of these components, and of every Rust crate it is built from, under File > About > Licences.

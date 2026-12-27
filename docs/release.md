# Building a release

Every release artifact is built by a script in `packaging/`, one folder per platform:

| Platform | Script | Writes into `dist/release/` |
|---|---|---|
| Windows x64, x86, arm64 | `packaging/windows/package.ps1 -Arch <arch>` | `reasoncraft-<v>-windows-<arch>.msi`, `reasoncraft-<v>-windows-<arch>-portable.zip` |
| macOS (universal) | `packaging/macos/package.sh --arch universal` | `reasoncraft-<v>-macos-universal.dmg` |
| Linux x86_64, aarch64 | `packaging/linux/package.sh` | `reasoncraft-<v>-linux-<arch>.tar.gz`, `.deb`, `.rpm`, `.AppImage` (and `.AppImage.zsync` in GitHub Actions) |
| Linux Flatpak | `packaging/linux/flatpak-bundle.sh <tarball>` | `reasoncraft-<v>-linux-<arch>.flatpak` |

Each platform's artifacts are built on that platform (the Windows script cross-compiles x86 and arm64 on an x64 machine).
The scripts read the version from the workspace, build with `cargo build --release --locked`, honour `DIST`, `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS` (default 4: each parallel link needs a few gigabytes of memory), and add the Rust target they need with `rustup target add`.
The shell scripts share `packaging/env.sh`.
Several are adapted from WordCraft; each file's header says from where and what changed, and `THIRD-PARTY.md` lists them.

## The version

The version lives in one place: `version` under `[workspace.package]` in the root `Cargo.toml`.
Every crate, the exe's version information, `reasoncraft --version` and every script take it from there.

```sh
cargo xtask version                 # prints it
cargo xtask version set 0.2.0-rc.1  # changes it, then updates Cargo.lock
```

`version set` takes `X.Y.Z` or `X.Y.Z-pre` (no leading zeros, no `+build`), and refuses `v1.0`, `1.0` and `1.0.0+meta`.
A script also takes `REASONCRAFT_VERSION` from the environment, to package an existing build under another version (the VM check's older MSI does that).
Formats that only know numbers get the numeric part: the MSI's ProductVersion and macOS's `CFBundleShortVersionString` of `0.2.0-rc.1` are `0.2.0`, and the MSI allows a same-version upgrade, so one release candidate replaces the previous one.
That works in both directions: every pre-release of `0.2.0`, and `0.2.0` itself, is MSI version `0.2.0`, so running `rc.1`'s MSI over an installed `rc.2` installs the older build (ruling PK-18); install release candidates in order.
Windows Installer compares only major and minor (at most 255) and patch (at most 65535), so `package.ps1` refuses a version beyond those before it builds anything.
deb and rpm write it as `0.2.0~rc.1`, which sorts before `0.2.0` (nfpm's `version_schema: semver`); `packaging/linux/check-version-order.sh` checks that on placeholder packages with dpkg's and rpm's own comparison (packaging lint, or in the Docker image).

## Prerequisites on a development machine

- Rust through rustup; the toolchain is pinned in `rust-toolchain.toml`.
- Windows: the Visual Studio Build Tools with "Desktop development with C++" (the MSVC linker and the Windows SDK; see [MSVC on a GNU host](#msvc-on-a-gnu-host) when rustup uses the GNU toolchain), PowerShell 7, the .NET SDK 8 (`winget install Microsoft.DotNet.SDK.8`) and WiX 5.0.2 with its UI and Util extensions:

  ```powershell
  dotnet tool install --global wix --version 5.0.2
  wix extension add -g WixToolset.UI.wixext/5.0.2 WixToolset.Util.wixext/5.0.2
  ```

  WiX stays at exactly 5.0.2: it is under the MS-RL, while WiX 6 and later come with the Open Source Maintenance Fee EULA.
  The workflows install it with `packaging/windows/install-wix.ps1 -ToolPath <folder>`, which checks the three `.nupkg` files against pinned SHA-256s and installs from that folder alone.
  Signing uses the Windows SDK's signtool; the "MSVC v143 ARM64 build tools" are needed only for `-Arch arm64`.
- Linux: Docker. The image `packaging/linux/Dockerfile` (on `ubuntu:22.04` pinned by digest) holds the build dependencies, the validators, nfpm 2.47.0 (checked against its SHA-256) and rustup, installed by `packaging/linux/install-rustup.sh` from a `rustup-init` checked against its pinned SHA-256 (the release workflow's Linux jobs use the same script).
  `package.sh` downloads appimagetool 1.9.1 and the AppImage type2-runtime 20251108 itself and checks both against pinned SHA-256s.
- macOS: Xcode's command line tools (codesign, notarytool, stapler, hdiutil, lipo).

### MSVC on a GNU host

Releases are MSVC builds, because only those get `/DEPENDENTLOADFLAG:0x800`, an option of the MSVC linker (`app/reasoncraft/build.rs`): Windows then loads the DLLs the exe imports from System32 only.
`package.ps1` therefore always builds for an MSVC target, and `pe-checks.ps1` refuses a GNU exe.

`rustup show` names the host. If it ends in `-gnu`, install the Visual Studio Build Tools and let rustup use the MSVC toolchain of the pinned version for this PowerShell window; `RUSTUP_TOOLCHAIN` goes before `rust-toolchain.toml`:

```powershell
$channel = (Select-String -Path rust-toolchain.toml -Pattern '^channel = "(.+)"').Matches[0].Groups[1].Value
$env:RUSTUP_TOOLCHAIN = "$channel-x86_64-pc-windows-msvc"
rustup toolchain install $env:RUSTUP_TOOLCHAIN
pwsh packaging/windows/package.ps1 -Arch x64
Remove-Item Env:RUSTUP_TOOLCHAIN
```

`rustup set default-host x86_64-pc-windows-msvc` makes it the choice for every project.

## Windows

```powershell
pwsh packaging/windows/package.ps1 -Arch x64     # also x86 and arm64
```

The script builds the exe with a static C runtime (`+crt-static`), checks it, signs it (see [Signing](#signing)), builds the licence page (`cargo xtask licence-rtf`) and the MSI (`wix build`), checks the MSI's install policy and its licence and finish pages (`check-licence-page.ps1`: the licence page with both licences, the finish page's Finish starting the app; MSI tables only), signs the MSI and writes the portable zip (`reasoncraft.exe`, `README.md`, the licences and `THIRD-PARTY.md`).
Before packaging, `pe-checks.ps1` refuses an exe whose PE machine is not the `-Arch` asked for, whose subsystem is not GUI, or that imports the C runtime (`vcruntime*`, `msvcp*`, `api-ms-win-crt-*`, and `msvcrt.dll`; a GNU build imports one of the last two, depending on its MinGW-w64's C runtime), so the zip needs no Visual C++ redistributable, or whose `DependentLoadFlags` lack `0x800` (System32 only, set by `app/reasoncraft/build.rs`): with `SetDefaultDllDirectories` at the start of `main`, no DLL planted in the folder of an opened file or of the exe is ever loaded.
`-BuildOnly` builds the exe, writes the licence page (`licence.rtf`) next to it and stops; `-SkipBuild` packages that build and runs no cargo, nor anything the build made; `-BinDir <folder>` (with `-SkipBuild`) takes `reasoncraft.exe` and `licence.rtf` from another folder.
The release workflow builds in one job without the signing secrets, uploads the exe and `licence.rtf`, and signs and packages them in another job (`-SkipBuild -BinDir`, from a fresh checkout), so no build script, proc macro or built program ever runs where the secrets are.
`packaging/windows/run-from-zip.ps1 -Zip <zip> -Version <v>` unpacks a portable zip and checks that its `reasoncraft.exe --version` prints `ReasonCraft <v>` (the workflow runs it on every zip in a job of its own, without secrets, arm64 on a `windows-11-arm` runner).
`packaging/windows/install-msi-smoke.ps1 -Msi <msi> -Version <v>` installs an MSI silently for the current user, checks `%LOCALAPPDATA%\Programs\ReasonCraft\reasoncraft.exe`, runs its `--version` and uninstalls it again (also after a failure); the same job runs it on every MSI.
It changes the machine it runs on, so outside GitHub Actions it needs `-AllowInstall` (a test VM), and it refuses to run over an existing per-user copy.
The runners are administrators without UAC prompts, so it does not show that a per-user install asks for no administrator.
`packaging/windows/test-packaging-script.ps1` checks the script itself: `-BuildOnly` stops before anything is signed and only it runs cargo, `-BinDir` goes only with `-SkipBuild`, the policy check comes before the MSI's single signing, the PE checks pass the release exe and refuse the debug exe and one that imports `msvcrt.dll`, `sign.ps1` without secrets warns and exits 0 and with partly configured secrets warns or (on `release`) fails, versions beyond the MSI limits are refused, and a `0.2.0-rc.1` MSI, packaged with `-SkipBuild -BinDir`, has ProductVersion `0.2.0`.
It needs the x64 release exe (run `package.ps1 -Arch x64 -BuildOnly` first) and a debug build (`cargo build -p reasoncraft`).

The MSI (`packaging/windows/reasoncraft.wxs`, English UI):
- is one package for both scopes: for the current user by default, without administrator rights, into `%LOCALAPPDATA%\Programs\ReasonCraft`, or for everyone into `Program Files\ReasonCraft` when "Everyone on this computer" is chosen (or `ALLUSERS=1` on the msiexec command line); the app's own data, such as the recovery folder, lives apart in `%LOCALAPPDATA%\ReasonCraft`;
- adds a Start menu shortcut (no desktop shortcut) and an entry in Settings → Apps, published by "ReasonCraft contributors";
- makes `.rcraft` open with the ProgID `ReasonCraft.rcraft` ("ReasonCraft map", `"…\reasoncraft.exe" "%1"`), with the MIME type `application/x-reasoncraft`, and registers ReasonCraft under Default apps (`RegisteredApplications`);
- shows both licence texts on its licence page and offers to start ReasonCraft on its last page;
- runs silently with `msiexec /i <msi> /qn`; `msiexec /x <msi> /qn` uninstalls, and leaves the user's documents and the app's data alone.

### The install policy

The rules for installing in two scopes come from WordCraft's `install-policy.wxi`, and `check-install-policy.ps1` checks them in the compiled MSI, without installing it:
- An update stays where the existing copy is: in its scope and in its folder.
- A second copy in the other scope is refused. A newer build for everyone over a per-user copy (or the reverse) stops with "This app is already installed for your account" ("… for everyone"); the user uninstalls first to change scope. Running the very same package again in the other scope does not install anything either: Windows Installer finds the product already installed and only reconfigures that copy (maintenance mode, exit 0; checked in the VM).
- The scope page appears only for a new interactive install.
- Every registry value of the contract in `packaging/windows/install-policy.json` is written exactly once, under HKMU (HKCU per user, HKLM per machine).
- The UpgradeCode and the component GUIDs in `install-policy.json` never change.

`packaging/windows/test-install-policy.ps1 -OutputDirectory target/install-policy-tests` builds the real `reasoncraft.wxs` for x64, x86 and arm64 with text files in place of the exe (`*-NOT-INSTALLABLE.msi`, never to be installed) and checks each one; it needs WiX but no app build, and the packaging lint workflow runs it.
It also runs Windows Installer's validation (`wix msi validate`, the ICE checks) and fails on any message except the known ones it lists, each with its reason: ICE03 on the x86 package's `[%ProgramFiles(x86)]` default folder, ICE80 on the x86 package's searches of the 64-bit registry view, and the warnings ICE57 (registry under HKMU in a dual-scope package), ICE61 (same-version upgrades) and ICE69 (the file types name the exe of the other component, in the same feature).

### Checking the MSI in the test VM

`packaging/windows/verify-in-vm.ps1` (with its helpers in `vm-checks.ps1`) checks the MSI inside the Hyper-V VM "Windows 11 Sandbox".
It reaches the VM with PowerShell Direct, using the credential saved in `%USERPROFILE%\.vm-sandbox-cred.xml`, and it sends no keyboard or mouse input.
Run it from an elevated PowerShell 7 on the host; it never installs anything on the host.
For a release, check the files users get: the x64 MSI and portable zip downloaded from the draft (here into `target\draft`).
The upgrade check needs an older MSI built from the same exe, so take the exe out of the downloaded zip and package it once more under an older version (this replaces a local x64 release build in `target`):

```powershell
$v = '0.1.0'
Expand-Archive target\draft\reasoncraft-$v-windows-x64-portable.zip target\draft\zip
New-Item -ItemType Directory -Force target\vm-old-bin | Out-Null
Copy-Item target\draft\zip\reasoncraft-$v-windows-x64-portable\reasoncraft.exe target\vm-old-bin\
cargo xtask licence-rtf target\vm-old-bin\licence.rtf
cargo xtask sample-map target\sample.rcraft
$env:REASONCRAFT_VERSION = '0.0.1'; $env:DIST = 'target\vm-old'
pwsh packaging/windows/package.ps1 -Arch x64 -SkipBuild -BinDir target\vm-old-bin
Remove-Item Env:REASONCRAFT_VERSION, Env:DIST
.\packaging\windows\verify-in-vm.ps1 -Msi target\draft\reasoncraft-$v-windows-x64.msi `
    -OlderMsi target\vm-old\reasoncraft-0.0.1-windows-x64.msi -Sample target\sample.rcraft -OutDir target\vm-check
```

Before a release, the same works with a local build: `package.ps1 -Arch x64` writes the new MSI into `dist\release`, and `-SkipBuild` then packages its exe as the older one.

The script:
1. takes the checkpoint `before-reasoncraft`, starts the VM, and turns on automatic sign-in and restarts the guest if nobody is signed in;
2. per user: installs the older MSI, checks that the new MSI for everyone (`ALLUSERS=1`) over it is refused with 1603 and "This app is already installed for your account" and adds nothing under HKLM, then installs the new MSI per user (a major upgrade) and checks the files in `%LOCALAPPDATA%\Programs\ReasonCraft`, the single ARP entry, the registry keys, the `.rcraft` association, the Start menu shortcut and `reasoncraft.exe --version`; the same MSI again with `ALLUSERS=1` only reconfigures the per-user copy (exit 0) and adds no second one;
3. opens `Één kaart.rcraft` through the association (the shell's open, as a double-click), checks that the path arrives as one quoted argument and the app stays up, and saves the VM screen; then starts the app with `WGPU_BACKEND=metal`, so that wgpu cannot start and OpenGL, which the VM lacks, is tried next, and checks that the error dialog shows;
4. uninstalls and checks that nothing is left except a map in Documents and the app's recovery folder;
5. per machine: the same install, upgrade and checks in `%ProgramW6432%\ReasonCraft` and HKLM, the reverse refusal ("already installed for everyone"), opening by association, and the uninstall;
6. always (also after a failure) turns the VM off, restores the checkpoint, deletes it, and leaves the VM off.

Windows Installer writes the ARP entry of a per-user install under HKLM as well, so the script tells the scopes apart by the product's assignment type, not by the hive.

#### x64 and x86 side by side

An x86 package on 64-bit Windows writes its per-machine keys in the 32-bit registry view (WOW6432Node), and a package's registry searches read only its own view, so `install-policy.wxi` repeats every HKLM search in the other view (ruling PK-18).
`packaging/windows/verify-cross-arch-in-vm.ps1 -X64Msi <x64.msi> -X86Msi <x86.msi> -OutDir target/vm-cross-arch` (for a release, with the draft's two MSIs) checks that in the same VM, with the same checkpoint routine: the x64 MSI for everyone and then the x86 MSI only for me is refused (and the reverse), with nothing installed per user.
With `-BaseX86Msi` (an x86 MSI built without the fix) it also shows the old behaviour: refused only through the App Paths key, which both views share, and installed as a second copy once that key is gone.
The transcript (`msi-vm-transcript.txt`), the msiexec logs and the screenshots land in `-OutDir`.
The script needs no changes to the VM's settings; the checkpoint undoes everything it changes inside the guest.

## macOS

```sh
packaging/macos/package.sh --arch universal
packaging/macos/verify.sh --arch universal
```

`package.sh` builds `aarch64-apple-darwin` and `x86_64-apple-darwin` (macOS 11 or later), joins them with `lipo` into `ReasonCraft.app` (bundle ID `io.github.Extreme-Hunt.ReasonCraft`, with the `.rcraft` document type), signs it inside-out with the hardened runtime, and puts it on a plain DMG with a link to Applications.
Without a signing identity it signs ad hoc: the app then runs on the Mac that built it, and on other Macs Gatekeeper blocks it the first time until the user allows it (macOS 15 and later: try to open it, then System Settings → Privacy & Security → **Open Anyway**; macOS 11 to 14: right-click → **Open**), as README.md tells users.
With a Developer ID identity and all three Apple credentials it also notarizes the DMG and staples the ticket; with the identity alone it signs and warns that it did not notarize.
`verify.sh` checks the DMG as users download it: strictly when the identity and the notarization credentials are all set, and otherwise only the signature's integrity, with warnings.
`import-cert.sh` (CI only) imports the certificate into a temporary keychain, which locks itself after 90 minutes unused.
`--build-only` builds the binaries and stops, and `--skip-build` packages them without compiling; `--bin-dir <folder>` (with `--skip-build`) takes them from `<folder>/<target>/release/reasoncraft` and leaves out the closing `--version` run.
The release workflow builds in one job without secrets and uploads the two binaries; another job, from a fresh checkout, imports the certificate and signs, notarizes and packages them (`--skip-build --bin-dir`), so no build script, proc macro or built program runs with the secrets in its environment or the keychain unlocked.
`run-from-dmg.sh <dmg> <version>` mounts a DMG and checks that its app's `--version` prints `ReasonCraft <version>`, on a throw-away profile and with a time limit: `package.sh` runs it on the DMG it made (unless `--bin-dir`), and the workflow in a job of its own, without secrets.

There is no Mac to build or test on yet: the release workflow builds on `macos-latest`, and a check on a real Mac is part of the release checklist.
Known gap: macOS hands a double-clicked document to an app through an Apple Event, not on the command line, and the app does not handle that event yet (ruling S6-T11-2).
Double-clicking a `.rcraft` file starts ReasonCraft without opening the file.

## Linux

```sh
packaging/linux/package.sh [--skip-build] [--formats "appimage deb rpm tar"]
```

The script builds for the host's architecture (x86_64 or aarch64), stages one FHS tree and makes every format from it:
- the binary, stripped, as `/usr/bin/reasoncraft`;
- the desktop entry `io.github.Extreme_Hunt.ReasonCraft.desktop` (`Exec=reasoncraft %F`, `MimeType=application/x-reasoncraft;`), the shared-mime-info file that makes `*.rcraft` files `application/x-reasoncraft`, the AppStream metainfo, and the icons in `hicolor`;
- the readme, the licences and `THIRD-PARTY.md` in `/usr/share/doc/reasoncraft/`.

The `.tar.gz` stores every file as owned by root (uid and gid 0) and writable only by its owner, whoever built it, so unpacking it as root gives no other account a hold on the files.

The packages are reproducible: the same binary, packaged again from the same commit with the same tools, gives the same tar.gz, deb, rpm, AppImage and `.zsync`.
Every date in them, the metainfo's release date included, is `SOURCE_DATE_EPOCH`, by default the date of the checked-out commit; modes, owners and the order of the files are fixed, and the rpm names `reasoncraft` as its build host.
Without a git checkout, `package.sh` stops unless `SOURCE_DATE_EPOCH` is set.
`packaging/linux/check-reproducible.sh` packages a stand-in binary twice and compares the tar.gz, deb and rpm (packaging lint, or in the Docker image).
Not covered: the Flatpak bundle, and whether two builds give the same binary.

The build needs no `-dev` packages, only the C toolchain: winit, wgpu and glow open the system libraries at run time, and rfd talks to the desktop portal over D-Bus in Rust.

`desktop-file-validate` and `appstreamcli validate` check the staged files when they are installed.
The binary links only libc: winit, wgpu and glow open the X11, Wayland, xkbcommon, EGL and OpenGL libraries at run time, so the `.deb` and `.rpm` name them in `packaging/linux/nfpm.yaml`, and a test checks both lists.
The `.deb` names Debian's packages; the `.rpm` names the libraries by soname (`libxkbcommon.so.0()(64bit)`, …), which Fedora and openSUSE both resolve to their own package names (ruling PK-15).
Both require glibc 2.35 or later (`libc6 (>= 2.35)`, `libc.so.6(GLIBC_2.35)(64bit)`): built on Ubuntu 22.04, the binary's newest glibc symbol version is `GLIBC_2.35` (`hypot`; check with `objdump -T reasoncraft | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1` and update both lists and their test when the build image changes).
Distributions with an older glibc refuse the packages instead of installing a binary that does not start: Debian 11, Ubuntu 20.04, RHEL 8 and 9 (and their rebuilds), openSUSE Leap 15.5 and Fedora 35 or older; the AppImage and the tarball do not run there either, the Flatpak does.
The packages' maintainer is `REASONCRAFT_MAINTAINER` (default "ReasonCraft contributors").
The AppImage embeds the pinned static runtime, so users need no libfuse2; it is built with `APPIMAGE_EXTRACT_AND_RUN=1`, so the build needs no FUSE either.
In GitHub Actions it also carries update information and gets a `.zsync` beside it for delta updates; a local build has neither.

`packaging/linux/flatpak-bundle.sh` repackages the tarball as a Flatpak bundle (runtime `org.freedesktop.Platform` 25.08, no network access) and, unless `--no-test`, installs it per user and runs `reasoncraft --version` inside the sandbox.
It needs flatpak, flatpak-builder and unprivileged user namespaces.

### Building and testing in Docker

Build the image from the repository root, so that it picks up `rust-toolchain.toml` (`Dockerfile.dockerignore` keeps the context to that file):

```sh
docker build -f packaging/linux/Dockerfile -t reasoncraft-linux .
```

Then run the tests and build the packages in a copy of the checked-in files, with the `target` folder in a volume (not in the host's checkout):

```sh
docker run --rm -m 16g -e SOURCE_DATE_EPOCH="$(git log -1 --format=%ct)" -v "$PWD:/repo:ro" -v rc-target:/src/target -v "$PWD/target/linux-dist:/src/dist" reasoncraft-linux bash -c '
  git config --global --add safe.directory /repo &&
  git -C /repo ls-files -z | tar -C /repo --null -T - -cf - | tar -xf - -C /src &&
  cargo test --workspace -j 4 &&
  packaging/linux/package.sh &&
  dpkg-deb --info dist/release/*.deb && rpm -qip dist/release/*.rpm &&
  APPIMAGE_EXTRACT_AND_RUN=1 dist/release/*.AppImage --version'
```

The packages land in `target/linux-dist/release/` on the host.
The copy in the container has no git history, hence the commit's date in `SOURCE_DATE_EPOCH`.
`-m 16g` caps the container's memory and can be changed to suit the machine; with less memory, also lower `-j 4`.
The tests are headless and need no display.
The clipboard is checked only through the tests' fake clipboard; the real X11 or Wayland clipboard is a manual check (see the release checklist).

flatpak-builder does not run in a plain Docker Desktop container (no user namespaces).
A local Flatpak check needs a privileged `ubuntu:24.04` container with flatpak, flatpak-builder and `librsvg2-common`, run under `dbus-run-session`; the release workflow builds it on every run.

## Signing

Signing is optional (ruling L3): without secrets every script warns and ships unsigned, also on the `release` branch, and SmartScreen and Gatekeeper then warn users.
A set of secrets is used whole or not at all: on the `release` branch the workflow sets `REASONCRAFT_REFUSE_PARTIAL_SIGNING=1`, and a set that is only partly there (five of the six `AZURE_*`, a certificate password without its certificate, or the Apple certificate without all three notarization credentials, or the reverse) fails the job instead of shipping unsigned or signed but not notarized (ruling PK-16).
Elsewhere such a set gives a warning naming the missing secrets (never a value).
Every job's summary says how its files came out: signed and with what, notarized or not, or unsigned and why.
The release workflow takes the secrets from the GitHub environment `release`, which only the `release` branch uses; create it as [First-time GitHub setup](#first-time-github-setup) says, with the secrets below and, if wanted, required reviewers.
Keep them there only, never as repository secrets: a repository secret reaches every workflow on every branch.
In the workflow, a secret is only in the environment of the step that signs, in a job that runs no cargo and nothing the build made: the build is a job of its own without secrets (`package.ps1 -BuildOnly`, `package.sh --build-only`), whose binaries the signing job takes as artifacts (`-SkipBuild -BinDir` / `--skip-build --bin-dir`), and the shipped programs run in a third job, so no build script, proc macro or built program can read a secret or change what the signing job runs.

| Secret | Used by |
|---|---|
| `WINDOWS_CERTIFICATE` (base64 .pfx), `WINDOWS_CERTIFICATE_PASSWORD` | `sign.ps1`, with signtool and a certificate file |
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`, `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_CERT_PROFILE` | `sign.ps1`, with Azure Trusted Signing (all six, or it counts as none) |
| `APPLE_CERTIFICATE` (base64 .p12), `APPLE_CERTIFICATE_PASSWORD`, `KEYCHAIN_PASSWORD` | `import-cert.sh`: the Developer ID identity |
| `APPLE_ID`, `APPLE_PASSWORD` (app-specific), `APPLE_TEAM_ID` | `package.sh` and `verify.sh`: notarization |

`sign.ps1` signs the exe and the MSI with the description "ReasonCraft"; its "more information" link (`/du`) is the repository, https://github.com/Extreme-Hunt/ReasonCraft, unless `REASONCRAFT_SIGN_URL` names another.

## First-time GitHub setup

Once, before the first push to `release`, on github.com:

1. Create the repository as exactly `Extreme-Hunt/ReasonCraft` (the AppImage's update information, the Flatpak's and the bundle's IDs and the attestation commands name it) and make it **public** before the first release run: the `windows-11-arm` runner, the build provenance and the free Actions minutes the workflows count on are for public repositories.
2. Settings → Actions → General: allow GitHub's actions and these others, which the workflows use (pinned to commit SHAs): `Swatinem/rust-cache@*` and `EmbarkStudios/cargo-deny-action@*` ("Allow Extreme-Hunt, and select non-Extreme-Hunt, actions and reusable workflows", with "Allow actions created by GitHub" ticked and the two in the list). Leave the default `GITHUB_TOKEN` permission at read: each job asks for what it needs.
3. Settings → Environments → New environment `release`: under "Deployment branches and tags" choose "Selected branches and tags" and add the branch `release` only; add the signing secrets of [Signing](#signing) here once they exist (never under Settings → Secrets → Actions, the repository level), and required reviewers if wanted.
4. Settings → Rules → Rulesets (or Branches): protect `main` (require a pull request or at least the status checks `test (windows-latest)`, `test (ubuntu-latest)` and `dependencies and licence notices`; block force pushes and deletion) and `release` (block force pushes and deletion; restrict who may push to the maintainers).
   The required checks are also what Dependabot's auto-merge waits for: rename one of those jobs, and the ruleset has to change with it, or every pull request waits for ever.
   Settings → General → Pull Requests: tick **Allow auto-merge** and **Automatically delete head branches**, for `.github/workflows/dependabot.yml`.
   Optionally a tag ruleset on `v*` that blocks deleting and moving release tags; GitHub still creates the tag when you publish a draft.
5. Settings → Security → Advanced Security (Code security): enable **Private vulnerability reporting**, so that a security problem can be reported in private (the repository's Security tab → "Report a vulnerability"), as [SECURITY.md](../SECURITY.md) tells reporters to.
6. A dry run on `main` first: Actions → Release → Run workflow on `main` (no version input).
   Check that all 19 jobs succeed (`version`; `windows (x64, build)`, `(x86, build)` and `(arm64, build)`; `windows (x64)`, `(x86)` and `(arm64)`; `windows (x64, run)`, `(x86, run)` and `(arm64, run)`; `macos (universal, build)`, `macos (universal)` and `macos (universal, run)`; `linux (x86_64)` and `(aarch64)`; `flatpak (x86_64)` and `(aarch64)`; `linux (x86_64, Wayland run)`; `checksums and draft release`), that the run has 14 artifacts (the unsigned builds `build-windows-x64`, `-x86`, `-arm64` and `build-macos`; `release-windows-x64`, `-x86`, `-arm64`, `release-macos`, `release-linux-x86_64`, `-aarch64`, `release-flatpak-x86_64`, `-aarch64`, `wayland-screenshot` and `checksums`), that `checksums` holds `SHA256SUMS.txt` with 19 files (three MSIs and three zips, the DMG, two each of tar.gz, deb, rpm, AppImage, `.zsync` and Flatpak), and that each job's summary says how it signed.
   Only then start the first release: `git push origin main:release`.

## The release flow

1. On `main`: `cargo xtask version set X.Y.Z`, give the version's section in `CHANGELOG.md` the release date (the day you plan to publish the draft, in place of "Unreleased") and its link at the bottom, and commit once the [checklist](#release-checklist)'s first four items hold.
2. Merge `main` into the `release` branch and push it.
   `.github/workflows/release.yml` builds every artifact, writes `SHA256SUMS.txt`, attests the files' build provenance, and creates (or refreshes) the draft release `vX.Y.Z`, titled "ReasonCraft vX.Y.Z", marked as a pre-release for `X.Y.Z-pre`.
   It refuses to touch a release of that tag that is already published, and its first job already stops when `vX.Y.Z` is published.
3. Download the draft's files and work through the rest of the checklist.
4. Publish the draft; GitHub then creates the tag `vX.Y.Z` on the commit the workflow built.
   Should publishing slip past the date in `CHANGELOG.md`, leave it: the tagged commit is the one built, and the date says when the release was made ready.

For a dry run, start the release workflow by hand (workflow_dispatch) on any branch, optionally with a version such as `0.2.0-rc.1`: it builds everything under that version (`cargo xtask version set` inside the runners only) and keeps the files as workflow artifacts (`release-windows-x64`, …, `checksums`); only a run on `release` attests them and drafts a release.
On `release` the version input must stay empty: the workflow refuses it, because the draft's tag would then not match the commit's `Cargo.toml`.

Users can check where a published file was built: `gh attestation verify <file> --repo Extreme-Hunt/ReasonCraft` (GitHub CLI 2.49 or later) confirms that this repository's release workflow built it, from which commit, and that it is unchanged.
The files of 0.1.0 and 0.2.0 have no provenance: on 2026-12-21 their tags were moved to commits with the new app ID, copyright line and URLs, and dry runs on those tags, which attest nothing, built the files that replaced the first ones.

## Continuous integration

- `.github/workflows/ci.yml` runs the quality gate (`cargo fmt --check`, clippy with `-D warnings`, `cargo doc --workspace --no-deps --document-private-items` with `RUSTDOCFLAGS=-D warnings`, `cargo test --workspace` and `cargo check --release --all-targets`) on `windows-latest` and `ubuntu-latest`, and on `macos-latest` only when run by hand, with the toolchain from `rust-toolchain.toml`.
  The job `test (windows-gnu)` runs `cargo test --workspace` with that version's `x86_64-pc-windows-gnu` toolchain and the MinGW-w64 of the runner image.
  On Linux it installs no system packages: the build needs only the runner's C toolchain, and the tests, the egui_kittest UI tests included, are headless and need no GPU (checked in a plain `ubuntu:24.04` container with only `build-essential`, `ca-certificates` and `git`).
  A Linux job runs `cargo deny check` and checks that `crates.txt` is current (see [Licence notices](#licence-notices)).
  On Linux it also exports a Dutch sample outline and essay as Word files (`export_sample_docx`), installs `libreoffice-writer-nogui` and converts both to text with `soffice --headless`: the outline's text must not be empty and the essay's must hold "Slimme sensoren in huis" and "Lekkages worden vroeg gemeld" (soffice exits 0 even when it cannot read a file).
  The test `scale_200` (`tests/ui_language/`) looks over the interface at 200 % in a 1280 × 800 window in both languages: no text cut off, shortened or over another.
  Run by hand, it also runs the timing tests: the `#[ignore]`d tests, in a release build (`cargo test --workspace --release -j 4 -- --ignored`).
  The tests marked `#[ignore = "manual: …"]` write sample files for looking at by eye when their environment variable is set, and do nothing otherwise.
- `.github/workflows/deny.yml` runs `cargo deny check` every Monday on the default branch, so a new advisory or a yanked version shows without a push. GitHub mails a failure to whoever last changed its schedule, and turns the schedule off after 60 days without activity in the repository (Actions → Weekly dependency check → Enable workflow).
- `.github/workflows/packaging-lint.yml` runs when the workflows, `packaging/` or the icons change: actionlint (1.7.12, checked by SHA-256), shellcheck on `packaging/**/*.sh`, xmllint on the WiX, plist and Linux XML files, `desktop-file-validate`, `appstreamcli validate` on the metainfo, `check-version-order.sh` and `check-reproducible.sh` (nfpm 2.47.0, checked by SHA-256), a PowerShell parse of `packaging/windows/*.ps1`, a check that no WiX GUID is used twice, and, on Windows, `test-install-policy.ps1`.
- `.github/workflows/release.yml` is described [above](#the-release-flow). Its jobs: `version` (the input or Cargo.toml's version, checked, and on `release` not published yet), `windows-build` (x64, x86 and arm64, without secrets; x64 also runs `test-packaging-script.ps1`), `windows` (signs and packages each build, in the `release` environment on `release`), `windows-run` (each zip's exe, and each MSI installed, run and uninstalled; arm64 on `windows-11-arm`), `macos-build` (also runs clippy and the tests), `macos` (signs, notarizes and packages) and `macos-run` (the DMG's app), `linux` (x86_64 on `ubuntu-24.04`, aarch64 on `ubuntu-24.04-arm`, both inside an `ubuntu:22.04` container pinned by the same digest as `packaging/linux/Dockerfile`, so the binaries need only glibc 2.35), `flatpak` (both architectures, on Ubuntu 24.04), `wayland` (the x86_64 binary in a headless sway on Ubuntu 24.04, without X: its window shows as a Wayland window, it still runs after 15 seconds, and a screenshot is kept as the `wayland-screenshot` artifact) and `draft` (checksums; on `release` the build provenance and the draft).
  Every job has a time limit, and every checkout leaves no credentials behind (`persist-credentials: false`).

The workflows are self-contained: they use no reusable workflow and nothing outside this repository.
Every release job has a time limit (`timeout-minutes`; the macOS signing job 90 minutes, for two notarizations), and the draft is made only when every job succeeded: one that failed, was cancelled or skipped, or never got a runner stops it (ruling RF-12-5). Then use "Re-run failed jobs" on the run.
Their actions are pinned to commit SHAs, with the release tag in a comment; to upgrade one, look up the new tag's commit (`gh api repos/<owner>/<repo>/commits/<tag> --jq .sha`).

### Compatibility with the Craft suite's reusable workflow

The scripts keep to the interface of the Craft suite's reusable release workflow (`storytold/craft-common-actions`, `.github/workflows/release.yml`), so `release.yml` could later become a short caller of it without changing a script:
- the caller passes `app-name: reasoncraft`, `app-title: ReasonCraft`, `craft-fonts-ref: ''`, and `has-web`, `has-riscv64`, `has-freebsd` and `has-arch` all `false`;
- every script path, argument and platform artifact name above already matches (`-BuildOnly`, `-BinDir`, `--build-only` and `--bin-dir` are additions it does not call, and the `build-*` artifacts and the split into build, signing and run jobs are ReasonCraft's own; the checksums artifact is ReasonCraft's own);
- `cargo xtask version set` and `packaging/env.sh` serve its `version` job;
- it sets no `REASONCRAFT_*` variable, which is not needed: the version comes from Cargo.toml after `version set`;
- its `git-sources` gate passes: there are no git dependencies, and `.cargo/config.toml` holds only the `xtask` alias;
- its Linux job installs no `libgtk-3-dev`, which ReasonCraft does not need: ReasonCraft's own jobs install no `-dev` package either;
- it always checks out craft-i18n, which is harmless (the scripts ignore `CRAFT_I18N_DIR`, as they do `CRAFT_FONTS_DIR`);
- it **requires** the signing secrets on the `release` branch, where ours only warns;
- the suite's CI uses its `gate.yml` with `cargo xtask ci`, which ReasonCraft would have to add to use it.

## Licence notices

The About page shows the full licence texts of everything ReasonCraft bundles (File > About > Licences), embedded in the binary.
The texts of the fonts, the spell checker and the installer parts (WiX's dialogs and custom action in the MSI, and the AppImage runtime with the six libraries it links statically, in `appimage-runtime/`) live in `app/reasoncraft/assets/licences/`; the dictionaries' come from `crates/reasoncraft_spell/dict/*/LICENSE`.
The installers also carry `LICENSE-MIT`, `LICENSE-APACHE` and `THIRD-PARTY.md`, whose appendix repeats the dictionaries' licences, so they can be read without starting the app (a test compares them word for word).
The Rust crates' licences are in `app/reasoncraft/assets/licences/crates.txt`, generated with [cargo-about](https://github.com/EmbarkStudios/cargo-about) from the app's run-time dependencies on every release target (configuration: `xtask/about.toml`).
It names the crates without versions, so most updates leave it as it is (ruling DB-1).
Regenerate it whenever `Cargo.lock` changes, and commit it if it changed (CI regenerates it and fails if that changes the file):

```sh
cargo install cargo-about --version 0.9.3 --locked --features cli
cargo xtask notices
```

The licences accepted are MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, BSL-1.0 and Unicode-3.0; MPL-2.0 only for `spellbook` (ruling Y2), and OFL-1.1 and the Ubuntu Font Licence only for egui's bundled fonts (`epaint_default_fonts`, ruling S6-T13-4).
The dictionaries are not crates, so neither list covers them: the owner approved the licence of the English ones (ruling RF-8-7), and THIRD-PARTY.md says what is in it and holds the text.
`xtask/about.toml` and `deny.toml` hold the same list and the same targets (Windows x64, x86 and arm64, Linux x86_64 and aarch64, macOS x86_64 and aarch64); change them together.
[cargo-deny](https://github.com/EmbarkStudios/cargo-deny) checks it in CI, with the RustSec advisories, yanked versions and the crates' sources (`cargo deny check`; an advisory that does not apply is ignored in `deny.toml` with its reason).

## App icon

The master is `app/reasoncraft/assets/icon.svg`, an original design.
After changing it, regenerate the PNG sizes (`assets/icons/icon-<size>.png`), the window icon (`assets/icon.png`), `assets/icon.ico` (16, 32, 48 and 256 px) and `assets/icon.icns`, and commit them:

```sh
cargo xtask icons
```

The `xtask` crate is a developer tool and is never shipped.
On Windows, `app/reasoncraft/build.rs` puts the icon and the version information (product name, publisher, version from `Cargo.toml`) into the exe.

## Renderer

The app draws with wgpu first. Where no GPU driver is usable, wgpu falls back to software rendering (WARP on Windows), so the app also runs in VMs and remote sessions. If wgpu cannot open the window, the app tries OpenGL (glow). If that fails too, it shows an error dialog in the OS language instead of quitting silently (`src/startup.rs`).

## Not published to crates.io

The `reasoncraft` crate has `publish = false`.
Its About page embeds the workspace's `THIRD-PARTY.md` with `include_str!` from outside the crate folder, which `cargo package` would reject.
The packaging scripts build from the workspace, so the installers are unaffected.

## Release checklist

1. The CI and packaging lint workflows are green for the commit to be released; run CI once by hand too, for `macos-latest` and the timing tests (or run `cargo test --workspace --release -j 4 -- --ignored` locally).
2. `THIRD-PARTY.md` and the crates' licence texts (`cargo xtask notices`, see [Licence notices](#licence-notices)) are current: running it leaves no change to commit.
3. `CHANGELOG.md` has the version's section with the release date in its heading (in place of "Unreleased"; the day you plan to publish) and the version's link at the bottom (`[X.Y.Z]: https://github.com/Extreme-Hunt/ReasonCraft/releases/tag/vX.Y.Z`).
4. The GitHub settings are still as [First-time GitHub setup](#first-time-github-setup) left them: the `release` environment's deployment branches are only `release`, the signing secrets are in that environment and none at repository level (Settings → Secrets and variables → Actions lists no repository secret), and `main` and `release` are protected.
5. Merge into `release` and wait for the draft release; every job is green (19 jobs) and the draft holds the files of the table at the top (three MSIs and zips, the DMG, two each of tar.gz, deb, rpm, AppImage, `.zsync` and Flatpak: 19) and `SHA256SUMS.txt`, and `sha256sum -c SHA256SUMS.txt` passes on the downloads.
   The run's summary says, per job, how the files were signed; it is what was intended (signed and notarized once the secrets exist, otherwise unsigned).
   The build provenance holds: `gh attestation verify <file> --repo Extreme-Hunt/ReasonCraft` passes for a download of each platform (it works on a draft's files too, the attestation is made in the run).
   Once signing secrets exist, check the downloads themselves: on Windows `Get-AuthenticodeSignature reasoncraft-<v>-windows-x64.msi` (and the exe inside the zip) shows `Valid` with the expected signer and a timestamp; on a Mac `spctl --assess --type open --context context:primary-signature -vv reasoncraft-<v>-macos-universal.dmg` says `source=Notarized Developer ID`, and `xcrun stapler validate` passes on the DMG.
6. Windows, with the draft's files (CI already did part of it: `package.ps1` checked each MSI's licence page, both licences on it and the finish page starting the app, and `windows (…, run)` installed each MSI for its user, ran the installed exe and uninstalled it, arm64 on `windows-11-arm`):
   - check the x64 MSI in the test VM (see above, the older MSI built from the downloaded zip's exe): `0 failure(s)`, the VM left off without its checkpoint;
   - check the x64 and x86 MSIs together in the VM (`verify-cross-arch-in-vm.ps1`, see above): `0 failure(s)`, the VM left off without its checkpoint;
   - the scope choice, by hand (the runners are administrators without UAC, so CI cannot show it): run the MSI interactively in the VM, choose "Only for me": it installs without asking for an administrator; run it once more and choose "Everyone on this computer": it asks for an administrator and installs into Program Files (after uninstalling the per-user copy);
   - start the portable zip's exe on a machine without the Visual C++ redistributable;
   - open the Word exports (an outline and an essay) in Microsoft Word: they open without a repair prompt and read as in ReasonCraft (CI opens them in LibreOffice only).
7. macOS, on a real Mac (CI cannot show a window):
   - open the DMG, drag the app to Applications, and start it: signed and notarized, with no warning; unsigned, Gatekeeper blocks the first start, and the way README.md gives must open it (macOS 15 and later: System Settings → Privacy & Security → **Open Anyway**, then **Open**; macOS 11 to 14: right-click → **Open**);
   - make, save and reopen a map; export it as PNG and PDF; copy a map as an image and paste it into another app;
   - check that Quit with unsaved changes asks first;
   - check the known gap: double-clicking a `.rcraft` file starts the app without opening the file.

   Without a Mac, the macOS jobs' own checks are all there is (`codesign --verify` of the app and the DMG, `verify.sh`, and `ReasonCraft --version` from the DMG in `macos (universal, run)`): ask someone with a Mac to go through the steps above with the draft's DMG before publishing, or else say in the release notes that the macOS build has not been tried on a Mac yet.
8. Linux, on a desktop (X11 and Wayland if possible; the `wayland` job already started the x86_64 binary on Wayland without X, see its `wayland-screenshot`):
   - install the `.deb` with `sudo apt install ./reasoncraft-<v>-linux-x86_64.deb` and start ReasonCraft from the app menu;
   - install the `.rpm` on Fedora (`sudo dnf install ./reasoncraft-<v>-linux-x86_64.rpm`) and on openSUSE (`sudo zypper install ./reasoncraft-<v>-linux-x86_64.rpm`), and start it;
   - install the Flatpak with `flatpak install --user reasoncraft-<v>-linux-x86_64.flatpak` and start it; open and save a map in Documents;
   - start the AppImage on a second distribution;
   - double-click a `.rcraft` file: it opens in ReasonCraft;
   - copy and paste text between ReasonCraft and another app (the real clipboard), on X11 and on Wayland; copy a map as an image and paste it into another app (on Wayland this needs XWayland, ruling OI-7);
   - open and save through the file dialogs.
9. The 200 % interface size is mostly covered by the `scale_200` test in CI: the ribbon tabs, the File pages (Settings among them), the side panels, the Text panel's tabs and the PNG export dialog, in English and Dutch. Still take a short look by hand at the rest (message dialogs, the spelling panel, comments, the find bar) and at text hidden entirely past an edge that does not scroll, which the test cannot see.
10. Publish the draft.

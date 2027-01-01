# Releasing tester builds

> **Status (VE-19).** Packages, file names (`Vellum_<v>_…`), the app name, bundle id,
> Docker image and AppImage are Vellum's. The app looks for updates at
> `https://vellumslice.app/updates/alpha/latest.json`; the site is `site/` in this repository,
> deployed by GitHub Pages ([`docs/fork/website.md`](fork/website.md)). Vellum's two update
> signing keys (main and offline backup) are public in `crates/vellum-update/update-key.pub`.
> **Releases are signed in CI** (VE-97): the Release workflow builds `--dry-run` packages, and its
> "Sign update packages" job signs them with the main key (a secret of the protected `release`
> environment) and writes `latest.json`; see [`docs/fork/ci-release.md`](fork/ci-release.md). CI
> packages are not code-signed or notarized by Apple or Microsoft. The rest of this page is the
> **manual path** (a signed release made on a Mac with `scripts/release.sh`); its steps that talk
> about a separate website repository and a Cloudflare deploy are upstream's and are not used.

`scripts/release.sh` builds Vellum for macOS (Apple Silicon only, arm64, macOS 14 or later; `.app` in a
`.dmg`), Windows (NSIS installer, cross-built with `cargo-xwin`) and Linux
(AppImage, built in an Ubuntu 22.04 Docker container), signs everything and writes the update
manifest. Publishing has two parts: the packages go to a **GitHub pre-release** of
`github.com/eduardoribeiro/vellum` (Vellum is alpha, pre-release software), and the manifest is a static file of the **website**
(`site/updates/alpha/latest.json` in the website repository, served at
`https://vellumslice.app/updates/alpha/latest.json`), where the in-app updater finds it.

The website is a separate repository. The release script finds its checkout at
`$VELLUM_WEBSITE_DIR` (default `../mica-website`, next to this repository) and writes the
manifest into its `site/` folder (`VELLUM_RELEASE_SITE` overrides that folder directly);
`--publish` stops before publishing anything when the checkout is missing.

```sh
scripts/release.sh --dry-run                       # everything except signing/notarizing; never publishable
scripts/release.sh --version 0.1.0                 # build + sign; prints the publishing commands
scripts/release.sh --prebuilt --publish            # then: GitHub pre-release + manifest into the website repo
scripts/release.sh --dry-run --platforms macos --profile fast   # quick local package
scripts/release.sh --build-only --platforms windows,linux        # on a Linux machine: build, don't sign
scripts/release.sh --version 0.1.0 --prebuilt windows,linux      # on the Mac: build macOS, sign all three
```

Windows and Linux can be built on the Mac (Linux then runs emulated, ~40 minutes from cold)
or on a Linux x86_64 machine; see "Building Windows and Linux on a Linux machine".

Without `--publish` the script never publishes anything: it prints the exact commands instead.

## Release notes: CHANGELOG.md

The release notes are written once, in [`CHANGELOG.md`](../CHANGELOG.md), as a `## X.Y.Z`
section (`###` headings, `-` bullets, `**bold**`, `[links](https://…)`). That one section is:

- the **What's new** window the app shows once after updating to that version (and from
  Help › What's new…): the app bundles `CHANGELOG.md` at build time
  (`crates/vellum-gui/src/panels/whats_new.rs`);
- the GitHub release text (`dist/X.Y.Z/release-notes.md`);
- the `notes` of the update manifest (`scripts/update-manifest.py --changelog`), which the
  update notification's *What's new* shows before installing.

`scripts/release.sh` stops before building when `CHANGELOG.md` has no section for the version
(a `--dry-run` uses a one-line placeholder instead). Commit the section with the version bump:
the app compiles the file in, so notes added after the build are not in it.

Output goes to `dist/<version>/` (ignored by git):

| File | What |
|---|---|
| `Vellum_<v>_arm64.dmg` | macOS download |
| `Vellum_<v>_arm64.app.tar.gz` | macOS update package (the updater installs this) |
| `Vellum_<v>_x64-setup.exe` | Windows installer and update package |
| `Vellum_<v>_x86_64.AppImage` | Linux download and update package |
| `*.sig` | the update packages' minisign signatures (base64), also uploaded to the release |
| `latest.json` | the update manifest (`scripts/update-manifest.py`): per platform the GitHub asset URL, signature, format, size and SHA-256 |
| `release-notes.md` | the GitHub release text: the version's `CHANGELOG.md` section |

Every package URL in the manifest is
`https://github.com/eduardoribeiro/vellum/releases/download/v<version>/<file>`; GitHub
answers it with a redirect to its download host, which the updater follows (same size limits
and time budget).

## Publishing a release

Order matters: **the GitHub release first, then the website deploy**, so the live manifest never
names a file that is not there yet.

1. Write the release notes in `CHANGELOG.md` (`## X.Y.Z`), commit the release state (version
   bump, notes, `update-key.pub`), and push the public tree for
   this version to `github.com/eduardoribeiro/vellum`: `gh release create` tags the public
   repository's default branch.
2. Build and sign: `scripts/release.sh --version X.Y.Z` (secrets: see the
   one-time setup below). Check the packages in `dist/X.Y.Z/`, e.g. install the `.dmg` on a
   test Mac.
3. Publish the packages: `scripts/release.sh --prebuilt --publish`. It runs
   `gh release create vX.Y.Z --repo github.com/eduardoribeiro/vellum --title "Vellum X.Y.Z"
   --prerelease --notes-file dist/X.Y.Z/release-notes.md <packages, .sig files, .dmg>` (gh's own login;
   `gh auth login` once), and only when that succeeds copies `dist/X.Y.Z/latest.json` to
   the website repository's `site/updates/alpha/latest.json`. Without `--publish` it prints
   the same commands to run by hand.
4. Check the release page (every asset present), then commit
   `site/updates/alpha/latest.json` in the website repository.
5. Deploy the website from the website repository (the maintainer's step, never automatic):
   ```sh
   cd ../mica-website && CLOUDFLARE_ACCOUNT_ID=<account id> npx wrangler deploy
   ```
6. Check: `curl -fsS https://vellumslice.app/updates/alpha/latest.json` shows the new version;
   a tester build offers it with Help › Check for updates….

Every release is marked as a **pre-release** on GitHub (`--prerelease`): Vellum is alpha
(pre-release) software. GitHub's `/releases/latest` never points at a pre-release, so the
website's download section links to `github.com/eduardoribeiro/vellum/releases`, where the
newest pre-release is listed first. The in-app updater does not depend on this: it reads the
manifest on the website, which names the release's assets directly.

Until the first release, the website repository's `site/updates/alpha/latest.json` is a
placeholder (version `0.0.0`, no packages), which the updater treats as "no update". A missing manifest (HTTP 404) is also
"no update", never an error notification.

Later, optionally: run the build and `gh release create` from a GitHub Actions workflow in a
protected `release` environment (required reviewers, the signing key as an environment
secret), so no release key lives on a laptop. Not set up yet.

## Before every push

Check that nothing personal is committed: home-folder paths, local network addresses,
secrets, private test models (including names inside 3MF metadata) and stray files.

## The update server: one setting

`crates/vellum-update/src/lib.rs`: `UPDATE_BASE_URL = "https://vellumslice.app/updates"` and
`CHANNEL = "alpha"`. The app reads `<base>/<channel>/latest.json`; the release script reads the
same two constants (and writes the manifest to the matching path under the website
repository's `site/`), so they are
the only place to change. The GitHub repository the packages go to is the workspace
`repository` in `Cargo.toml`. The updater follows redirects.
`VELLUM_UPDATE_URL=<manifest url>` overrides the manifest URL at run time (a staging server,
tests); signatures are still checked against the trusted keys compiled into the app.

## Identity (decide before the first tester build)

- **Bundle identifier: `io.github.eduardoribeiro.vellum`** (`[package.metadata.packager]` in
  `crates/vellum-gui/Cargo.toml`); Vellum has no domain of its own, so it follows the GitHub
  owner. It was set before any Vellum release (VE-23). Never change it after testers
  installed a build: macOS would see a different app, and updates, Keychain items (printer
  passwords are stored per app) and file associations would not carry over.
- **Update signing keys** (step 3): every build trusts a small list of public keys: the main
  key first, followed by offline backups. Any one can sign an update. Losing all trusted
  private keys means testers must reinstall by hand.

## Vendor profiles in the packages

`scripts/release.sh` first runs `cargo xtask bundle-profiles target/bundled-profiles`: the
OrcaSlicer vendors in `SHIPPED_ORCA_VENDORS` (`crates/vellum-profiles/src/vendor_profiles.rs`, the
one place to change the list), everything they inherit from (`OrcaFilamentLibrary`), their bed
models, textures and covers, OrcaSlicer's LICENSE.txt and a NOTICE, copied from the pinned
`upstream/orca` (needs `scripts/fetch-upstream.sh orca`; refused when the checkout is not at the
pinned commit). cargo-packager puts it into the app (`resources` in `crates/vellum-gui/Cargo.toml`:
macOS `Contents/Resources/profiles/orca`, Windows `<install dir>\profiles\orca`), the AppImage
script into `usr/share/vellum/profiles/orca`; the macOS build stops if it is missing. About
24 MB (7,800 files, ~8.7 MB compressed).

Prusa profiles are never packaged (PROVENANCE.md): the app downloads the pinned 2.5.12 bundle from
Prusa's profile repository on first use and checks its SHA-256 (`vellum profiles fetch` on the
command line). Moving the Prusa pin means updating `prusa::VERSION`, `BUNDLE_SHA256` and
`vendor_profiles/prusa_assets.tsv` together. Check a package without network: `VELLUM_CONFIG_DIR=$(mktemp -d)
"…/Vellum.app/Contents/MacOS/vellum-gui" --list-printers` lists the shipped printers and says
the Prusa profiles still need downloading.

## H.264 and OpenH264

Packaged builds contain **no OpenH264 code** (H.264 patent licensing covers only Cisco's own
prebuilt binaries, not builds from source). H.264 camera video is decoded by the operating
system (`crates/vellum-videodec`: VideoToolbox on macOS, Media Foundation on Windows, the
distribution's GStreamer on Linux). OpenH264 is only a development alternative behind the
cargo feature `openh264` (`vellum-videodec` / `vellum-camera`, forwarded by `vellum-gui`), **off by
default**; `cargo run -p vellum-gui --features openh264` turns it on. The release script never
passes `--features` and fails if a built binary contains OpenH264 symbols.

## Linux: GStreamer and the AppImage

`vellum-videodec` links GStreamer core and gst-plugins-base (app, video) dynamically. So:

- The Linux binary is built in an **Ubuntu 22.04 container** (`scripts/linux-appimage.sh`,
  started by the release script) against Ubuntu's GStreamer 1.20 rather than cross-built
  with cargo-zigbuild, which has no target GStreamer to link. glibc baseline 2.35: Ubuntu
  22.04+, Debian 12+, Fedora 36+. (Debian 11 is end of life; its packages are gone from the
  mirrors.)
- The AppImage **bundles GStreamer core + base and their dependencies** (glib, gobject, orc,
  …; no codec plugin) in `usr/lib/fallback`, but `AppRun` uses them **only when the system
  has no GStreamer**. With the system's GStreamer installed, Vellum uses it, so the
  distribution's plugins (its H.264 decoder: libav, VA-API, …) load against the core they
  were built for; bundling the core unconditionally would break those plugins on newer
  distributions. Without GStreamer, Vellum still starts and an H.264 camera says it needs
  GStreamer with an H.264 decoder; MJPEG and snapshot cameras work either way.
- Cleaner long-term alternative: load GStreamer at run time (dlopen) in `vellum-videodec`;
  then the AppImage would need no fallback libraries.

## The macOS disk image

`Vellum_<v>_arm64.dmg` opens as a fixed installer window: the Vellum app on the left,
the Applications folder on the right, an arrow between them and "Drag Vellum to
Applications" below, on Vellum's dark background, without toolbar, sidebar, path bar or status
bar, with 128 pt icons and Vellum's icon as the volume icon (`.VolumeIcon.icns`). The volume is
named "Vellum".

- **Built with [dmgbuild](https://github.com/dmgbuild/dmgbuild)** (MIT), which writes the
  window layout into the image's `.DS_Store` directly: no AppleScript or Finder automation, so
  it works without a GUI session or permission prompts and gives the same layout every run.
  Its settings are `crates/vellum-gui/packaging/macos/dmg/settings.py` (window 640 × 420 pt of
  content, icon centers at (160, 175) and (480, 175), 13 pt labels).
- **Pinned:** dmgbuild 1.6.7 with ds-store 1.3.3 and mac-alias 2.2.3, by version and sha256 in
  `crates/vellum-gui/packaging/macos/dmg/requirements.txt` (wheels only). The script installs
  them into a private virtual environment under `~/Library/Caches/vellum-release/dmgbuild-<hash
  of the requirements file>/` (`VELLUM_RELEASE_CACHE` overrides the folder) and rebuilds it when
  the pins change; never into the system or user Python. To update: new versions and wheel
  hashes from PyPI into `requirements.txt`.
- **Order unchanged:** the image is made from the already signed (and, in a real release,
  notarized and stapled) app, copied with `ditto`; then the `.dmg` itself is signed,
  notarized and stapled (a dry run skips those). dmgbuild sizes the image itself (contents
  plus 128 MB of room before compression), so hdiutil's sometimes too small `-srcfolder`
  estimate (the old explicit `-size` workaround) no longer applies. hdiutil prints
  deprecation warnings for `create`, `attach` and `convert` on macOS 26; they are harmless.
- **Background:** `variant-N.svg` in the same folder is the source, `variant-N.png` (1x,
  640 × 440: the 420 pt window plus a 20 pt bleed for older macOS title bars) and
  `variant-N@2x.png` (Retina) the committed renders; dmgbuild combines the pair into one
  multi-resolution TIFF (`tiffutil -cathidpicheck`), stored hidden as `.background.tiff`.
  The design is `variant-4.svg` (faint printed layer lines with a solid arc arrow, in the logo's greens);
  `background_variant` in `settings.py` names it.
- **Label plates:** Finder draws the icon labels black in light mode and white in dark mode,
  whatever the background. Each label sits on a mid-green plate dark enough for white and
  light enough for black text (about 4.7:1 and 4.5:1 contrast); keep that if the design
  changes.
- **Regenerate** after editing an SVG: `swiftc -O scripts/render-brand.swift -o /tmp/render-brand && /tmp/render-brand all`
  from the repository root (macOS: AppKit draws the SVG, IBM Plex Sans comes from `crates/vellum-gui/assets/fonts`).
  It rewrites the app icon files too, so run it whenever `assets/icon/vellum.svg` or this SVG changes.
- Finder's path bar and status bar are global Finder settings (View menu): someone who has
  them turned on sees them in the disk window too, covering the bottom of the background.
- **Check** a built image: `hdiutil attach -nobrowse -readonly <dmg>` and look for
  `.DS_Store`, `.background.tiff` and `.VolumeIcon.icns` on the volume; `open <dmg>` shows
  the window as testers see it.

## Windows and Linux packages: building and checking them

Both can be built on the Mac, as here, or on a Linux machine (next section). The first tested dry runs (October 2026, `--profile fast`, version
0.0.1) and what was checked:

```sh
scripts/release.sh --dry-run --platforms linux --profile fast     # ~40 min the first time
scripts/release.sh --dry-run --platforms windows --profile fast   # ~8 min
```

- **Linux** (`Vellum_<v>_x86_64.AppImage`, ~42 MB; squashfs of ~100 MB: the binary, the
  fallback GStreamer and 8,515 profile files). The container runs as `linux/amd64`, emulated
  on Apple Silicon (OrbStack/Rosetta): a first build takes ~40 minutes, later ones reuse
  `target/linux-container` and the `vellum-release-*` volumes. Checked in an `ubuntu:22.04`
  amd64 container with `--network none`, the AppImage extracted (`--appimage-extract`, no
  FUSE in containers) under a folder with spaces and non-ASCII letters, a `VELLUM_CONFIG_DIR`
  likewise: `AppRun --list-printers` uses the bundled fallback GStreamer (no unresolved
  libraries), finds the shipped Orca profiles in `usr/share/vellum/profiles/orca` (79
  printers, all U1 variants) and says the Prusa profiles are not downloaded yet; a Linux
  `vellum` CLI copied next to `usr/bin/vellum-gui` slices the U1 cube to the reference
  `bccfb1fe`; with the pinned Prusa bundle placed in the default settings folder
  (`~/.config/vellum/vendor-profiles/PrusaResearch/2.5.12.ini`, `$HOME` with spaces)
  the CORE One cube gives the reference `d9d8232a`. The window itself was not opened (no
  display in the container).
- **Windows** (`Vellum_<v>_x64-setup.exe`, ~28 MB; `vellum-gui.exe` ~70 MB). The installer
  (per user, `%LOCALAPPDATA%\Vellum`) holds `vellum-gui.exe` and `profiles\orca` with all
  8,515 files (listed with `7z l`, e.g. from Ubuntu's `7zip` package in a container). The C
  runtime is linked statically (`+crt-static`): the first build imported `VCRUNTIME140.dll`,
  which the installer does not ship and a fresh Windows may lack; the script now fails if the
  exe imports the Visual C++ runtime. The exe finds `profiles` next to itself
  (`vellum_profiles::vendor_profiles::bundled_root`, unit-tested for each package layout under
  a path with spaces and non-ASCII letters). **Not run on Windows yet** (no Windows machine
  or wine here): install, first start, window, profile list, slicing, the updater and the
  uninstaller still need a real Windows check.

Where packaged builds keep their data:

| | Settings (incl. the downloaded Prusa profiles in `vendor-profiles/`) | Library index and thumbnails | Crash logs |
|---|---|---|---|
| macOS | `~/Library/Application Support/Vellum` | same folder, `library/` | `~/Library/Logs/Vellum` |
| Windows | `%APPDATA%\Vellum` | `%LOCALAPPDATA%\Vellum\library` | `%LOCALAPPDATA%\Vellum\Logs` |
| Linux | `$XDG_CONFIG_HOME/vellum` (`~/.config/vellum`) | `$XDG_DATA_HOME/vellum/library` | `~/.local/state/vellum/logs` |

The settings file is `vellum.toml` (`mica.toml` before the rebrand).

**Coming from Mica Slicer:** on first start, when the Vellum folder does not exist yet and Mica Slicer's
does, Vellum copies the old settings folder (settings, printers, profiles, library, `secrets.toml` with
its owner-only permissions) into the new one and renames `mica.toml` to `vellum.toml`; on Windows and
Linux the separate library folder is copied the same way. The copy is staged in a sibling folder and renamed
into place, so an interrupted import is retried, and the old folder is never changed: Mica Slicer keeps
working beside Vellum, and changes made in one do not appear in the other after the import. Lock files,
the MCP socket and symlinks are skipped. A `VELLUM_CONFIG_DIR` (or the old `MICA_CONFIG_DIR`) that holds
only `mica.toml`, such as a Docker volume from Mica Slicer, gets `vellum.toml` copied beside it. On macOS the
Keychain items of the service "Mica Slicer" are still read when Vellum's own "Vellum" service has none and
are copied there on first use; deleting a printer's key removes it from both. Printer references saved
as `mica-printer-…` keep working; new ones are `vellum-printer-…`.

`VELLUM_CONFIG_DIR` replaces the settings folder and holds the library too. The Prusa download
stays in the settings folder rather than a cache folder on purpose: a cleaned cache would
take the Prusa printers away offline. On Windows the home folder is `USERPROFILE` (`HOME` is
normally unset there; before this, Windows builds found no PrusaSlicer/OrcaSlicer presets to
import and wrote crash logs to the temporary folder).

## Building Windows and Linux on a Linux machine

On Apple Silicon the Linux container runs emulated, and both cross builds leave several GB in
`target/`. A Linux x86_64 machine builds them natively instead; the Mac still builds macOS and
signs everything, so the update signing key and the Developer ID stay on the Mac.

1. Commit and push the release state (version bump, `CHANGELOG.md`), as in "Publishing a
   release", step 1. Both machines build that same commit.
2. On the Linux machine, in a clean checkout at that commit (with the pinned upstream:
   `scripts/fetch-upstream.sh --profiles orca`):
   ```sh
   scripts/release.sh --build-only --platforms windows,linux
   ```
   It builds and packages like a normal run but writes no update signatures and no manifest.
   Next to each package it writes `<package>.build` (commit, profile, dry run or not, host)
   and at the end prints the `scp` command that copies the packages to the Mac.
3. On the Mac, copy them into `dist/X.Y.Z/` (the printed command), then:
   ```sh
   scripts/release.sh --version X.Y.Z --prebuilt windows,linux
   ```
   This builds, signs and notarizes macOS as usual and takes Windows and Linux from
   `dist/X.Y.Z/`. Each must have its `.build` file with this checkout's commit and the same
   profile, and a real release refuses `--dry-run` packages; the script then writes their
   update signatures with the Mac's key and one `latest.json` for all three platforms.
4. Publish as usual: `scripts/release.sh --prebuilt --publish`.

On Linux the Docker container runs as root; the script passes the host user's IDs so the
container hands `dist/` and `target/linux-container` back to that user when it ends. The
Windows build finds Debian/Ubuntu's versioned LLVM (`/usr/lib/llvm-<N>/bin`, newest first).
Setup there, once:

```sh
sudo apt install build-essential pkg-config clang lld llvm nsis docker.io python3
curl -fsSL https://sh.rustup.rs | sh        # rustup, then a new shell
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-packager@0.11.8 cargo-xwin
sudo usermod -aG docker "$USER"              # Docker without sudo (log in again)
```

## One-time setup (maintainer)

None of these secrets ever goes into the repository; the script reads them at run time.

### 1. Developer ID certificate (macOS signing)

1. Apple Developer account → Certificates → **+** → *Developer ID Application* (G2 Sub-CA).
   Create the CSR with Keychain Access → Certificate Assistant → *Request a Certificate From
   a Certificate Authority* (saved to disk), upload, download the `.cer`, double-click it so
   it lands in the **login** keychain next to its private key.
2. Check: `security find-identity -v -p codesigning` lists
   `Developer ID Application: <Your Name> (TEAMID)`.
3. Before releasing: `export VELLUM_SIGN_IDENTITY="Developer ID Application: <Your Name> (TEAMID)"`.

The script signs with the hardened runtime (`--options runtime`), a secure timestamp and
`crates/vellum-gui/packaging/macos/entitlements.plist` (no sandbox; see the comments there).

### 2. Notarization credentials

1. appleid.apple.com → Sign-In and Security → App-Specific Passwords → generate one
   ("vellum-notary").
2. Store it in the Keychain as a notarytool profile (the script never sees the password):
   ```sh
   xcrun notarytool store-credentials vellum-notary \
     --apple-id <your Apple ID> --team-id <TEAMID> --password <app-specific password>
   ```
3. The script uses the profile `vellum-notary` (override with `VELLUM_NOTARY_PROFILE`). It
   notarizes and staples both the `.app` (before packing the update `.tar.gz`) and the `.dmg`.

### 3. Update signing keys (minisign / Ed25519)

1. Generate **two** key pairs with cargo-packager's signer
   (`cargo install --locked cargo-packager@0.11.8`): a main key for routine releases and a
   separate backup for emergencies. Create them in a temporary directory:
   ```sh
   t=$(mktemp -d)
   chmod 700 "$t"
   cargo packager signer generate --path "$t/vellum-update-main.key"
   cargo packager signer generate --path "$t/vellum-update-backup.key"
   ```
   Choose strong passwords. Each command writes a private `.key` file and a public
   `.key.pub` file (both base64 single lines).
2. Put **both public lines** below the comments in `crates/vellum-update/update-key.pub`:
   `vellum-update-main.key.pub` first, then `vellum-update-backup.key.pub`. Commit the public
   list. Every build trusts any key on its embedded list. Never put private keys in this file
   or anywhere in the repository.
3. Store the backup private key and its password in a separate **password-manager vault
   item** (a document or encrypted note), reserved for offline recovery; do not leave a copy
   on disk after creation. Store a recovery copy of the main key in the password manager too. Move only
   the main private key to the release machine's protected key directory, then delete the
   temporary directory after confirming the vault items and public lines:
   ```sh
   mkdir -p ~/.vellum-release && chmod 700 ~/.vellum-release
   mv "$t/vellum-update-main.key" ~/.vellum-release/vellum-update.key
   chmod 600 ~/.vellum-release/vellum-update.key
   rm -r "$t"
   ```
   Store the main key's password in the Keychain so the script can read it at run time:
   ```sh
   security add-generic-password -a "$USER" -s vellum-update-key -w
   ```
4. Before releasing: `export CARGO_PACKAGER_SIGN_PRIVATE_KEY=~/.vellum-release/vellum-update.key`
   (the password comes from the Keychain item, or `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`).
   The script signs with whichever private key this variable names. After signing it reports
   the matching trusted public key's short SHA-256 fingerprint, using the minisign key ID
   from the signature as a diagnostic.

For a test build, `VELLUM_UPDATE_PUBKEY` at **build time** overrides the entire public list;
separate keys with newlines or commas. An unset or whitespace-only override uses the file.
Blank lines and `#` comment lines are ignored. The Linux container receives this override
too. An empty list cannot verify updates, and a real release refuses to build with it.

**Lost or leaked main key:** create a new main key pair in a temporary directory and store
it as above. Replace the old main public line with the new main public line, keeping the
backup line. Temporarily restore the backup private key from its password-manager item into a
protected temporary directory, point `CARGO_PACKAGER_SIGN_PRIVATE_KEY` at it, and provide
its password with `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`. Sign and publish one release
that embeds the new main plus the backup public key. Existing builds accept that release
because they already trust the backup. Remove the temporary backup copy afterward and
switch routine signing to the new main key. No special rotation protocol is needed.

Revoking a key means removing its public line from the list in that release; builds that
install it stop trusting the old key. Older builds still trust their embedded list until
they update. If neither trusted private key remains available, recovery requires a manual
reinstall.

### 4. GitHub CLI and the website

1. GitHub CLI: `brew install gh`, then `gh auth login` with an account that may create
   releases on `github.com/eduardoribeiro/vellum`. Only `--publish` calls it.
2. The website is a Cloudflare Worker in its own repository (see the website repository's
   README and docs); check it out next to this one as `../mica-website`, or set
   `VELLUM_WEBSITE_DIR`. Deploying it needs Node's `npx` and a Cloudflare login
   (`npx wrangler login`) or an API token that may deploy Workers. The release script never
   deploys; it prints the command, to run in the website repository.
3. The website must serve `/updates/*` with `Cache-Control: no-cache` (its `site/_headers`),
   so a new manifest is visible at once after a deploy. That rule lives and is checked in the
   website repository; this repository no longer tests it.

### 5. Build tools (once per Mac)

```sh
cargo install --locked cargo-packager@0.11.8 cargo-xwin
brew install makensis llvm lld
rustup target add aarch64-apple-darwin x86_64-pc-windows-msvc
```
Docker (OrbStack) is needed for Linux (binary and AppImage are built in a container; the
toolchain, crates and appimagetool are cached in Docker volumes `vellum-release-*`); without
it the script skips Linux with a message. `cargo-xwin` needs Homebrew's `clang-cl`,
`llvm-lib` and `lld-link` (keg-only `llvm`/`lld`; the script finds them) and downloads the
Microsoft CRT and Windows SDK headers on first use (accepting Microsoft's license for them).
The macOS disk image tool (dmgbuild) needs no setup: the script installs its pinned version
into a private cache on first use (see "The macOS disk image").

### 6. Windows code signing (optional hook)

Unsigned installers trigger SmartScreen warnings. When a certificate exists (e.g. Azure
Trusted Signing or an OV/EV certificate), set `VELLUM_WINDOWS_SIGN_COMMAND` to a command that
signs the file passed as its last argument (for example
`VELLUM_WINDOWS_SIGN_COMMAND="jsign --storetype TRUSTEDSIGNING ... "`). It runs before the
update signature is made.

## The in-app updater

- **Check for updates…** sits in the Vellum application menu on macOS and in **Help** on
  Windows/Linux (one menu description, `crates/vellum-gui/src/menu/mod.rs`).
- A quiet check runs at start at most once a day (Settings › Files › *Check for
  Vellum updates*, default on).
- A newer version shows a notification "Vellum 0.x is available" with *What's new*
  (the version's `CHANGELOG.md` section), *Install* and *Later*. Install downloads with progress, verifies the
  minisign signature against any embedded trusted public key, then installs: macOS swaps the `.app`
  bundle (administrator prompt only if its folder is not writable), Linux replaces the
  AppImage, Windows saves the installer and runs it passively once Vellum quits. *Restart now*
  appears once no slice, upload or watched print is running, and goes through the normal
  close path (unsaved changes are asked about).
- Every failure is a notification (a quiet check that fails is a warning with a link to
  Settings › Files); nothing is silent.
- Version comparison is semver: `0.2.0-beta.1` < `0.2.0` < `0.2.1`.
- A development build (any binary under cargo's `target/` folder) never replaces itself; set
  `VELLUM_UPDATE_FORCE=1` to try the updater from one. Headless runs (tests, screenshots, the
  monkey) never go online. A build without a key in `update-key.pub` says it cannot verify
  updates when asked.
- Not updatable in place: an app run from the mounted `.dmg` or a translocated location (the
  message asks to move it to Applications), a bare Linux binary (not an AppImage).
- Updated from outside: in a Linux container (`/.dockerenv` or `/run/.containerenv`, and not
  an AppImage) Vellum still checks, but only announces the new version (*What's new*, *Later*,
  and a note to pull the new image and recreate the container); there is no *Install*.
  `VELLUM_UPDATES=notify` asks for this anywhere (a container image sets it explicitly);
  `VELLUM_UPDATES=install` lets Vellum update itself even in a container.

The manifest and signature format is cargo-packager-updater's (`latest.json` with a
`platforms` map, base64 minisign signatures), so cargo-packager's signer and docs apply. The
client itself is Vellum's (`crates/vellum-update`, on `ureq` and `minisign-verify`) instead of
the `cargo-packager-updater` crate, because that crate pulls in a second HTTP stack (reqwest,
hyper, tokio, quinn, ~60 crates), ends the process with `std::process::exit` during a Windows
install (no chance to save), panics if the installer cannot start, and on macOS would
replace the executable's parent folder when not run from an `.app` bundle.

## Testing the updater locally

`cargo test -p vellum-update` runs the end-to-end test on loopback: throwaway keys made in
memory, a manifest and package behind redirects (including GitHub's redirect to another host,
with the size limits and time limits still applied), check, download, verify, and refusal of a
tampered package, a package signed with an unrelated third key, a garbled or swapped signature,
acceptance of both main and backup signatures, empty-list refusal, key rotation, "no update"
for a 404 and for the committed placeholder manifest, plus a real `.app` swap in a temporary
folder. It also runs `scripts/update-manifest.py` and `scripts/release.sh --prebuilt` (with and
without `--publish`) on fake packages signed with a throwaway key in a temporary folder, with
`gh` and `npx` replaced by logging stubs (no network), and verifies the manifests they write.

A full app-level test with a packaged build (never the real release key):

```sh
t=$(mktemp -d)
cargo packager signer generate --ci --password "" --path "$t/test.key"
export VELLUM_UPDATE_PUBKEY="$(cat "$t/test.key.pub")"     # compiled into this test build only
CARGO_PACKAGER_SIGN_PRIVATE_KEY="$t/test.key" CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD="" \
VELLUM_RELEASE_ASSET_BASE=http://127.0.0.1:8000 \
  scripts/release.sh --dry-run --platforms macos --profile fast
# python3 -m http.server -d dist/<v> -b 127.0.0.1 8000, set
# VELLUM_UPDATE_URL=http://127.0.0.1:8000/latest.json, open the app copied out of the .dmg with
# a temporary VELLUM_CONFIG_DIR, and Check for Updates.
```

## Known gaps

- macOS file associations (`.3mf`, `.stl`) are registered, but a double-click in Finder only
  opens Vellum: the file arrives as an Apple Event, which winit does not pass on yet. Windows
  and Linux pass the file on the command line, which Vellum opens.
- The Windows `.exe` has no embedded icon resource yet: the window and taskbar icon are set
  at run time, but Explorer and the Start menu shortcut show a generic icon (needs a
  resource step, e.g. `winresource` with `llvm-rc`, in the cross build).
- Windows: cargo-packager's NSIS template closes a running Vellum before installing (its
  `/P` passive mode); the updater runs the installer only after Vellum has quit.
- Windows N/KN editions without the Media Feature Pack lack `mfplat.dll`, which
  `vellum-gui.exe` imports directly (Media Foundation, for H.264 cameras): Vellum would not start
  there. Delay-loading it (`/DELAYLOAD:mfplat.dll`) and treating a failed load as "no H.264
  decoder" would fix that; untested so far.
- appimagetool 1.9.0 downloads its AppImage runtime from the `continuous` release of
  `AppImage/type2-runtime` on every run (unpinned, needs network); passing a cached, checked
  `--runtime-file` would make the Linux package reproducible.
- Running the Linux and Windows dry runs at the same time works (separate target folders),
  but each run rewrites `dist/<v>/latest.json` with only its own platforms.

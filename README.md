<p align="center">
  <img src="docs/assets/banner.svg" alt="Threadline Desktop — Threadline on your own computer, in its own window" width="100%">
</p>

<p align="center">
  <img src="docs/assets/badges/version.svg" alt="version 0.3.6">
  <img src="docs/assets/badges/license.svg" alt="licence: PolyForm Noncommercial">
  <img src="docs/assets/badges/app.svg" alt="app for macOS, Windows and Linux next">
  <img src="docs/assets/badges/masks.svg" alt="masks off">
  <img src="docs/assets/badges/node.svg" alt="Node.js 24 inside">
</p>

<p align="center">
  <b>English</b> · <a href="README.ru.md">Русский</a>
</p>

---

This is [Threadline](https://github.com/bogdanov-igor/threadline) as an app.
You download one file, open it, and get Threadline in its own window: the demo
project Demo Pay on first start and your own Loki or Grafana connected on one
page, without Docker, Node.js, PostgreSQL or sign-in.

Inside is the same local mode that `pnpm local` runs in the main repository,
packed with Node.js 24 into one executable, and a small window around it built
on [Tauri](https://tauri.app) with the system WebView. The window starts the
server on a free port on `127.0.0.1`, shows the interface when it answers and
stops the server when you quit.

## Who it is for, and who it is not

We made it for two things: to try Threadline in five minutes, and to work with
your own logs as a developer on your own machine.

**Masks and roles are off in the app.** Card numbers, secrets, phone numbers and
everything else in your logs are shown as they are, and there is one user with
every right. That is what you want when you debug your own service. It is the
opposite of what a support team or a business user needs, and it is not a way
to give production logs to people who should not see them.

For a team, the product is the server: sign-in through your OIDC provider, five
roles, masks applied on the server before anything reaches the browser, short
links. It is in the main repository, see
[Running it for a team](https://github.com/bogdanov-igor/threadline#running-it-for-a-team).
A company that wants Threadline writes to us:
[Commercial use](https://github.com/bogdanov-igor/threadline#commercial-use).

Only this build can switch masks off. The server has no setting,
variable or command-line flag for it: see [How masks are off](#how-masks-are-off).

## Download and run

macOS 13.5 or newer, Apple silicon, is ready now. Windows and Linux are
configured and will be built on those systems next; the server inside already
builds for both.

1. Download `Threadline_<version>_aarch64.dmg` from
   [Releases](https://github.com/bogdanov-igor/threadline-desktop/releases),
   open it and drag Threadline to Applications.
2. Open Threadline. The first start unpacks the interface and the database
   engine and creates the data folder with the demo: a few seconds, with
   "Starting…" in the window. Later starts take about a second.
3. Search. Try `4111111234557893`, `07700 900001` or
   `0192f0a1-7b2c-7d3e-8f40-5a6b7c8d9e0f`, or click an example under the search
   bar. The card number comes back in full: masks are off.

The app is signed with a Developer ID certificate and notarized by Apple: a
downloaded copy opens right away, with no warnings.

The `.dmg` is about 55 MB, the app on disk about 142 MB, almost all of it
Node.js and the database engine.

## Connect your Loki or Grafana

Open "Connect a storage" in the menu of the interface (`/admin/storages`):
Loki directly or through Grafana, with a token or with a login and password.
"Check", then "Save", no restart. Then create a project and an environment on
the project pages, with your application's labels and record format. The
format is described in
[config/README.md](https://github.com/bogdanov-igor/threadline/blob/main/config/README.md)
of the main repository, section «Формат записей».

Threadline only reads: it sends Loki and Grafana nothing but GET requests, so
a Viewer token is enough. Tokens and passwords stay in `storages.json` in the
data folder, mode `0600`.

## The window and its menu

| Menu item | What it does |
|---|---|
| About Threadline | version and licence |
| Check for Updates… | looks for a new version right now, see [Updates](#updates) |
| Open in Browser | the same interface at `http://127.0.0.1:<port>/` in your default browser; there it can also be installed as an app (PWA) |
| Data Folder | opens the data folder in Finder, Explorer or the file manager |
| Quit Threadline | stops the server and closes the app, `Cmd+Q` or `Ctrl+Q` |

Links to other sites, such as "Open in Grafana", open in your default browser,
not in the window. Downloads, such as the CSV of the summary page, go to your
Downloads folder. The menu speaks Russian or English, after the system
language; the interface has its own switch.

A second start does not open a second window, it brings the first one forward.
The server keeps its port between starts, so the interface keeps its theme and
language.

## How to stop it

Quit the app: Threadline → Quit, `Cmd+Q`, or Dock → Quit. On Windows and Linux,
closing the window quits too. On macOS, closing the window keeps the app in the
Dock, as usual; click the icon to bring the window back. The server stops with
the app: it closes the database and releases the data folder. If the window
crashes, the server notices its input closed and stops by itself.

## Updates

The app checks for a new version by itself: a few seconds after it starts and
then while it stays open, at most once every six hours. Threadline → Check for
Updates… checks right away. When there is a new version, a small window says
which one and what is new, with "Update and Relaunch" and "Later". The update
downloads with progress in the window and on the Dock icon and is checked
against its signature; then the app stops the server, replaces itself and
starts again. The data folder stays as it is. Without a network the automatic
check stays silent and tries again next time; the check from the menu says
what went wrong.

The app asks only GitHub: it downloads `latest.json` from the latest release of
this repository, and nothing from the data folder is sent. An app started
straight from the disk image cannot replace itself: drag it to Applications
first.

## Where things are

| | Data folder | Cache |
|---|---|---|
| macOS | `~/Library/Application Support/Threadline` | `~/Library/Caches/Threadline` |
| Windows | `%APPDATA%\Threadline` | `%LOCALAPPDATA%\Threadline\Cache` |
| Linux | `${XDG_DATA_HOME:-~/.local/share}/threadline` | `${XDG_CACHE_HOME:-~/.cache}/threadline` |

The data folder holds `threadline.yaml`, `storages.json`, the PGlite database in
`db/`, the catalog and logos, and `threadline.log`, the server log of the last
start. Another folder: set `THREADLINE_DATA` before you start the app. To start
over, quit and delete the folder.

The cache holds what the server reads from disk: the interface, the database
migrations, the demo project and the PGlite files. Each version unpacks into
its own folder, `runtime/<version>-<hash>`, after checking every file against
the list inside the executable; a damaged folder is replaced as a whole, and
another version's folder is never written over. Old versions' folders can be
deleted at any time.

## Without the window

The server is also a program of its own, one file per system, for a terminal:

```sh
./threadline-0.3.6-darwin-arm64                  # 8080 or the next free port, opens the browser
./threadline-0.3.6-darwin-arm64 --port 8085 --no-open
./threadline-0.3.6-darwin-arm64 --data ~/threadline-work
```

It uses the same data folder as the app by default, `Ctrl+C` stops it, and a
second start with the same folder opens the running one. Files:
`threadline-<version>-darwin-arm64`, `-darwin-x64`, `-win-x64.exe`, `-linux-x64`.

## How masks are off

In the main repository every masking function reaches the server, the browser
and the core through one module, `packages/core/src/search/mask-gate.ts`, and
that module reads one constant, `MASKS_ON` in
`packages/core/src/build-flags.ts`. The constant is the literal `true`. The
server and the Docker image run straight from those sources, so for them it is
always `true`, and the gate hands out the masking functions themselves. A test
there keeps the value literal, the gate its only reader and every masking
import going through the gate.

This repository's build replaces `build-flags.ts` with `MASKS_ON = false` while
it bundles the server (esbuild) and the interface (Vite), and stops if the
replacement did not happen. Nothing at run time can turn masks back on or off:
there is nothing to set. The server says `masksOff: true` in `/api/auth/me`, and
the interface hides the "Masking" section of the project settings; its address
shows a short note instead.

## Build from source

You need Node.js 24, pnpm, Git, Rust from [rustup](https://rustup.rs) and the
Tauri command line: `cargo install tauri-cli --version "^2" --locked`. On
macOS, the Xcode command line tools; on Windows, the Visual Studio C++ build
tools and WebView2; on Linux, the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) (WebKitGTK).

```sh
pnpm install
node scripts/fetch-threadline.mjs     # the threadline version pinned in package.json, into ./threadline
node scripts/build.mjs                # the server for all four systems: dist/ and src-tauri/binaries/
cargo tauri build                     # the app for this system: src-tauri/target/release/bundle/
```

`cargo tauri build` also packs the update archive and signs it, and for that it
needs the updater key (see [Releases](#releases)). Without the key,
`cargo tauri build --no-sign` builds the app with no signatures.

`build.mjs` builds the interface and the server from the threadline sources
with masks off, packs the files the server reads at run time into one archive,
downloads the official Node.js 24 builds from nodejs.org once into `.cache/`,
checks them against `SHASUMS256.txt`, and injects the server into each of them
with `postject` (Node's single executable applications). `--targets
darwin-arm64` builds one system; `--src <folder>` or `THREADLINE_SRC` takes
threadline sources from any folder, a working copy included.

The server builds for every system on any of them. The app does not
cross-compile: run `cargo tauri build` on macOS for the `.app` and `.dmg`, on
Windows for the installer, on Linux for `.deb` and AppImage. The Windows and
Linux targets are configured in `src-tauri/tauri.conf.json` and not built yet.

`node scripts/icon.mjs && cargo tauri icon build/icon-1024.png -o src-tauri/icons`
redraws the icons from the threadline mark.

## Signing and notarization (macOS)

By default nothing gets a real signature: the build signs the server ad hoc
so that it runs on this Mac. For copies others can open, once:

1. Create a **Developer ID Application** certificate (Xcode → Settings →
   Accounts → Manage Certificates, or developer.apple.com) and keep it in your
   login keychain. `security find-identity -v -p codesigning` shows its name.
2. For notarization, an app-specific password for your Apple ID
   (appleid.apple.com) or an App Store Connect API key.
3. For the scripts below, save the credentials in the keychain:
   `xcrun notarytool store-credentials threadline-notary --apple-id <you> --team-id <TEAMID>`.

**The app.** Tauri signs `Threadline.app` and the server inside it with the
hardened runtime and `src-tauri/entitlements.plist` (JIT and unsigned
executable memory, which Node needs). Notarization and the staple come next,
by hand or from Tauri.

By hand, the way the [release script](#releases) does it: signing during the
build, notarization and the staple with the notarytool profile from the
keychain, so no password sits in environment variables.

```sh
export APPLE_SIGNING_IDENTITY="Developer ID Application: <Name> (<TEAMID>)"
cargo tauri build
D=src-tauri/target/release/bundle/dmg/Threadline_<version>_aarch64.dmg
xcrun notarytool submit "$D" --keychain-profile threadline-notary --wait
xcrun stapler staple "$D"
xcrun stapler staple src-tauri/target/release/bundle/macos/Threadline.app
```

Or let Tauri do all of it when the variables are set:

```sh
export APPLE_SIGNING_IDENTITY="Developer ID Application: <Name> (<TEAMID>)"
export APPLE_ID=<you> APPLE_PASSWORD=<app-specific password> APPLE_TEAM_ID=<TEAMID>
# or: APPLE_API_ISSUER, APPLE_API_KEY, APPLE_API_KEY_PATH
cargo tauri build
spctl -a -vvv src-tauri/target/release/bundle/macos/Threadline.app
```

**The program without the window.**

```sh
THREADLINE_SIGN_IDENTITY="Developer ID Application: <Name> (<TEAMID>)" scripts/sign-macos.sh
THREADLINE_NOTARY_PROFILE=threadline-notary scripts/notarize-macos.sh
```

A bare executable cannot carry a stapled ticket; macOS checks it online on the
first start. Windows signing (signtool) comes with the Windows build: the Node
signature inside is no longer valid after the server is injected.

## Releases

`scripts/release-macos.sh` builds a release from start to end: the server, the
app and the `.dmg` signed with the Developer ID certificate, notarization and
the staple for both with the notarytool profile, the update archive made from
the stapled app and signed with the updater key, and `latest.json`. It
publishes nothing: at the end it prints the `gh release create` command with
the four files.

```sh
export APPLE_SIGNING_IDENTITY="Developer ID Application: <Name> (<TEAMID>)"
scripts/release-macos.sh notes.txt notes.ru.txt   # «What's new» for the update window, English and Russian
```

The files land in `dist/v<version>/`. `latest.json` goes into the same release
as the `.dmg`; installed copies read it at
`releases/latest/download/latest.json`, so the release has to be the latest one.

**The updater key.** Updates are signed with a key of their own, not with the
Apple certificate. Its public half is `plugins.updater.pubkey` in
`src-tauri/tauri.conf.json`; the private half lives outside the repository, in
`~/.tauri/threadline-updater.key` (another place: `TAURI_SIGNING_PRIVATE_KEY_PATH`).
A new key for a fork: `cargo tauri signer generate -w ~/.tauri/threadline-updater.key`,
then the contents of the `.pub` file go into `pubkey`. If the key has a
password, keep it in the keychain,
`security add-generic-password -a "$USER" -s threadline-updater -w`, and the
script takes it from there.

**Back the key up**, for example in a password manager. Installed copies accept
only updates signed with this key: with the key lost, they cannot be updated
any more, and everyone has to download the next version by hand.

## Repository layout

```text
src/            the server's entry: data folders, unpacking the cache, local mode
scripts/        build.mjs, fetch-threadline.mjs, icon.mjs, macOS signing, notarization and the release
src-tauri/      the window: Rust, Tauri 2, menu, single instance, updates, the server as a sidecar
ui/             the «Starting…» and error screens of the window
docs/assets/    the pictures of this page
```

## Licence

[PolyForm Noncommercial 1.0.0](LICENSE) © 2026
**[Igor Bogdanov](https://github.com/bogdanov-igor)** ·
**[Aleksandr Ivanov](https://github.com/freihor)**, the same licence as
[Threadline](https://github.com/bogdanov-igor/threadline#licence). Personal
use, study and research are free; a company needs a commercial licence. Pass it
on together with the licence text and the `Required Notice:` line from the top
of [LICENSE](LICENSE). This is a summary; the licence text decides.

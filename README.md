<div align="center">

<img src="src/assets/logo.svg" width="112" alt="puertito logo: a rust-orange gear framing a network port and a magnifying glass" />

# puertito

**See every dev server on your machine, what framework it runs, and stop it in one click.**

A tiny tray app for Windows and macOS, built with Rust and Tauri. *Puertito* is Spanish for "little port".

[![Latest release](https://img.shields.io/github/v/release/Blancochuy/puertito?style=flat-square&color=c2410c&label=release)](https://github.com/Blancochuy/puertito/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Blancochuy/puertito/ci.yml?branch=main&style=flat-square&label=CI&logo=githubactions&logoColor=white)](https://github.com/Blancochuy/puertito/actions/workflows/ci.yml)
[![Downloads](https://img.shields.io/github/downloads/Blancochuy/puertito/total?style=flat-square&color=262626)](https://github.com/Blancochuy/puertito/releases)
[![License: MIT](https://img.shields.io/github/license/Blancochuy/puertito?style=flat-square&color=262626)](LICENSE)
<br />
[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-262626?style=flat-square&logo=data:image/svg%2bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI+PHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMS40djExLjRIMHptMTIuNiAwSDI0djExLjRIMTIuNnpNMCAxMi42aDExLjRWMjRIMHptMTIuNiAwSDI0VjI0SDEyLjZ6Ii8+PC9zdmc+)](#install)
[![macOS](https://img.shields.io/badge/macOS-Apple%20Silicon%20%7C%20Intel-262626?style=flat-square&logo=apple&logoColor=white)](#install)
[![Rust](https://img.shields.io/badge/Rust-2024-c2410c?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24c8db?style=flat-square&logo=tauri&logoColor=white)](https://v2.tauri.app)
[![TypeScript](https://img.shields.io/badge/TypeScript-vanilla-3178c6?style=flat-square&logo=typescript&logoColor=white)](src/main.ts)

[Download](https://github.com/Blancochuy/puertito/releases/latest) · [Features](#features) · [How it works](#how-it-works) · [Development](#development)

<img src="docs/demo.gif" width="840" alt="puertito demo: the tray popup lists Next.js, Vite, Laravel and FastAPI servers and a Postgres container grouped by project, shows the project actions and settings, then stops the Laravel server" />

</div>

## Why

"Port 3000 is already in use." Which terminal was that? Which project? puertito answers from the tray:
every listening port, the project folder behind it, and the framework it runs, without opening a terminal.

## Features

- **Every listening TCP port** with its process, PID and project folder. Only your own user's processes are shown or can be stopped.
- **Framework detection** for ~30 stacks, from the command line first and the project manifest second
  (`package.json`, `composer.json`, `pyproject.toml`, `requirements.txt`, `Gemfile`, `Cargo.toml`, `go.mod`, `*.csproj`).
- **One-click actions:** open `http://localhost:PORT`, copy the URL, or stop the server (two-step confirm; graceful first, forced if it hangs; the whole process tree on Windows).
- **Grouped by project:** services from the same folder (or docker compose project) sit together, with one click to open the project in VS Code or Cursor, open a terminal there, show the folder, or stop the whole group.
- **Git branch per project:** the group header shows the checked-out branch, worktrees included, so you can tell parallel branches or coding agents apart.
- **Docker aware:** ports published by containers show the container name and image instead of `com.docker.backend`.
- **Health at a glance:** a quick local HTTP check shows a status dot and the page `<title>`, so you can tell servers apart.
- **LAN warning:** servers bound to `0.0.0.0` or `::` get a chip, because other devices on your network can reach them.
- **Restart** a dev server in place: it stops and starts the same command in the same folder.
- **Always at hand:** <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>P</kbd> (<kbd>Cmd</kbd>+<kbd>Alt</kbd>+<kbd>P</kbd> on macOS) opens the popup.
- **Settings** behind the gear: show or hide desktop apps that happen to listen on a port (hidden by default, so the list stays about your code), turn the health check on or off, and start at login.
- **Light on resources:** the popup's webview is created when you click the tray icon and destroyed when it loses focus, so at rest only the small Rust process is running.
- **Native on macOS:** lives in the menu bar only (no Dock icon), and the popup uses the system's translucent menu material.
- **Keyboard friendly:** <kbd>↑</kbd> <kbd>↓</kbd> to move, <kbd>Enter</kbd> to open, <kbd>Esc</kbd> to close. Light and dark themes follow the system.

### Footprint

| | Measured |
|---|---|
| Memory in the tray, popup closed | 1.7 MB at launch, about 4.5 MB after the popup has been used |
| Memory with the popup open | about 86 MB, nearly all of it the system's WebView2 |
| Full port scan | 17 ms median, 20 ms p95 |
| Download | 1.7 MB (Windows `.exe`), 2.2 MB (macOS Apple Silicon `.dmg`) |

Release build on one Windows 10 machine. Memory is the private working set of puertito and all its child processes;
your numbers will vary. Re-run the scan timing with `cargo test --release scan_time -- --ignored --nocapture` in `src-tauri/`.

### Detected stacks

| Category | Detected |
|---|---|
| JavaScript | Next.js, Nuxt, Astro, SvelteKit, Remix, Angular, React (CRA), Vite, NestJS, Express, Node.js, Bun, Deno |
| PHP | Laravel, PHP built-in server |
| Python | Django, Flask, FastAPI, Python |
| Ruby | Rails, Ruby |
| Others | Rust (cargo), Go, .NET, Spring Boot, Java |
| Services | PostgreSQL, MySQL, Redis, MongoDB, Docker |

Adding one is a single line in the rule table in [`src-tauri/src/detect.rs`](src-tauri/src/detect.rs).

## Install

On macOS, with [Homebrew](https://brew.sh):

```sh
brew install --cask blancochuy/tap/puertito
```

Or download the installer for your system from the [latest release](https://github.com/Blancochuy/puertito/releases/latest):

| System | File |
|---|---|
| Windows 10/11 | `puertito_x.y.z_x64-setup.exe` or `puertito_x.y.z_x64_en-US.msi` |
| macOS, Apple Silicon | `puertito_x.y.z_aarch64.dmg` |
| macOS, Intel | `puertito_x.y.z_x64.dmg` |

> [!NOTE]
> The builds are not code-signed yet, so the OS will warn on first launch.
> **Windows:** in the SmartScreen dialog choose *More info* → *Run anyway*.
> **macOS:** drag puertito to *Applications* and open it; when macOS says it can't verify the developer, go to
> *System Settings* → *Privacy & Security* and click *Open Anyway*. Or run `xattr -dr com.apple.quarantine /Applications/puertito.app`.

> [!IMPORTANT]
> puertito was called **portpeek** up to v0.2.1. It installs as a separate app, so if you have portpeek, turn off
> *Start at login* in its settings, quit it from the tray and uninstall it. Settings are not carried over.

| Platform | Status |
|---|---|
| Windows 10/11 | Tested |
| macOS | Tested (Apple Silicon, macOS 26) |
| Linux | Not a target yet |

### Build from source

Requires [Rust](https://rustup.rs) (stable), Node.js 20.19+, [pnpm](https://pnpm.io), and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS.

```sh
git clone https://github.com/Blancochuy/puertito.git
cd puertito
pnpm install
pnpm tauri build
```

The installer ends up in `src-tauri/target/release/bundle/`.

## How it works

```
tray click ──► Tauri popup (vanilla TS)
                   │ invoke("list_services") every 3 s while open
                   ▼
              Rust core
               ├─ scan.rs     listening sockets → pid (listeners) + cmd, cwd, owner (sysinfo)
               ├─ detect.rs   rule table: command line → framework, else project manifest
               ├─ git.rs      .git/HEAD → branch, following linked worktrees
               ├─ docker.rs   `docker ps` → container name, image and compose project per port
               ├─ probe.rs    GET / on 127.0.0.1 → status code and <title>
               ├─ project.rs  open folder in editor / terminal / file manager, restart
               └─ kill        same-user check → SIGTERM → wait 2 s → force (taskkill /T on Windows)
```

- **Command line beats manifest.** `next dev` is Next.js even inside a folder that also lists Express; a plain `node server.js` is refined by the folder's `package.json`.
- **Safety by default.** Processes owned by other users, or whose owner can't be read, are never listed or killed, and puertito refuses to kill itself.

## Development

```sh
pnpm install
pnpm tauri dev          # run the tray app with hot reload
pnpm dev                # UI only in a browser, with mock data
cd src-tauri && cargo test && cargo clippy --all-targets
```

Releases are built by GitHub Actions: pushing a `v*` tag builds Windows and macOS installers and attaches them to a release.

## Roadmap

- [x] Windows and macOS installers on GitHub Releases
- [ ] Code signing for Windows and macOS
- [x] Test and polish on macOS (menu bar placement, vibrancy)
- [x] Group services by project, Docker container names, HTTP health and page titles
- [x] Git branch per project
- [ ] Restart through the original launcher (e.g. the npm script) in a terminal, keeping env vars and logs

## Acknowledgements

Framework logos come from [Simple Icons](https://simpleicons.org) (CC0). All trademarks belong to their owners.

## License

[MIT](LICENSE) © 2026 Jesús Blanco Castillo

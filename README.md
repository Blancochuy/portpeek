<p align="center">
  <img src="src/assets/logo.svg" width="96" alt="portpeek logo: a rust-orange gear framing a network port and a magnifying glass" />
</p>

<h1 align="center">portpeek</h1>

<p align="center">
  A tiny tray app that shows every dev server listening on your machine,<br />
  detects what framework it runs, and lets you open or stop it in one click.
</p>

<p align="center">
  <img src="docs/demo.gif" width="840" alt="portpeek demo: the tray popup lists Next.js, Vite, PostgreSQL, Redis, Laravel and FastAPI servers by port, then stops the Laravel one" />
</p>

## Why

"Port 3000 is already in use." Which terminal was that? Which project? portpeek answers from the tray:
every listening port, the project folder behind it, and the framework it runs, without opening a terminal.

## Features

- **Every listening TCP port** with its process, PID and project folder. Only your own user's processes are shown or can be stopped.
- **Framework detection** for ~30 stacks, from the command line first and the project manifest second
  (`package.json`, `composer.json`, `pyproject.toml`, `requirements.txt`, `Gemfile`, `Cargo.toml`, `go.mod`, `*.csproj`).
- **One-click actions:** open `http://localhost:PORT`, copy the URL, or stop the server (two-step confirm; graceful first, forced if it hangs; the whole process tree on Windows).
- **Dev only filter** hides desktop apps that happen to listen on a port, so the list stays about your code.
- **Light on resources:** the popup's webview is created when you click the tray icon and destroyed when it loses focus, so at rest only the small Rust process is running.
- **Keyboard friendly:** â†‘/â†“ to move, Enter to open, Esc to close. Light and dark themes follow the system.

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

Prebuilt binaries are not published yet. Build from source:

**Requirements:** [Rust](https://rustup.rs) (stable), Node.js 20.19+, [pnpm](https://pnpm.io), and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (WebView2 on Windows, Xcode Command Line Tools on macOS).

```sh
git clone https://github.com/Blancochuy/portpeek.git
cd portpeek
pnpm install
pnpm tauri build
```

The installer ends up in `src-tauri/target/release/bundle/`.

| Platform | Status |
|---|---|
| Windows 10/11 | Tested |
| macOS | Builds from the same code, not yet tested on a Mac |
| Linux | Not a target yet |

## How it works

```
tray click â”€â”€â–º Tauri popup (vanilla TS, ~6 KB gzip)
                   â”‚ invoke("list_services") every 3 s while open
                   â–¼
              Rust core
               â”œâ”€ scan.rs    listening sockets â†’ pid (listeners) + cmd, cwd, owner (sysinfo)
               â”œâ”€ detect.rs  rule table: command line â†’ framework, else project manifest
               â””â”€ kill       same-user check â†’ SIGTERM â†’ wait 2 s â†’ force (taskkill /T on Windows)
```

- **Command line beats manifest.** `next dev` is Next.js even inside a folder that also lists Express; a plain `node server.js` is refined by the folder's `package.json`.
- **Safety by default.** Processes owned by other users, or whose owner can't be read, are never listed or killed, and portpeek refuses to kill itself.

## Development

```sh
pnpm install
pnpm tauri dev          # run the tray app with hot reload
pnpm dev                # UI only in a browser, with mock data
cd src-tauri && cargo test && cargo clippy --all-targets
```

## Roadmap

- [ ] Signed releases for Windows and macOS on GitHub Releases
- [ ] Test and polish on macOS (menu bar placement, vibrancy)
- [ ] Group services by project
- [ ] Optional HTTP health check per port

## License

[MIT](LICENSE) Â© 2026 JesÃºs Blanco Castillo

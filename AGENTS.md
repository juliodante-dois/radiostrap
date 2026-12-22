# AGENTS.md

Radiostrap: Rust launcher that installs, updates and runs **Roblox Studio only** on **Linux** via Wine or Proton (umu-launcher), and exposes Studio's official MCP stdio server to host-side AI clients. Out of scope: Roblox player, rewriting Studio, DXVK/Wine download management, FFlag editor, overlays. License: GPL-3.0-or-later.

## Commands
Use `just` (see `justfile`): `just debug`, `just release`, `just dist`, `just check` (fmt + clippy with and without `gui` + tests), `just install`.

## Layout
- `src/main.rs`, `src/cli.rs` — args (`lexopt`) → `Command`; exit 0 ok, 1 runtime, 2 usage.
- `src/commands/<name>.rs` — one subcommand each, taking `&Context`.
- `src/runner/` — `Runner` trait, `Wine`, `Umu`. The only seam to Wine/Proton.
- `src/deploy/` — Studio download, manifest, package layout, extract, WebView2.
- `src/selfupdate/` — Radiostrap's own updates: signed manifest check (`manifest.rs`), atomic swap (`replace.rs`). Never install anything that skips `manifest::open` and `Update::verify`.
- `src/gui/` — GTK4/libadwaita front end (feature `gui`, default). Actions run as child `radiostrap <cmd>` processes.
- Prefix setup: `registry.rs` (single `.reg` import), `theme.rs`, `fonts.rs`, `dialogs.rs`, `render.rs`, `display.rs`, `fflags.rs`.
- Other: `config.rs`/`config_edit.rs`, `paths.rs` (XDG `Dirs`), `log.rs`, `rojo.rs`, `studio.rs`, `desktop.rs`, `banner.rs`, `http.rs`, `error.rs`.
- `scripts/` — `install.sh`, `dist.sh`, `sign-update.sh` (release CI). `justfile` wraps them.

Data: prefix `~/.local/share/radiostrap/prefix`; logs `~/.local/state/radiostrap/logs`; config `~/.config/radiostrap/config.toml` (TOML, unknown keys are errors). Studio lives in the prefix at `%LOCALAPPDATA%\Roblox\Versions\<version>\`.

## Code rules
- No `unwrap`, `expect`, `panic!`, `todo!`, slice indexing outside tests (clippy deny). No `unsafe`. No async/Tokio.
- New dependency: no std/existing equivalent, small `cargo tree`, justified in the commit body. `native-tls` is banned.
- Functions ≤ ~40 lines, one job; `//!` doc per module; public items documented; full-word names.
- Errors carry context (path/URL/command) and say what to do next.
- Stdout only for `doctor`, `config show|path`, `mcp --print-config`, `--help`, `--version`. Everything else uses `log`.
- GUI never blocks the GTK main loop (`gio::spawn_blocking` or child process).
- Keep pure logic separate from I/O. Tests: no network, no Wine, no real user dirs (`Dirs::under(tempdir)`); mark such tests `#[ignore]`.
- Mark unverified external facts `unverified` in comments.

## Facts worth keeping
- Roblox CDN: latest version `GET https://clientsettingscdn.roblox.com/v2/client-version/WindowsStudio64`; manifest `https://setup.rbxcdn.com/<version>-rbxPkgManifest.txt`; packages `.../<version>-<name>` (md5 in manifest). Package→dir map lives in the installer exe's `.rdata`; encoded in `deploy/layout.rs` (`PACKAGE_DIRS`).
- WebView2: pinned `144.0.3719.92`, SHA-256 mandatory, Microsoft Root CA 2011 trusted only by `Http::microsoft()`. Plain Wine needs `HKCU\Software\Wine\AppDefaults\msedgewebview2.exe Version=win7`.
- MCP: `radiostrap mcp` runs Studio's `mcp.bat` (else `StudioMCP.exe`) in the prefix with stdio inherited. stdout is protocol-owned; `WINEDEBUG=-all`. Under umu it bypasses `umu-run` (drops stdin) and runs Proton's own `wine` in the same prefix.
- Stock Wine drags dock panels badly; sibling repo `../radiowine` builds a patched Wine that `runner.kind = "auto"` prefers.
- Another launcher (e.g. Vinegar) can steal the `roblox-studio(-auth)` URL handlers; `radiostrap register` fixes it.

## Testing
Do not run a real install under `/tmp` (tmpfs too small). Use a disk-backed `XDG_*` root and a fake `xdg-mime` on `PATH`. End-to-end: `radiostrap install`, `radiostrap run`, enable MCP in Studio, then pipe a JSON-RPC `initialize` into `radiostrap mcp`.

## Commits
Conventional Commits, imperative subject ≤ 72 chars; justify new dependencies in the body.

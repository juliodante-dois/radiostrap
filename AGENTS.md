# AGENTS.md

## Project
Radiostrap is a Rust launcher/wrapper that installs, updates and runs **Roblox Studio only** on **Linux** through Wine or Proton (umu-launcher). First-class AI support: it exposes Studio's official MCP stdio server to host-side AI clients. Out of scope: Roblox player client, rewriting Studio, DXVK/Wine download management, FFlag editor, overlays.

## Commands
```sh
export PATH=$HOME/.cargo/bin:$PATH
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Layout
- `src/main.rs` — parse args, call `cli::run`, map `Result` to exit code (0 ok, 1 runtime, 2 usage).
- `src/cli.rs` — `lexopt` parsing into `Command`, dispatch.
- `src/commands/<name>.rs` — one subcommand each, taking `&Context`: `install update run url mcp register doctor kill config wine rojo` (`rojo-plugin`).
- `src/context.rs` — `Context { dirs, config, http }`.
- `src/error.rs` — `Error` (`thiserror`), `Result`, `IoContext`.
- `src/paths.rs` — `Dirs` (XDG), `find_in_path`.
- `src/config.rs` — `config.toml` (`[runner]`, `[studio]`, `[env]`, `deny_unknown_fields`).
- `src/log.rs` — tiny `log` backend: stderr (optional) + one file per process, `logs/session-<UTC stamp>-<pid>-<command>.log` (`latest.log` symlink, newest 20 kept); `RADIOSTRAP_LOG=error|warn|info|debug`. Never log command-line URIs (auth tokens).
- `src/render.rs` — `Renderer` (`vulkan` default, `dxvk`, `opengl`): Roblox `FFlagDebugGraphics*` flags and Wine/`WebView2` env per backend; merged under user `[env]` in `runner::select`.
- `src/display.rs` — `DisplayBackend` (`xwayland` default, `wayland`, `x11`): env/unset per backend (`DISPLAY` removed for `wayland`, `WAYLAND_DISPLAY` for `x11`, `PROTON_ENABLE_WAYLAND` for umu) and a preflight check before launch. Unverified: that the Wayland driver fixes dialog corners.
- `src/fflags.rs` — `FlagValue`, merge of `[studio.fflags]` with renderer flags (renderer wins, conflict warned), writes `ClientSettings/ClientAppSettings.json` before each launch.
- `src/banner.rs` — ASCII art + effective config, printed to stderr by `run`.
- `src/http.rs` — blocking `ureq` wrapper (30s connect, 300s per request).
- `src/runner/` — `Runner` trait, `Wine`, `Umu`, `select`. The only seam to Wine/Proton; keep Wine specifics here.
- `src/deploy/` — `version` (latest lookup), `manifest` (parse), `layout` (package→dir map), `download` (md5, cache), `extract` (zip-slip guard), `mod` (install).
- `src/deploy/webview.rs` — Edge `WebView2` runtime install (Microsoft update API, pinned version, SHA-256 check); Studio's login/Assistant UI need it.
- `src/registry.rs` — `run` imports one `.reg` (`<data>/prefix-settings.reg`) built from theme, fonts and dialog sections with a single `regedit /S`; `command_output` helper.
- `src/theme.rs` — `.reg` section that makes Wine follow the desktop's light/dark preference (XDG portal via `gdbus`, then `gsettings`).
- `src/fonts.rs` — copies Studio's `content/fonts/SourceSansPro-*.ttf` and Selawik 1.01 (SHA-256 pinned, OFL) into `C:\windows\Fonts` before launch; `.reg` section: `Segoe UI*`→`Selawik*` replacements, `WindowMetrics` fonts = Source Sans Pro 9pt, ClearType from `xrdb` `Xft.rgba` / gsettings. Values from TuxBlox, unverified against Windows.
- `src/dialogs.rs` — `studio.file_dialog` → `HKCU\Software\Wine\X11 Driver\FileDialogPortal` (read only by radiowine's patched comdlg32).
- `src/rojo.rs` — Rojo plugin: `Rojo.rbxm` from the GitHub release matching `rojo --version` (else latest) → `%LOCALAPPDATA%\Roblox\Plugins\RojoManagedPlugin.rbxm` (unverified that Studio under Wine loads it from there); `run` refreshes it when the CLI version changes.
- `src/gui/` (feature `gui`, default) — GTK4/libadwaita window: Studio actions (each spawns `radiostrap <cmd>` as a child), settings (saved through `src/config_edit.rs` with `toml_edit`, comments kept), AI & Rojo, logs.
- `src/studio.rs` — launch `RobloxStudioBeta.exe` through the runner.
- `src/desktop.rs` — `.desktop` entry rendering and `xdg-mime` registration.

Running `radiostrap` with no arguments opens the GUI when built with `gui` and a display is set; `--headless` (or a `--no-default-features` build) prints help instead. Studio starts only with `radiostrap run` (or the GUI's Run button).

Data: prefix `~/.local/share/radiostrap/prefix`, `current-version`, `downloads/`; logs `~/.local/state/radiostrap/logs`; config `~/.config/radiostrap/config.toml`. Studio is installed in the prefix at `%LOCALAPPDATA%\Roblox\Versions\<version>\` (Windows layout).

## Code rules
- No `unwrap`, `expect`, `panic!`, `todo!`, slice indexing in non-test code (enforced by clippy deny). Use `?`, `ok_or_else`, `get`, `let ... else`.
- No `unsafe`. No Tokio/async. Blocking I/O, threads only if measured need.
- New dependency requires: no existing crate/std equivalent, small transitive tree (`cargo tree`), justified in the commit message.
- Functions ≤ ~40 lines, one job; modules have a `//!` doc line; public items documented; names are full words.
- Errors carry context (path/URL/command); user-facing messages say what to do next.
- Never write to stdout except `doctor`, `config show|path`, `mcp --print-config`, `--help`, `--version`; everything else uses `log` (the `run` banner goes to stderr).
- GUI code never blocks the GTK main loop: blocking work goes through `gio::spawn_blocking`, long actions run as child processes.
- `unsafe` is forbidden (`unsafe_code = "forbid"`); no hot path here justifies it. Lift the lint only with a measured benchmark and a `// SAFETY:` comment.
- Pure logic (manifest parse, desktop entry, command construction) separated from I/O so it is unit-testable; no tests that hit the network or need Wine (put those behind `#[ignore]`).
- Never touch user dirs in tests; use `Dirs::under(tempdir)`.
- Unverified external facts must be marked `unverified` in code comments until checked.

## Config
`~/.config/radiostrap/config.toml` (TOML only; unknown keys are errors):
```toml
[runner]            # kind = "auto" | "wine" | "umu"; wine_bin, umu_bin, proton_path
kind = "auto"
[studio]
renderer = "vulkan" # "vulkan" | "dxvk" | "opengl"
theme = "auto"      # "auto" | "light" | "dark"
display = "xwayland" # "xwayland" | "wayland" (native Wine driver) | "x11" (Xorg)
virtual_desktop = ""  # e.g. "1920x1080": run Studio in a Wine virtual desktop
file_dialog = "auto"  # "auto" | "always" | "never": portal file dialogs (radiowine runner only)
webview = "144.0.3719.92"   # "" disables WebView2 install
extra_args = []
[studio.fflags]     # bool, integer or string; renderer FFlags override conflicting entries
DFIntTaskSchedulerTargetFps = 144
[env]               # applied last, overrides renderer env (e.g. WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS)
```
`dxvk` selects the D3D11 backend; Proton (`umu`) bundles DXVK, plain Wine needs DXVK installed in the prefix by the user (not managed here).

Release profile: `opt-level = 2`, fat LTO, `codegen-units = 1`, `panic = "abort"`, `strip = true`.

## Known limits (stock Wine/Proton)
- Dock panels drag badly because winex11 hands drags of owned windows to the window manager (`_NET_WM_MOVERESIZE`), so Studio never sees the position updates it needs to show dock guides. TuxBlox fixes it with a patched Wine (`winex11.drv/window.c`, `X11DRV_SysCommand`: owned windows keep win32u's own move loop). Radiostrap does not build Wine; the sibling repo `~/Projetos/kaiserlabs/radiowine` builds Wine with that fix plus portal file dialogs into `~/.local/share/radiowine/current`, which `runner.kind = "auto"`/`"wine"` prefer (`Dirs::radiowine_wine`, build info in `share/radiowine/build-info`). `studio.virtual_desktop` is the stock-Wine fallback.

## Dependencies policy
Current set: `lexopt`, `serde`, `toml`, `serde_json`, `ureq` (rustls), `zip` (deflate only), `md-5`, `sha2`, `thiserror`, `log`; optional (`gui` feature, default on): `gtk4` (as `gtk`), `libadwaita` (as `adw`), `toml_edit`; dev: `tempfile`. `cargo clippy --all-targets --no-default-features -- -D warnings` must stay clean too. Own logger instead of `env_logger`. `native-tls` is not allowed.

## Roblox CDN facts
Verified against version `0.750.0.7502041`:
- Latest version: `GET https://clientsettingscdn.roblox.com/v2/client-version/WindowsStudio64` → JSON `{"version","clientVersionUpload":"version-<hex>","bootstrapperVersion"}`.
- Manifest: `GET https://setup.rbxcdn.com/<version>-rbxPkgManifest.txt`: `v0`, then 4-line groups (name, md5, packed size, unpacked size). 34 packages.
- Package: `https://setup.rbxcdn.com/<version>-<name>` (zip, md5 from manifest).
- Package→directory map is not published as an API. It is a JSON object in the `.rdata` section of `https://setup.rbxcdn.com/<version>-RobloxStudioInstaller.exe` (null-delimited `{"X.zip":"dir\\",...}`); Vinegar's `rbxbin` extracts it the same way. Encoded in `deploy/layout.rs` (`PACKAGE_DIRS`). Re-extract if Roblox adds packages (unknown packages are skipped with a warning).
- `AppSettings.xml` (`ContentFolder=content`, `BaseUrl=http://www.roblox.com`) is what Vinegar's `rbxbin` writes next to the exe; same content written here.
- Verified: a fresh install (Wine 11, plain `wine` runner) puts `StudioMCP.exe` in the version dir; `mcp.bat` is not present until Studio creates it (`unverified` whether Studio does so under Wine).

## WebView2 facts
Verified: `POST https://msedge.api.cdp.microsoft.com/api/v1.1/contents/Browser/namespaces/Default/names/msedge-stable-win-x64/versions/<ver>/files?action=GenerateDownloadInfo` returns JSON with `Url`, `FileId`, `Hashes.Sha256` (base64). The full runtime is the entry with `FileId == MicrosoftEdge_X64_<ver>.exe`. TLS needs the Microsoft Root CA 2011 (`src/deploy/microsoft_root.pem`, trusted only by `Http::microsoft()`). Downloads are plain HTTP; the SHA-256 check is mandatory. Installer args: `--msedgewebview --do-not-launch-msedge --system-level`; plain Wine also needs `HKCU\Software\Wine\AppDefaults\msedgewebview2.exe Version=win7`. Pinned `144.0.3719.92` (Vinegar's pin); `studio.webview = ""` disables. `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` is `--in-process-gpu --use-angle=gl` (wine) or `...=vulkan` (umu). Login handoff: `radiostrap install` registers the `roblox-studio(-auth)` handlers; another launcher (e.g. Vinegar) may steal them, fix with `radiostrap register`.

## MCP notes
- `radiostrap mcp` runs `cmd /c %LOCALAPPDATA%\Roblox\mcp.bat` in the Studio prefix with stdin/stdout/stderr inherited unmodified. stdout is protocol-owned: nothing else may write to it, and `WINEDEBUG=-all` is forced for this command. Logging goes to file only.
- If `mcp.bat` is absent, falls back to `StudioMCP.exe` in the current version dir (verified: it answers the MCP `initialize` handshake over stdio under Wine with clean stdout; tool calls need Studio running with MCP enabled, else its WebSocket to Studio is refused); otherwise errors with how to enable it in Studio (Assistant → ⋯ → Manage MCP Servers).
- `radiostrap mcp --print-config` prints the client JSON snippet (`mcpServers.Roblox_Studio` → this binary with `["mcp"]`).
- `radiostrap run` writes `<data>/studio-mcp`, a `#!/bin/sh` wrapper that execs `radiostrap mcp "$@"`, and prints its path in the banner: one path an AI client can use as its server command. Studio itself must still have MCP enabled (Assistant → Manage MCP Servers); radiostrap does not toggle it.
- Under umu the bridge skips `umu-run` (every verb, `run` and `runinprefix`, drops stdin: server sees EOF, "connection closed: initialize request") and runs Proton's own `files/bin/wine` (`runner.proton_path`, else newest `GE-Proton*` in `~/.local/share/Steam/compatibilitytools.d`) in the same prefix with `LD_LIBRARY_PATH=files/lib:files/lib64`. Verified: `initialize`, `tools/list`, `tools/call` answer over clean stdout while Studio runs. `cmd` is passed as the prefix's real `cmd.exe` path because umu-run rejects a bare `cmd`.
- Bridge and Studio share one prefix so localhost IPC works.

## Testing
Unit tests live beside the code. Do not run a real install under `/tmp` (tmpfs is too small for Studio + `WebView2`); use a disk-backed `XDG_*` root and a fake `xdg-mime` on `PATH` so the real URL handler is not changed. They must not use the network, Wine, or real user directories. Manual end-to-end: `radiostrap install`, `radiostrap run`, enable MCP in Studio, then `printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}\n' | radiostrap mcp | jq .`.

## Commit style
Conventional Commits (`feat:`, `fix:`, `refactor:`, `docs:`, `test:`, `chore:`), imperative subject ≤ 72 chars; new dependencies justified in the body.

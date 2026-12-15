# Radiostrap

Install, update and run **Roblox Studio** on Linux through Wine or Proton ([umu-launcher](https://github.com/Open-Wine-Components/umu-launcher)), with Studio's official MCP server exposed to AI clients on the host.

Studio only. No player client, no overlays.

## Install

```sh
./install.sh            # builds with cargo, installs to ~/.local/bin/radiostrap
```

Needs Rust (`cargo`), `wine` or `umu-run`, GTK 4 and libadwaita (for the GUI), and `~/.local/bin` in `PATH`. `./install.sh --uninstall` removes the binary. For a CLI-only build without GTK: `cargo build --release --no-default-features`.

## Use

```sh
radiostrap install      # download Studio + WebView2 into the prefix, register URL handlers
radiostrap run          # start Studio (prints the active config)
radiostrap update       # install the latest Studio version
radiostrap doctor       # check runner, install, URL handler, Rojo, file dialogs
radiostrap kill         # stop Studio and the Wine server
radiostrap rojo-plugin  # install Rojo's Studio plugin (matches `rojo --version`)
radiostrap --help
```

Run with no arguments, `radiostrap` opens the GUI (Studio actions, settings, AI & Rojo, logs). `radiostrap --headless` never opens it and prints help instead.

Every `run` also:
- maps Segoe UI to Selawik and uses Studio's own Source Sans Pro for Wine's UI fonts, so text looks like on Windows;
- keeps Rojo's plugin in step with the `rojo` CLI on `PATH` (`rojo plugin install` cannot find Studio on Linux);
- writes the file-dialog policy read by [radiowine](../radiowine).

## Native file dialogs and dock panels (radiowine)

Stock Wine shows its own file and folder pickers (Script Sync's "Sync with Directory" included) and hands dock-panel drags to the window manager. The sibling `radiowine` repo builds Wine 11.23 with xdg-desktop-portal dialogs and an owned-window move fix. Once built (`~/.local/share/radiowine/current/bin/wine`), `runner.kind = "auto"` and `"wine"` use it automatically; `studio.file_dialog = "auto" | "always" | "never"` picks the dialog policy. umu/Proton keeps the stock dialogs.

## Config

The first run creates `~/.config/radiostrap/config.toml` with every option as a commented example. Main ones:

```toml
[studio]
renderer = "vulkan"       # vulkan | dxvk | opengl
display = "xwayland"      # xwayland | wayland | x11
virtual_desktop = ""      # e.g. "1920x1080"
theme = "auto"            # auto | light | dark
file_dialog = "auto"      # auto | always | never (radiowine only)

[studio.fflags]
DFIntTaskSchedulerTargetFps = 144
```

`radiostrap config show` prints the effective config, `radiostrap config path` its location.

## AI (MCP)

`radiostrap run` writes `~/.local/share/radiostrap/studio-mcp` and prints its path. Use it as the stdio server command in your AI client, and enable MCP in Studio (Assistant → Manage MCP Servers). `radiostrap mcp --print-config` prints a ready JSON snippet.

## Files

| What | Where |
|---|---|
| Config | `~/.config/radiostrap/config.toml` |
| Prefix and Studio | `~/.local/share/radiostrap/` |
| Logs (one per session) | `~/.local/state/radiostrap/logs/` |

## Known limits

Docking panels can misbehave on stock Wine. Use radiowine, or try `studio.virtual_desktop`. See `AGENTS.md`.

## Development

```sh
cargo build && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
cargo clippy --all-targets --no-default-features -- -D warnings   # CLI-only build
```

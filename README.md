# Radiostrap

Install, update and run **Roblox Studio** on Linux through Wine or Proton ([umu-launcher](https://github.com/Open-Wine-Components/umu-launcher)), with Studio's official MCP server exposed to AI clients on the host.

Studio only. No player client, no overlays.

## Install

```sh
./install.sh            # builds with cargo, installs to ~/.local/bin/radiostrap
```

Needs Rust (`cargo`), `wine` or `umu-run`, and `~/.local/bin` in `PATH`. `./install.sh --uninstall` removes the binary.

## Use

```sh
radiostrap install      # download Studio + WebView2 into the prefix, register URL handlers
radiostrap run          # start Studio (prints the active config)
radiostrap update       # install the latest Studio version
radiostrap doctor       # check runner, install, URL handler
radiostrap kill         # stop Studio and the Wine server
radiostrap --help
```

Run with no arguments, `radiostrap` only prints help.

## Config

The first run creates `~/.config/radiostrap/config.toml` with every option as a commented example. Main ones:

```toml
[studio]
renderer = "vulkan"       # vulkan | dxvk | opengl
display = "xwayland"      # xwayland | wayland | x11
virtual_desktop = ""      # e.g. "1920x1080"
theme = "auto"            # auto | light | dark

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

Docking panels can misbehave on stock Wine. Try `studio.virtual_desktop`, or a Wine build patched as TuxBlox does. See `AGENTS.md`.

## Development

```sh
cargo build && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

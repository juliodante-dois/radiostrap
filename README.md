<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-lockup-reversed.svg">
    <img src="assets/logo-lockup.svg" alt="Radiostrap" height="96">
  </picture>
</p>

# Radiostrap

Roblox Studio on Linux. Ships a CLI and a GTK4/libadwaita GUI.

Install, update and run **Roblox Studio** on Linux through Wine or Proton ([umu-launcher](https://github.com/Open-Wine-Components/umu-launcher)). It also exposes Studio's official MCP server to AI clients on the host (Claude Code, Cursor, etc.).

**This is *experimental* software. We will try our best to help you if needed.**

Roblox Corporation does not endorse or support this project.

## Install from Source

### 1. Dependencies

You need a Rust toolchain (1.85+, edition 2024; use [rustup](https://rustup.rs) if your distro's is older), `just`, GTK 4 + libadwaita 1.5+ (GUI), a runner (Wine or umu-launcher), and a few desktop tools (`xdg-mime`, `gdbus`).

**Arch**
```sh
sudo pacman -S --needed base-devel rust just pkgconf gtk4 libadwaita glib2 xdg-utils wine
# or Proton instead of plain Wine (AUR): yay -S umu-launcher
```
**Fedora**
```sh
sudo dnf install gcc pkgconf-pkg-config rust cargo just gtk4-devel libadwaita-devel glib2 xdg-utils wine
# or Proton instead of plain Wine: sudo dnf install umu-launcher
```
**Debian / Ubuntu**
```sh
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev libglib2.0-bin xdg-utils wine just
curl https://sh.rustup.rs -sSf | sh   # distro rustc is usually too old
```
Needs Debian 13+ or Ubuntu 24.04+ (older releases ship libadwaita < 1.5). `just` is not packaged on some releases: `cargo install just`.

For a CLI-only build, GTK and libadwaita are not needed: `just release-cli`.

### 2. Build and install or uninstall

```sh
git clone https://github.com/juliodante-dois/radiostrap
cd radiostrap
just install            # builds and installs to ~/.local/bin/radiostrap
```

Make sure `~/.local/bin` is in your `PATH`.

If you want to **uninstall** it:
```sh
just uninstall          # removes the binary; config, data and logs are kept
```

### 3. First run

```sh
radiostrap install      # download Studio + WebView2 into the prefix, register URL handlers
radiostrap run          # start Studio
```

## Use

```sh
radiostrap              # open the GUI (needs a display)
radiostrap update       # install the latest Studio version
radiostrap self-update  # install the latest Radiostrap (--check only looks)
radiostrap doctor       # check runner, install, URL handler, Rojo, file dialogs
radiostrap kill         # stop Studio and the Wine server
radiostrap register     # re-take the roblox-studio URL handlers (e.g. after Vinegar)
radiostrap rojo-plugin  # install Rojo's Studio plugin (matches `rojo --version`)
radiostrap --help
```

Every `run` also maps Segoe UI to Selawik (text looks like Windows), keeps Rojo's plugin in step with the `rojo` CLI, and writes the file-dialog policy.

## Config

`~/.config/radiostrap/config.toml` is created on first run with every option as a commented example.

```toml
[runner]
kind = "auto"             # auto | wine | umu

[studio]
renderer = "vulkan"       # vulkan | dxvk | opengl
display = "xwayland"      # xwayland | wayland | x11
virtual_desktop = ""      # e.g. "1920x1080"
theme = "auto"            # auto | light | dark
file_dialog = "auto"      # auto | always | never (radiowine only)

[studio.fflags]
DFIntTaskSchedulerTargetFps = 144

[updates]
check = true              # tell you when a newer Radiostrap is out
```

`radiostrap config show` prints the effective config, `radiostrap config path` its location.

## Updating Radiostrap

Radiostrap looks for a new release when the GUI opens or `radiostrap run` starts Studio, and tells you. It installs nothing until you click **Update** or run `radiostrap self-update`.

An update is installed only if it is newer and matches a manifest signed with the project's Ed25519 key, which is built into Radiostrap. The new binary must also start on your system before it replaces the old one. Copies owned by root or a package manager are left alone. Versions up to 0.1.3 have no updater: install 0.2.0 or later by hand once.

## AI (MCP)

`radiostrap run` writes `~/.local/share/radiostrap/studio-mcp` and prints its path. Use it as the stdio server command in your AI client, and enable MCP in Studio (Assistant → Manage MCP Servers). `radiostrap mcp --print-config` prints a ready JSON snippet.

## Better Wine: radiowine

Stock Wine shows its own file pickers and drags dock panels badly. The sibling `radiowine` project builds a patched Wine with portal file dialogs and a dock-drag fix. Install it from its releases (`install.sh`, per user or `--system`) or build it. `runner.kind = "auto"` uses `~/.local/share/radiowine/current/bin/wine`, else `/opt/radiowine/current/bin/wine`. Without it, try `studio.virtual_desktop`. Proton keeps the stock dialogs.

## Files

| What | Where |
|---|---|
| Config | `~/.config/radiostrap/config.toml` |
| Prefix and Studio | `~/.local/share/radiostrap/` |
| Logs (one per session) | `~/.local/state/radiostrap/logs/` |

## FAQ

### Why does this exist, if there is Vinegar?
Vinegar isn't good enough for my needs. There is also TuxBlox, but it doesn't work well on my machine and is pretty unusable.

### Is this vibecoded?
Yes, it is, idc. I just needed a fast solution.

### Do you accept contributions?
Yes, but when contributing, say whether you used AI or not. Be civilized. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Development

```sh
just debug      # debug build
just release    # optimized build
just dist       # release tarball + sha256 in dist/
just check      # fmt, clippy (with and without GUI), tests
```

See [AGENTS.md](AGENTS.md) for layout and code rules.

## License

[GPL-3.0-or-later](LICENSE). Copies and derivatives must stay open under the same license.

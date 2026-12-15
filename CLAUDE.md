@AGENTS.md

# Claude Code notes

- Run `just check` before calling work done. Never run a real `radiostrap install` in `/tmp`.
- Do not touch `~/.config/radiostrap`, `~/.local/share/radiostrap` or the real `xdg-mime` handler from tests or experiments.
- Never add stdout output outside the commands listed in AGENTS.md; it corrupts the MCP stream.
- Mark anything not verified against real Studio/Wine as `unverified`.
- Commits: Conventional Commits, no AI co-author trailers unless the user asks.

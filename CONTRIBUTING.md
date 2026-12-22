# Contributing

Thanks for helping. Be civil: no insults, no pressure, no entitlement. Maintainers may close threads that break this.

## AI disclosure

This project is largely AI-written, so AI-assisted contributions are fine. **State in your PR or issue whether you used AI**, and which tool if you did. You must understand and have tested what you submit.

## Setup

```sh
cargo install just       # or your package manager
just debug               # build
just check               # fmt + clippy (with and without GUI) + tests
```

Build dependencies are listed in the [README](README.md#install).

## Rules

- Follow `AGENTS.md` (code rules, layout). Highlights: no `unwrap`/`expect`/`panic!`/indexing in non-test code, no `unsafe`, no async, blocking I/O only.
- stdout is reserved for a few commands (the MCP stream depends on it). Use `log` everywhere else.
- New dependencies need a justification in the commit body.
- Tests must not touch the network, Wine, or real user directories. Use `Dirs::under(tempdir)`.
- Mark unverified claims about Roblox/Wine behavior as `unverified` in comments.
- Scope: Roblox Studio on Linux only. No player client, overlays or FFlag editor.

## Pull requests

1. Open an issue first for large changes.
2. Keep PRs small and focused. Use Conventional Commits (`feat:`, `fix:`, `docs:`, ...), subject ≤ 72 chars.
3. `just check` must pass.
4. Say how you tested it (distro, Wine or Proton, Studio version) and whether AI was used.

## Releasing (maintainer)

Bump the version in `Cargo.toml` and `Cargo.lock`, commit, then push a `v<version>` tag. CI builds the binaries and signs `update-manifest.signed` with the `UPDATE_SIGNING_KEY` secret of the `release` environment. The matching public key is `src/selfupdate/public_key.der`.

- Key lost: installed copies can no longer self-update; users must install a new release by hand.
- Key leaked: replace the secret and `public_key.der`. One release signed with the old key must carry the new public key to installed copies.

## License

By contributing you agree your work is licensed under GPL-3.0-or-later, like the rest of the project.

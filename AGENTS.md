# Language

English for all project-owned identifiers, comments, UI text, logs, tests, docs and scripts. Conversation may use the user's language.

# Purpose

Noxen is a personal Samsung TV app (QE55S85D, Tizen 8.0, sideloaded in Developer Mode, never published to the store). It shows a TMDB-powered home screen and plays titles with the player from <https://vidrift.net/>. Tizen TVs run only web apps, so the app is Rust compiled to WebAssembly inside a Tizen web shell; Rust also provides the `noxen` command line tool.

# Platforms

**macOS only for now.** Linux and Windows are "soon": do not build, test, package or fix anything for them, and do not add them to CI, until the owner asks. This is about the computer that runs Noxen; the app it installs is for Samsung Tizen TVs.

# Formatting

2 spaces, LF, final newline (EditorConfig and `rustfmt.toml` match). Run `cargo fmt --all` after Rust changes.

# Layout

Workspace: `apps/*` (executables), `crates/*` (libraries), `web/` (static Tizen shell: `config.xml`, `index.html`, CSS, icon).

- `apps/noxen-tv`: thin CLI. Logic lives in crates.
- `apps/noxen-mac`: thin Mac app (`Noxen`, GPUI Kit) that shows the history of work done on this Mac; logic in `crates/app` and `crates/ui`. Verify UI changes by running it (`bun run dev` (it quits the running dev app and opens the new build)).
- `crates/activity`: JSONL history of steps, written by both the CLI and the Mac app.
- `crates/storage`: data directory, `settings.json` (language, theme), private (0600) files and Keychain secrets. Secrets never go to new plaintext files or unredacted into the history (`crates/activity/src/redact.rs`).
- `crates/cert`: makes the Samsung certificate (sign-in listener, CSRs, PKCS#12 files); the server calls cannot be tested without a real Samsung account.
- `crates/tizen`: the workflow (web build, certificate creation and import, package, install, launch) as `Job` values. No Tizen Studio: it uses `crates/wgt` and `crates/sdb`.
- `crates/wgt`: builds the `.wgt` and signs it (W3C widget XML signatures: `author-signature.xml`, `signature1.xml`) with the author and distributor PKCS#12 files.
- `crates/sdb`: sdb client over TCP 26101 (capability, shell, sync push); install is `0 vd_appinstall`, launch `0 was_execute`.
- `crates/tmdb`: TMDB types and URL builders, no I/O, so it is testable natively.
- `crates/tv`: the WASM app (`cdylib`). Only crate that touches `web-sys`.

No `unsafe` (`unsafe_code = "deny"`). Start with `scripts/code-map.sh`; give each new file a `//!` header; split files that pass about 400 lines. Update `docs/development.md` when the workflow changes.

# TV constraints

- Remote keys: Back is keyCode 10009; arrows are 37-40. Focus is a `.focus` class, never the mouse.
- Design for 1920x1080, text readable from 3 m (28px or larger body text).
- Tizen 8 runs Chromium 108-class web engine: avoid brand-new web APIs.
- The TMDB token is baked into the build from `TMDB_TOKEN`; never commit it. `.env`, `.env.local`, `*.p12`, `*.pwd` are ignored (the throwaway test certificates in `crates/wgt/tests/fixtures` are the exception).
- TMDB account: the TV signs in with the v3 request-token flow (QR code, the user approves on themoviedb.org; the user's own password is never typed into Noxen). The session id and the watched list (TMDB has no watched list) live in the TV's local storage. **No build carries an account**; a reinstall that clears the storage means signing in again on the TV. Sign-out on the profile page revokes the session (`crates/tv/src/store.rs`; builders and parsers in `crates/tmdb/src/account.rs` and `marks.rs`). `noxen tmdb-logout` (`crates/tizen/src/account.rs`) ends the session older versions saved on the Mac.
- Network: only the hosts in `web/config.xml` and the CSP in `web/index.html`; no inline scripts.
- Player: vidrift.net embed in a full-screen iframe (`crates/tv/src/player.rs`, URLs in `noxen_tmdb::player_url`, docs at <https://vidrift.net/docs>). Never add `sandbox` to the iframe; the player's own Exit button sends `vidrift:exit`.

# Icon

`apps/noxen-mac/resources/icon.svg` is the single source. `bun run icon` renders it (headless Chrome) into `AppIcon.icns` and the TV icon `web/icon.png`; commit both outputs.

# Tests

Tests live in the owning package's `tests/` (the scripts' tests in the root `tests/`, run with `bun test tests`). Tests never read the real data directory or Keychain. No inline test modules in production files. Tests that touch files use temporary directories.

# Checks

Run `cargo fmt --all --check && cargo clippy --workspace --all-targets && cargo test --workspace` before finishing, and `cargo check -p noxen-tv --target wasm32-unknown-unknown`. Commit or push only when the user asks.

# Mac interface

Look follows AppForge: activity bar, Primer palette in `crates/ui/src/theme.rs`, Geist font. All UI text goes through `i18n::tr` with keys in `crates/ui/locales/{en,tr}.json`; both files keep identical keys (a test checks it). Colors come from `colors(cx)`, not raw values. UI changes are verified by running `bun run dev` (it quits the running dev app and opens the new build); a test data directory outside `~/Desktop` avoids a macOS folder prompt.

# Certificate

The Samsung developer certificate is made once by Noxen itself (`crates/cert`: Samsung sign-in in the browser, CSRs to Samsung's certificate server; no Tizen Studio, no other tool; a folder from Apps2Samsung or Tizen Studio can still be imported) and kept in `<data dir>/certificate/` (`author.p12`, `distributor.p12`), with the password in the Keychain. Signing and install are written from public descriptions and tested against a fake sdbd and self-made keys; whether a real TV accepts the output is only known after the first real Deploy. Report what the TV prints on failure (`install_failure_reason` maps the codes).

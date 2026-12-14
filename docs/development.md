# Development

Noxen runs on **macOS only** for now. Linux and Windows support is coming soon; nothing is built or tested for them.

## One-time setup

1. Rust: `rustup target add wasm32-unknown-unknown` and `cargo install wasm-bindgen-cli --version 0.2.129`.
2. TMDB v4 read token in `.env.local` (copy `.env.example`): `TMDB_TOKEN=...`.
3. Samsung certificate, once, without Tizen Studio or other tools: after TV Developer Mode (below), `cargo run -q -- create-certificate <tv-ip>` (or the Guide's button). Noxen reads the TV's DUID, opens Samsung's sign-in page in the browser (the password is typed there, never in Noxen; the answer comes back to port 4794 on this Mac), sends the two certificate requests to Samsung (`crates/cert`) and keeps `author.p12` and `distributor.p12` in the data directory and their password in the Keychain. A folder made elsewhere (Apps2Samsung, Tizen Studio) still imports with `cargo run -q -- certificate <folder>`.

## Update dependencies

`bun run update` raises every Rust dependency to its newest version, including breaking ones, then refreshes `Cargo.lock` (it needs `cargo install cargo-edit`). Run `bun run check` afterwards. `wasm-bindgen` stays at its pinned version: it has to match the `wasm-bindgen-cli` installed above, so raise both by hand, together with the version in `crates/tizen/src/doctor.rs`.

## TV Developer Mode

1. Apps screen on the TV, press `1 2 3 4 5` on the remote, switch Developer Mode on, enter this Mac's IP, reboot the TV.
2. The Mac app's Guide shows this Mac's IP and has a "Find the TV" button: it checks the Mac's /24 network for hosts with sdb port 26101 open (`noxen_sdb::discover`) and types the address in the TV field. By hand: TV Settings > All Settings > Connection > Network > Network Status > IP Settings.
3. `cargo run -q -- connect <tv-ip>` shows the TV's platform version and DUID (sdb port 26101).

## Daily loop

```sh
cargo run -q -- doctor
cargo run -q -- deploy <tv-ip>   # build + package + install + launch
```

The TV app's WebAssembly build is compiled into `<data dir>/build-target/` (not `target/`), so a build started from the Mac app also works when macOS does not let that app write inside `~/Desktop`.

Individual steps: `build`, `package`, `install <ip>`, `run <ip>`. Everything is done by Noxen itself over sdb; no Tizen tools are needed.

## Look at the TV app in Chrome

`bun run web` builds the app and serves `dist-tv/` at http://127.0.0.1:5173/ (this Mac only), then opens Chrome. Reload the page after rebuilding (run the command again). Remote keys do not exist in a browser: use the arrow keys; the Back key (exit) only works on the TV. The TMDB token must be saved in the Guide or exported as `TMDB_TOKEN`, otherwise each row shows an error.

The search screen stores up to eight recent queries in browser local storage. With the query empty, move below the keyboard and press OK on a recent query to search for it again.

On a show's detail screen, each season has an episode row below the title information. Use Up or Down to move between seasons, Left or Right to choose an episode, and OK to play. Back returns from the player to the focused episode. In Chrome, use Enter for OK and Escape for Back. The main Play button resumes the episode saved for that show when available.

During playback, press Up or Down to open Noxen's player settings. Use Left or Right to stage a setting and select **Kaydet** to apply it. Back discards pending edits. Save the server change first, then reopen the menu to choose audio or subtitles from the new stream. TV subtitles use 200% of the player's default size.

## What the TV needs (found on a QE55S85D, Tizen 9.0)

- **Writes are capped at 4096 bytes.** The TV announces 262044 in the sdb handshake but resets the connection on any larger `WRTE`. `crates/sdb` uses 4096 (`MAX_WRITE`). The `SEND` request is `<path>,<mode>` (mode 33188).
- **Package id is 10 characters.** `config.xml` uses `NoxenApp01.Noxen` (package `NoxenApp01`); the 9-character `Noxen0001` gave `Load archive info fail [118, -4]`.
- **Signature layout follows Tizen Studio.** Certificates and `SignatureValue` are base64 with a line break first, lines of 76 characters, and a line break last; one long line gave `Invalid format of certificate in signature [118, -12]`. File names in `Reference URI` are percent-encoded, including `/` as `%2F`.
- **Failures keep the whole chain.** History shows `a: b: c`, not just the top line.

## TMDB account

The TV signs in by itself, at run time: Profile > "TMDB hesabına bağlan" shows a QR code, you approve on themoviedb.org on your phone, and the session is kept in the TV app's local storage. No build or package carries an account.

**After a reinstall:** an update that keeps the app's storage keeps the sign-in. When the TV clears the storage (it can, on a reinstall), the app starts signed out and you scan the QR code again. The watched list, progress and search history live in the same storage.

**Sign out:** Profile > "Hesaptan çıkış yap". The account leaves the TV at once and stays gone after a restart; the app then asks TMDB to end the session, and tries again at each start until TMDB confirms.

**Coming from an older version:** versions before this one connected the account on the Mac and built the session into the app. Run `cargo run -q -- tmdb-logout` once to end that session and delete `<data dir>/tmdb_session.json`, then deploy and sign in on the TV. Packages built earlier (`dist-wgt/`) still contain it.

## Secrets on the Mac

The TMDB token and the certificate password are kept in the macOS Keychain (service `com.cagatayldzz.noxen`, one item per data directory). The first time a program reads an item another program saved (the CLI and the Mac app are two), macOS asks; choose "Always Allow". An unsigned CLI build changes with every rebuild, so it can ask again. `TMDB_TOKEN` in the environment or `.env.local` still wins and needs no Keychain.

Plaintext `tmdb_token` and `certificate/password.txt` files of older versions move into the Keychain when the CLI or the Mac app starts; each file is removed only after the Keychain returns the same value. The data folder is 0700 and the files with secrets are created 0600.

The history (`activity.jsonl`) is redacted before it is written: tokens, session ids, passwords, TV DUIDs, account emails and sign-in addresses. A history from an older version is cleaned at the same start-up. The output printed by the CLI as a step runs is not redacted.

## What a build may contain

The build carries the TMDB read token, so do not share `dist-tv/` or `dist-wgt/`. The build fails when the output holds a credential file, a private key, the certificate password or an old account session; packaging also refuses links. CI (`.github/workflows/check.yml`) uses a dummy token and no account or certificate. The test certificates are described in `crates/wgt/tests/fixtures/README.md`.

## Network rules of the TV app

`web/config.xml` (`<access>`) and the Content Security Policy in `web/index.html` allow TMDB, its image host and the vidrift player only. A new host needs both (and `crates/tizen/tests/web_shell.rs`). Check playback on the real TV after changing them: the player loads its video from inside its own frame.

`bun test tests` runs the preview server's tests (`bun run check` includes them).

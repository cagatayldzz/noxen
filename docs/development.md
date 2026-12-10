# Development

## One-time setup

1. Rust: `rustup target add wasm32-unknown-unknown` and `cargo install wasm-bindgen-cli --version 0.2.129`.
2. TMDB v4 read token in `.env.local` (copy `.env.example`): `TMDB_TOKEN=...`.
3. Samsung certificate, once, without Tizen Studio or other tools: after TV Developer Mode (below), `cargo run -q -- create-certificate <tv-ip>` (or the Guide's button). Noxen reads the TV's DUID, opens Samsung's sign-in page in the browser (the password is typed there, never in Noxen; the answer comes back to port 4794 on this Mac), sends the two certificate requests to Samsung (`crates/cert`) and keeps `author.p12`, `distributor.p12` and `password.txt` in the data directory. A folder made elsewhere (Apps2Samsung, Tizen Studio) still imports with `cargo run -q -- certificate <folder>`.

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

`bun run web` builds the app and serves `dist-tv/` at http://localhost:5173/, then opens Chrome. Reload the page after rebuilding (run the command again). Remote keys do not exist in a browser: use the arrow keys; the Back key (exit) only works on the TV. The TMDB token must be saved (Guide, step 4) or exported as `TMDB_TOKEN`, otherwise each row shows an error.

The search screen stores up to eight recent queries in browser local storage. With the query empty, move below the keyboard and press OK on a recent query to search for it again.

On a show's detail screen, each season has an episode row below the title information. Use Up or Down to move between seasons, Left or Right to choose an episode, and OK to play. Back returns from the player to the focused episode. In Chrome, use Enter for OK and Escape for Back. The main Play button resumes the episode saved for that show when available.

During playback, press Up or Down to open Noxen's player settings. Use Left or Right to stage a setting and select **Kaydet** to apply it. Back discards pending edits. Save the server change first, then reopen the menu to choose audio or subtitles from the new stream. TV subtitles use 200% of the player's default size.

## What the TV needs (found on a QE55S85D, Tizen 9.0)

- **Writes are capped at 4096 bytes.** The TV announces 262044 in the sdb handshake but resets the connection on any larger `WRTE`. `crates/sdb` uses 4096 (`MAX_WRITE`). The `SEND` request is `<path>,<mode>` (mode 33188).
- **Package id is 10 characters.** `config.xml` uses `NoxenApp01.Noxen` (package `NoxenApp01`); the 9-character `Noxen0001` gave `Load archive info fail [118, -4]`.
- **Signature layout follows Tizen Studio.** Certificates and `SignatureValue` are base64 with a line break first, lines of 76 characters, and a line break last; one long line gave `Invalid format of certificate in signature [118, -12]`. File names in `Reference URI` are percent-encoded, including `/` as `%2F`.
- **Failures keep the whole chain.** History shows `a: b: c`, not just the top line.

## TMDB account across installs

A reinstall can clear the app's storage on the TV, which signed the account out every time. Guide step "Connect your TMDB account" (or `noxen tmdb-login`) approves a request token on themoviedb.org in the browser and keeps the session in `<data dir>/tmdb_session.json`. Builds embed it as `TMDB_SESSION`; the TV uses it when its own storage has no session. Signing out on the TV sets a flag so the embedded account does not sign it back in.

# Development

## One-time setup

1. Rust: `rustup target add wasm32-unknown-unknown` and `cargo install wasm-bindgen-cli --version 0.2.129`.
2. TMDB v4 read token in `.env.local` (copy `.env.example`): `TMDB_TOKEN=...`.
3. Samsung certificate, once, without Tizen Studio: install [Apps2Samsung](https://github.com/Apps2Samsung/Apps2Samsung/releases), sign in with your Samsung account and create the certificate for your TV (it reads the TV's DUID). Then `cargo run -q -- certificate <folder>` (or the Guide's Import) with the folder that has `author.p12`, `distributor.p12` and `password.txt`.

## TV Developer Mode

1. Apps screen on the TV, press `1 2 3 4 5` on the remote, switch Developer Mode on, enter this Mac's IP, reboot the TV.
2. `cargo run -q -- connect <tv-ip>` shows the TV's platform version and DUID (sdb port 26101).

## Daily loop

```sh
cargo run -q -- doctor
cargo run -q -- deploy <tv-ip>   # build + package + install + launch
```

Individual steps: `build`, `package`, `install <ip>`, `run <ip>`. Everything is done by Noxen itself over sdb; no Tizen tools are needed.

## Look at the TV app in Chrome

`bun run web` builds the app and serves `dist/` at http://localhost:5173/, then opens Chrome. Reload the page after rebuilding (run the command again). Remote keys do not exist in a browser: use the arrow keys; the Back key (exit) only works on the TV. The TMDB token must be saved (Guide, step 4) or exported as `TMDB_TOKEN`, otherwise each row shows an error.

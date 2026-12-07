# Development

## One-time setup

1. Rust: `rustup target add wasm32-unknown-unknown` and `cargo install wasm-bindgen-cli --version 0.2.129`.
2. Tizen Studio CLI (with the TV Extensions package) in `~/tizen-studio`, or set `TIZEN_STUDIO`.
3. A Samsung certificate profile named `noxen` (Certificate Manager, "Samsung" type, TV device). The certificate must include the TV's DUID.
4. TMDB v4 read access token: `export TMDB_TOKEN=...`.

## TV Developer Mode

1. Apps screen on the TV, press `1 2 3 4 5` on the remote, switch Developer Mode on, enter this Mac's IP, reboot the TV.
2. `noxen connect <tv-ip>` (sdb port 26101).

## Daily loop

```sh
cargo run -q -- doctor
cargo run -q -- deploy <tv-ip>   # build + package + install + launch
```

Individual steps: `build`, `package`, `install <ip>`, `run <ip>`.

## Look at the TV app in Chrome

`bun run web` builds the app and serves `dist/` at http://localhost:5173/, then opens Chrome. Reload the page after rebuilding (run the command again). Remote keys do not exist in a browser: use the arrow keys; the Back key (exit) only works on the TV. The TMDB token must be saved (Guide, step 4) or exported as `TMDB_TOKEN`, otherwise each row shows an error.

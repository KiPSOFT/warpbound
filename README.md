# Warpbound

[Türkçe](README.tr.md) · [Play Live (`warpbound.online`)](https://warpbound.online) · [Galactic Board](/pano) · [Desktop Releases](https://github.com/KiPSOFT/warpbound/releases/latest)

Warpbound is a pure-Rust (`wgpu` + `winit` + `egui`) multiplayer 3D spaceflight simulator targeting WebGPU/WebGL2 (WebAssembly) and native macOS, Windows, and Linux desktops.

Fly from a 3D cockpit or 3rd-person camera, dock inside animated 3D station hangars with live space views, mine asteroids, trade across live markets, fight Kragor raiders with phasers & shields, and expand the galaxy through **Universea AI** — an autonomous Game Master running on Cloudflare Workers + D1.

## Controls

- **WASD / Arrows:** Thrust & strafe (in hangar: look around)
- **Mouse / Touch:** Steer pitch & yaw (or look around inside the 3D hangar)
- **Q / E:** Roll left / right
- **Shift:** Impulse Boost (free flight) / Autopilot Turbo 2.2x
- **M / Esc:** Navigation Center (Maps, Missions, Trade, Shipyard, Exploration, Services, Comms)
- **V:** Toggle Cockpit / 3rd-Person Camera
- **F:** Dock at nearby station
- **T:** Scan planet, star, or Frontier Warp Signature
- **Space:** Asteroid mining laser (or fire at locked Kragor)
- **X:** Fire combat phasers (hold for rapid fire) · **R / Shift+R:** Cycle target / Auto-lock
- **U / J:** Mute audio / Toggle music

## Run Locally

### Native Desktop (macOS / Windows / Linux)
```sh
cargo run --locked -p warpbound
```

### WebAssembly (Browser)
```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p warpbound --target wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
wasm-bindgen --target web --out-dir web target/wasm32-unknown-unknown/release/warpbound.wasm
```

### Local Backend (Cloudflare Workers + D1)
```sh
npx wrangler@4.173.1 d1 execute warpbound-db --local --file=cloudflare/schema.sql
npx wrangler@4.173.1 dev
```

## CI & Releases
- Pushing to `main` runs `cargo test --locked`, `wasm32` build, JS syntax checks, and `node --test cloudflare/*.test.mjs tests/*.test.mjs`, then deploys to Cloudflare (`warpbound.online`).
- Tagging `v*` triggers `.github/workflows/desktop.yml` to package and publish public GitHub Releases for **macOS (`.dmg`)**, **Windows (`.msi`)**, and **Linux (`.AppImage`)**.

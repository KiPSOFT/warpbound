# Yörünge (Warpbound)

[Türkçe](README.tr.md)

Yörünge is a first-person spaceflight simulator for the browser. Fly from a 3D cockpit, approach orbiting ports, mine asteroids and plan warp routes. Four ship classes support trading, mining and exploration. Station markets, missions and upgrades share a persistent multiplayer universe on Cloudflare Workers and D1. The flight simulation runs locally in Rust compiled to WebAssembly.

## Flight controls

Use the arrow keys for thrust and lateral movement, the mouse to steer, and Q and E to roll. Press F to dock when a port comes within range. M opens navigation and T scans a nearby exploration target.

## Run locally

Install Rust with rustup, then build the browser client from the repository root.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p yorunge-wasm --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/yorunge_wasm.wasm web/yorunge.wasm
python3 -m http.server 8000 --directory web
```

Open http://localhost:8000 for single-player flight. To try multiplayer locally, initialize the local D1 database and run the Worker with Node.js and Wrangler.

```sh
npx wrangler@4.171.0 d1 execute warpbound-db --local --file=cloudflare/schema.sql
npx wrangler@4.171.0 dev
```

## Cloudflare deployment

The configuration targets the warpbound Worker and its existing warpbound-db database. For a fresh installation, create a D1 database, set its ID in wrangler.toml and apply cloudflare/schema.sql with Wrangler D1 execute using --remote.

In the GitHub production environment, set CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_API_TOKEN as secrets. Scope the deployment token to the target account and Worker deployment permissions. Pull requests run Rust tests, a WebAssembly build and JavaScript syntax checks. Successful checks on main allow the deploy job to publish the Worker and browser assets. The workflow leaves production data and schema management to the operator.

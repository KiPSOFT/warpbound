# WARPBOUND Agent Guidelines

## Shared "How to Play" Single Source of Truth
- **`web/guide.json`** is the single source of truth for the bilingual (TR + EN) **"Nasıl Oynanır / How to Play"** guide.
- It is embedded directly into the Rust game client (`crates/warpbound/src/cockpit/guide.rs` via `include_str!("../../../web/guide.json")`) AND fetched dynamically by the Galactic Board (`web/pano.html` / `web/pano.js`).
- **Rule:** Whenever any gameplay mechanic, control/keybinding, ship class, enemy behavior, survival rule, or Universea feature is added or changed, you MUST update **`web/guide.json`** (both `tr` and `en` fields) so the in-game guide modal and the Galactic Board stay 100% in sync.

## Architecture Notes
- The game client (`crates/warpbound` + `crates/yorunge-core`) is pure Rust (`wgpu` + `winit` + `egui`), targeting WebGPU/WebGL2 (WASM) and native macOS/Windows/Linux.
- Backend APIs and Universea AI live in `cloudflare/` (`worker.js`, `universea.js`, `admin-worker.js`, `world-data.js`, `schema.sql`).
- Never commit hardcoded AI system prompts in git; Universea's `system_prompt` lives strictly in D1 `universea_config`.

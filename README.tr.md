# Warpbound

[English](README.md) · [Canlı Oyna (`warpbound.online`)](https://warpbound.online) · [Galaktik Pano](https://warpbound.online/pano) · [Masaüstü Sürümleri](https://github.com/KiPSOFT/warpbound/releases/latest)

Warpbound, saf Rust (`wgpu` + `winit` + `egui`) ile geliştirilmiş, WebGPU/WebGL2 (WebAssembly) tarayıcılarında ve yerel macOS, Windows, Linux masaüstünde çalışan çok oyunculu 3D uzay uçuş simülasyonudur.

3D kokpitten veya dış kameradan uzay gemini yönet, önü canlı uzaya açılan 3D istasyon hangarlarına yanaş, asteroitlerden maden çıkar, ortak ekonomide ticaret yap, kalkan ve fazerlerle Kragor akıncılarıyla savaş ve Cloudflare Workers + D1 üzerinde yaşayan **Universea AI** ile yeni yıldız sistemleri keşfet.

## Kontroller

- **WASD / Ok Tuşları:** İleri/geri itki ve yana kayma (hangarda: etrafa bakma)
- **Fare / Dokunmatik:** Yönlendirme (hangarda: 3B serbest bakış)
- **Q / E:** Yuvarlanma (roll)
- **Shift:** İmpuls Boost / Otopilot Turbo (2.2x)
- **M / Esc:** Seyrüsefer Merkezi (Haritalar, Görevler, Ticaret, Tersane, Keşif, İkmal, İletişim)
- **V:** Kokpit / 3. Şahıs Dış Kamera
- **F:** Yakındaki istasyona yanaşma
- **T:** Gök cismi veya Sınır Warp İzi taraması
- **Boşluk:** Asteroit maden lazeri (veya kilitli Kragor'a ateş)
- **X:** Savaş lazeri (basılı tutarak seri atış) · **R / Shift+R:** Hedef değiştir / Oto-kilit
- **U / J:** Ses kapat-aç / Müzik kapat-aç

## Yerel Çalıştırma

### Masaüstü (macOS / Windows / Linux)
```sh
cargo run --locked -p warpbound
```

### WebAssembly (Tarayıcı)
```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p warpbound --target wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
wasm-bindgen --target web --out-dir web target/wasm32-unknown-unknown/release/warpbound.wasm
```

### Yerel Sunucu (Cloudflare Workers + D1)
```sh
npx wrangler@4.173.1 d1 execute warpbound-db --local --file=cloudflare/schema.sql
npx wrangler@4.173.1 dev
```

## CI & Masaüstü Yayınları
- `main` dalına push yapıldığında `cargo test --locked`, `wasm32` derlemesi, JS sözdizimi ve `node --test cloudflare/*.test.mjs` testleri çalışır ve ardından Cloudflare (`warpbound.online`) yayını yapılır.
- `v*` etiketi (tag) gönderildiğinde `.github/workflows/desktop.yml` otomatik olarak **macOS (`.dmg`)**, **Windows (`.msi`)** ve **Linux (`.AppImage`)** kurulum paketlerini derleyip herkese açık GitHub Release olarak yayınlar.

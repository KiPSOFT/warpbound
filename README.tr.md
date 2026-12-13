# WARPBOUND — Uzay Simülasyonu

[English](README.md)

**Warpbound**, Rust + WebAssembly çekirdeği üzerinde çalışan, pilot koltuğundan birinci şahıs kokpitle oynanan özgün bir uzay simülasyonudur.

## Özellikler

- **Birinci Şahıs Kokpit & Serbest Uçuş**: Açılışta doğrudan kokpitten siyah uzay, gölgeli gezegenler, halkalı dünyalar ve 3B yaklaşılabilen istasyonlar. Ok tuşlarıyla itki/yana kayma, fareyle yönelme, dokunmatik mobil uçuş kontrolleri ve kademeli yavaşlama.
- **Seyrüsefer Ekranı (`M` / `Esc`)**: Sistem Haritası, Yıldız Haritası, Görev Panosu, İstasyon Pazarı, Tersane, Keşif, İkmal ve İletişim.
- **Otopilot ve Warp Sıçraması**: Süre ve yakıt maliyeti önizlemesi, onay sonrası kokpitten kalkış, warp yükleme, sıçrama, varış ve otomatik yanaşma.
- **4 Gemi Sınıfı & Ekonomi**: Mekik (*Kırlangıç M-1*), Yük Gemisi (*Kervan Y-4*), Madenci Gemisi (*Kazıcı D-3*), Keşif Gemisi (*Ufuk K-7*); ambar, yakıt deposu ve warp motoru yükseltmeleri; üretim/tüketim temelli dinamik pazarlar, stok ihtiyacından doğan görevler, asteroit madenciliği ve NPC yük trafiği.
- **Kalıcı Çok Oyunculu Evren (Cloudflare Workers + D1)**: Pilot hesapları, kalıcı disk kaydı, ortak istasyonlarda liman kanalı sohbeti, sunucu doğrulamalı sensör menzili içi özel mesajlaşma ve çevrim dışıyken sunucuda ilerleyen otopilot yolculukları.
- **Keşif ve Evrenin Genişlemesi**: Gök cismi ve warp anomalisi tarama (`T`), araştırma istasyonuna veri satışı, kişisel/ortak keşif yüzdeleri, ilk keşfeden pilot kaydı ve ortak haritada tüm oyunculara açılan yeni warp rotaları (*Karanlık Kuşak*).

## Uçuş kontrolleri

Ok tuşlarıyla itki ve yanal hareketi, fareyle uçuş yönünü kontrol edin. Q ve E gemiyi döndürür. Liman menzilindeyken F ile yanaşın. M seyrüsefer ekranını açar, T yakındaki keşif hedefini tarar.

## Yerelde çalıştırma

Rust ve rustup kurulu bir sistemde proje kökünden çalıştırın.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p yorunge-wasm --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/yorunge_wasm.wasm web/yorunge.wasm
python3 -m http.server 8000 --directory web
```

Tek oyunculu uçuş için http://localhost:8000 adresini açın. Çok oyunculu sürümü yerelde denemek için Node.js ile yerel D1 şemasını yükleyip Worker’ı başlatın.

```sh
npx wrangler@4.171.0 d1 execute warpbound-db --local --file=cloudflare/schema.sql
npx wrangler@4.171.0 dev
```

## Cloudflare dağıtımı

Yapılandırma warpbound Worker’ını ve mevcut warpbound-db veritabanını kullanır. Yeni kurulumda D1 veritabanı oluşturun, kimliğini wrangler.toml dosyasına yazın ve cloudflare/schema.sql dosyasını Wrangler D1 execute komutunun --remote seçeneğiyle uygulayın.

GitHub’daki production ortamına CLOUDFLARE_ACCOUNT_ID ve CLOUDFLARE_API_TOKEN secret’larını ekleyin. Token yetkilerini hedef hesap ve Worker dağıtımıyla sınırlayın. Pull request’lerde Rust testleri, WebAssembly derlemesi ve JavaScript sözdizimi kontrolleri çalışır. main üzerindeki kontroller başarılı olduğunda dağıtım işi Worker’ı ve tarayıcı dosyalarını yayımlar. Üretim veritabanının şema değişiklikleri ayrı yönetilir.

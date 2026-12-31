# Frockzee

**Frockzee** adalah proyek mesin peramban (browser engine) mandiri yang dikembangkan dengan Rust dan C++, dengan V8 sebagai mesin JavaScript yang direncanakan.

> Status: tahap fondasi repositori. Ini belum merupakan browser engine yang dapat merender situs web.

## Tujuan

Frockzee dikembangkan sebagai engine independen, bukan sebagai aplikasi browser lengkap dan bukan pembungkus Chromium, WebKit, atau Gecko.

## Rancangan teknologi

- **Rust** — inti engine: parsing, DOM, CSS, layout, jaringan, dan koordinasi subsistem.
- **C++** — lapisan integrasi native untuk V8 dan komponen platform yang membutuhkan C++.
- **V8** — eksekusi JavaScript. Integrasi dan Web API akan dibangun bertahap.
- **C ABI** — batas interoperabilitas yang sempit dan stabil jika diperlukan.

## Struktur awal

```text
Frockzee/
├── crates/engine-core/
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       └── main.rs
├── native/v8-host/
│   ├── CMakeLists.txt
│   ├── include/frockzee/v8_host.h
│   └── src/v8_host.cpp
├── docs/architecture.md
├── Cargo.toml
├── CMakeLists.txt
├── README.md
└── roadmap.md
```

## Persyaratan awal

- Rust stable dan Cargo
- CMake
- Kompilator C++20

V8 belum menjadi dependensi yang terpasang pada tahap fondasi ini.

## Menjalankan fondasi Rust

```bash
cargo test
cargo run -p frockzee-engine-core
```

## Prinsip pengembangan

1. Bangun subsistem kecil dengan batas tanggung jawab jelas.
2. Utamakan keamanan memori dan kepemilikan data eksplisit.
3. Hindari dependensi besar sebelum ada kebutuhan arsitektural.
4. Ukur performa sebelum optimasi khusus.
5. Catat kompatibilitas web melalui pengujian bertahap.

Lihat [roadmap.md](roadmap.md), [docs/architecture.md](docs/architecture.md), [kebijakan versi](VERSIONING.md), dan [panduan kontribusi](CONTRIBUTING.md). Bug dapat dilaporkan melalui GitHub Issues dengan template **Laporan Bug**.

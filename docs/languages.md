# Pembagian Bahasa Frockzee

Setiap bahasa dipakai di bagian yang menjadi kekuatannya. Dokumen ini adalah rancangan; yang sudah diimplementasikan baru inti Rust dan stub C++.

| Bahasa | Tugas | Status |
|---|---|---|
| Rust | inti engine: parser, DOM, CSS, layout, display list, jaringan | dipakai |
| C++ | integrasi V8; Skia jika diperlukan | stub V8 |
| C | hanya bentuk antarmuka (C ABI) agar bahasa lain dapat memakai engine | direncanakan |
| WGSL | shader GPU lewat `wgpu` | direncanakan |
| JavaScript | dijalankan oleh engine untuk halaman web | direncanakan |
| TypeScript | tes dan halaman contoh, dikompilasi ke JavaScript | opsional |
| Python | alat tes, pembuat kode, benchmark | opsional |
| Swift | aplikasi pembungkus iOS/macOS | hanya jika versi itu dibuat |
| Kotlin | aplikasi pembungkus Android | hanya jika versi itu dibuat |

Aplikasi pembungkus memanggil engine lewat C ABI, sehingga logika engine tidak ditulis ulang per platform. Assembly, Zig, dan Go tidak direncanakan.

## Aturan

1. Bahasa baru ditambahkan hanya untuk masalah nyata yang sulit diselesaikan bahasa yang sudah ada.
2. Komunikasi antarbahasa native hanya lewat C ABI yang sempit (lihat [architecture.md](architecture.md)); Rust tetap pemilik data engine.
3. Setiap jembatan antarbahasa wajib memiliki tes.
4. Inti engine tidak bergantung pada platform tertentu. Display list menjadi batas antara engine dan backend grafis.

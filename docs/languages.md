# Pembagian Bahasa Frockzee

Setiap bahasa dipakai di bagian yang menjadi kekuatannya. Dokumen ini adalah rancangan; yang sudah diimplementasikan baru inti Rust dan stub C++.

| Bahasa | Tugas | Alasan | Status |
|---|---|---|---|
| Rust | parser, DOM, CSS, layout, display list, jaringan | keamanan memori untuk konten tidak tepercaya | dipakai |
| C++ | integrasi V8; Skia jika diperlukan | pustaka tersebut ditulis dalam C++ | stub V8 |
| WGSL | shader GPU lewat `wgpu` | rendering GPU dari Rust | direncanakan |
| Python | alat tes, pembuat kode, benchmark | cepat ditulis dan tidak ikut ke dalam engine | opsional |

JavaScript adalah bahasa yang dijalankan engine, bukan bahasa pembangun inti. Kotlin baru dipertimbangkan jika kelak dibuat aplikasi Android pembungkus. Assembly, Zig, dan Go tidak direncanakan.

## Aturan

1. Bahasa baru ditambahkan hanya untuk masalah nyata yang sulit diselesaikan bahasa yang sudah ada.
2. Komunikasi antarbahasa native hanya lewat C ABI yang sempit (lihat [architecture.md](architecture.md)); Rust tetap pemilik data engine.
3. Setiap jembatan antarbahasa wajib memiliki tes.
4. Inti engine tidak bergantung pada platform tertentu. Display list menjadi batas antara engine dan backend grafis.

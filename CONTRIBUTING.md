# Panduan Kontribusi

Terima kasih telah tertarik berkontribusi pada Frockzee. Panduan ini menjelaskan alur dasar agar perubahan mudah ditinjau dan tetap sesuai arsitektur proyek.

## Sebelum mulai

1. Baca [README](README.md), [roadmap](roadmap.md), dan [dokumen arsitektur](docs/architecture.md).
2. Untuk perubahan besar atau perubahan kontrak, buat issue terlebih dahulu agar arah desain dapat dibahas.
3. Kerjakan satu ruang lingkup perubahan yang jelas dalam satu pull request.
4. Jangan mengklaim dukungan standar web sebelum ada pengujian yang membuktikannya.

## Lingkup dan desain

- Ikuti urutan dan prioritas pada roadmap.
- Pertahankan batas tanggung jawab subsistem dan arah dependensi yang didokumentasikan.
- Jangan menambahkan dependency tanpa alasan teknis yang jelas.
- Perubahan Rust/C++ harus mengikuti kontrak ABI, ownership, lifetime, dan thread affinity.
- Perubahan perilaku harus disertai pengujian yang relevan.
- Dokumentasikan batasan yang masih ada; jangan menyamarkan implementasi subset sebagai dukungan penuh standar.

## Alur pull request

1. Sinkronkan branch kerja dengan branch utama terbaru.
2. Buat branch dengan nama yang menjelaskan pekerjaan.
3. Buat perubahan sekecil dan sefokus mungkin.
4. Jalankan pemeriksaan lokal sebelum mengirim pull request.
5. Jelaskan masalah, solusi, dampak, dan pengujian pada deskripsi pull request.
6. Pastikan GitHub Actions selesai dengan sukses dan tanggapi masukan review.

## Pemeriksaan Rust

Jalankan dari root repositori:

```bash
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Jika perubahan menyentuh kode native C++, jalankan konfigurasi dan build CMake yang sesuai dengan lingkungan pengembangan. Jelaskan jika pemeriksaan tertentu tidak dapat dijalankan.

## Gaya kode dan dokumentasi

- Ikuti format standar Rust dan gaya kode yang sudah digunakan.
- Gunakan nama yang jelas dan error bertipe untuk kegagalan yang dapat ditangani.
- Hindari panic pada jalur pemrosesan input eksternal.
- Perbarui README, dokumentasi arsitektur, atau roadmap jika perilaku atau status proyek berubah.
- Jangan memasukkan token, kredensial, data pribadi, atau rahasia lain ke commit maupun log.

## Pelaporan bug

Gunakan template issue bug report. Sertakan langkah reproduksi, perilaku yang diharapkan, perilaku aktual, lingkungan, dan log yang sudah disanitasi. Jangan menyertakan data sensitif.

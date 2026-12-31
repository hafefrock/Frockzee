# Arsitektur Frockzee

## Sasaran

Frockzee adalah mesin peramban mandiri. Repositori ini berfokus pada kemampuan inti untuk memuat, memproses, dan menampilkan dokumen web. Antarmuka pengguna browser berada di luar cakupan engine.

Frockzee tidak menggunakan Chromium, WebKit, atau Gecko sebagai engine rendering dasarnya.

## Pembagian komponen

### Rust — inti engine

Modul yang direncanakan:
- **platform**: abstraksi sistem operasi, waktu, berkas, dan thread.
- **net**: pemuatan resource dan kebijakan jaringan.
- **html**: tokenizer dan parser HTML.
- **dom**: struktur dokumen, node, traversal, dan event.
- **css**: tokenizer, parser, selector, cascade, dan computed style.
- **layout**: layout tree dan perhitungan geometri.
- **paint**: display list dan perintah gambar.
- **compositor**: penggabungan layer dan koordinasi frame.
- **runtime**: koordinasi dokumen, task, dan event loop.

### HTML tokenizer tahap awal

Kode tokenizer berada di `crates/engine-core/src/html/tokenizer.rs`. Tokenizer saat ini mengenali doctype, tag awal, tag akhir, atribut, komentar, dan teks. Nama tag serta atribut dinormalisasi menjadi huruf kecil.

Batasan yang diketahui:
- belum mengimplementasikan seluruh state machine HTML Living Standard;
- belum melakukan decoding character reference/entity;
- penanganan malformed markup masih dasar;
- belum ada tree builder atau DOM.

Jangan menganggapnya siap untuk memproses semua halaman web.

### C++ — host JavaScript native

C++ menjadi lapisan integrasi untuk V8. Lapisan ini kelak mengelola siklus hidup isolate/context dan binding native. Antarmuka lintas bahasa harus kecil dan terdokumentasi.

### V8 — JavaScript

V8 mengeksekusi JavaScript, tetapi bukan implementasi DOM atau Web API. Frockzee tetap perlu menyediakan binding seperti window, document, event, timer, dan API web lain sesuai tahap kompatibilitas.

## Alur dokumen yang dituju

1. Memuat resource melalui subsistem jaringan.
2. Mem-parsing HTML menjadi token dan struktur DOM.
3. Mem-parsing CSS dan menghitung cascade/style.
4. Membentuk layout tree dan menghitung geometri.
5. Menghasilkan display list.
6. Melakukan compositing dan menyerahkan frame ke backend grafis.
7. Menjalankan JavaScript melalui V8 dan menghubungkannya ke DOM.

## Aturan interoperabilitas

- Rust memiliki kepemilikan utama atas state engine.
- Jangan berbagi pointer mentah lintas bahasa tanpa kontrak lifetime yang jelas.
- Gunakan handle bertipe atau C ABI untuk batas native yang stabil.
- Tetapkan aturan thread dan sinkronisasi sebelum binding V8 ditambahkan.
- Semua error lintas batas harus memiliki representasi eksplisit.

## Status saat ini

Tersedia: workspace Cargo, crate inti, tokenizer HTML tahap awal dengan unit test, executable identitas engine, target library C++ berupa stub, serta dokumentasi.

Belum tersedia: parser HTML/tree builder, DOM, integrasi V8, parser CSS, layout, rendering, jaringan, Web API, dan pengujian kompatibilitas web.

# Arsitektur Frockzee

## Sasaran

Frockzee adalah mesin peramban mandiri. Repositori ini berfokus pada kemampuan inti untuk memuat, memproses, dan menampilkan dokumen web. Antarmuka pengguna browser berada di luar cakupan engine.

Frockzee tidak menggunakan Chromium, WebKit, atau Gecko sebagai engine rendering dasarnya.

## Pembagian komponen

### Rust — inti engine

Modul yang direncanakan:
- **platform**: abstraksi sistem operasi, waktu, berkas, dan thread.
- **net**: pemuatan resource dan kebijakan jaringan.
- **html**: tokenizer dan tree builder HTML.
- **dom**: struktur dokumen, node, traversal, mutasi, dan event.
- **css**: tokenizer, parser, selector, cascade, dan computed style.
- **layout**: layout tree dan perhitungan geometri.
- **paint**: display list dan perintah gambar.
- **compositor**: penggabungan layer dan koordinasi frame.
- **runtime**: koordinasi dokumen, task, dan event loop.

### HTML tokenizer tahap awal

Kode tokenizer berada di `crates/engine-core/src/html/tokenizer.rs`. Tokenizer mengenali doctype, tag awal, tag akhir, atribut, komentar, dan teks. Nama tag serta atribut dinormalisasi menjadi huruf kecil.

### HTML tree builder dan DOM tahap awal

Tree builder berada di `crates/engine-core/src/html/tree_builder.rs`, sedangkan model node berada di `crates/engine-core/src/dom.rs`.

Model DOM menggunakan arena: setiap node memiliki `NodeId`, sehingga relasi antar-node tidak bergantung pada pointer mentah. Atribut elemen disimpan sebagai peta nama-nilai.

API DOM yang tersedia saat ini:
- membuat elemen, node teks, dan komentar;
- menambahkan node dan memindahkan node dari parent sebelumnya;
- melepas child tanpa menghapus node dari arena;
- membaca, menetapkan, dan menghapus atribut;
- mengambil gabungan teks dari node dan turunannya;
- membaca parent, children, child pertama, dan child terakhir;
- mencari elemen berdasarkan nama tag atau atribut `id` dalam subtree dengan traversal depth-first preorder;
- memeriksa batas hierarki agar node tidak menjadi turunannya sendiri.

Cakupan parser awal:
- node Document, Doctype, Element, Text, dan Comment;
- penyusunan elemen bertingkat melalui stack elemen terbuka;
- penanganan daftar elemen void umum;
- penggabungan token teks berurutan pada parent yang sama.

Batasan yang diketahui:
- belum menerapkan aturan insertion mode dan foster parenting HTML Living Standard;
- belum ada implied end tags atau pemulihan markup rusak yang lengkap;
- belum ada template contents, namespace SVG/MathML, atau decoding character reference;
- traversal menggunakan pencarian depth-first berbasis stack; iterator DOM yang mempertahankan state dan live collection belum tersedia;
- belum ada event DOM atau binding JavaScript.

Karena itu, hasil tree builder belum dapat dianggap setara dengan parser HTML browser modern.

### CSS tokenizer tahap awal

Tokenizer CSS berada di `crates/engine-core/src/css/tokenizer.rs`. Implementasi awal mengenali whitespace, identifier, function, at-keyword, hash, string, number, percentage, dimension, tanda baca umum, dan delimiter. Komentar CSS dihapus saat tokenisasi. Tokenizer memiliki unit test untuk aturan dasar, fungsi, nilai numerik, komentar, Unicode, dan custom property.

Batasan yang diketahui:
- belum menerapkan seluruh algoritma CSS Syntax Level 3;
- escape sequence identifier dan decoding escape string belum lengkap;
- URL token, bad-string/bad-url, CDO/CDC, dan pemulihan input rusak belum ditangani sesuai standar;
- belum ada parser CSS, selector, cascade, atau computed style.

### C++ — host JavaScript native

C++ menjadi lapisan integrasi untuk V8. Lapisan ini kelak mengelola siklus hidup isolate/context dan binding native. Antarmuka lintas bahasa harus kecil dan terdokumentasi.

### V8 — JavaScript

V8 mengeksekusi JavaScript, tetapi bukan implementasi DOM atau Web API. Frockzee tetap perlu menyediakan binding seperti window, document, event, timer, dan API web lain sesuai tahap kompatibilitas.

## Alur dokumen yang dituju

1. Memuat resource melalui subsistem jaringan.
2. Mem-parsing HTML menjadi token, lalu membangun struktur DOM.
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

Tersedia: workspace Cargo, crate inti, tokenizer HTML tahap awal dengan unit test, tree builder HTML sederhana, model DOM berbasis arena dengan API mutasi dasar dan unit test, executable identitas engine, target library C++ berupa stub, serta dokumentasi.

Belum tersedia: parser HTML yang sesuai standar, traversal DOM lengkap, event DOM, integrasi V8, parser CSS, layout, rendering, jaringan, Web API, dan pengujian kompatibilitas web.

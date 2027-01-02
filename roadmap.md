# Roadmap Frockzee

Roadmap ini menggambarkan urutan pengembangan mesin peramban Frockzee. Status saat ini: parser HTML dan CSS, DOM, computed style, block layout, pemuat HTTP(S), keluaran SVG, dan backend `wgpu` tahap awal.

Fokus saat ini adalah inti engine yang tidak terikat platform. Pembagian bahasa dijelaskan di [docs/languages.md](docs/languages.md).

## Tahap 0 — Fondasi repositori

- [x] Menetapkan nama proyek Frockzee.
- [x] Menyiapkan workspace Rust.
- [x] Menyiapkan direktori host native C++.
- [x] Menulis dokumen arsitektur awal.
- [x] Menyiapkan CI untuk pemeriksaan dan pengujian Rust.
- [x] Menetapkan kebijakan versi, kontribusi, dan pelaporan bug (tersedia di VERSIONING.md, CONTRIBUTING.md, dan template issue bug report).
- [x] Menambahkan `.gitignore` dan meng-commit `Cargo.lock` agar build dapat diulang.
- [x] Menetapkan versi Rust minimum (`rust-version`).

## Tahap 1 — Kontrak arsitektur

- [x] Menetapkan batas modul dan tanggung jawab subsistem (kontrak arsitektur didokumentasikan; implementasi modul tetap bertahap).
- [x] Menetapkan model proses dan thread (model proses embed dan kepemilikan thread MVP didokumentasikan; implementasi concurrency tetap bertahap).
- [x] Menetapkan kontrak Rust/C++ dan aturan kepemilikan memori (kontrak ABI dan ownership didokumentasikan; implementasi FFI belum dimulai).
- [x] Menetapkan sistem error, logging, dan tracing (kontrak error bertipe, logging terstruktur, tracing lintas subsistem, dan batas privasi didokumentasikan; implementasi belum dimulai).
- [x] Menyusun threat model dan batas keamanan (aset, batas kepercayaan, ancaman, mitigasi, dan batas keamanan MVP didokumentasikan; mitigasi belum diimplementasikan).
- [x] Menetapkan pembagian bahasa dan aturan penambahannya.

## Tahap 2 — Fondasi dokumen

- [x] Membuat pemuat resource dasar (abstraksi request/response dan pemuat `data:` dengan batas ukuran; berkas lokal belum masuk kontrak ini).
- [x] Memuat halaman lewat HTTP/HTTPS dengan batas ukuran, waktu tunggu, dan redirect.
- [x] Memuat stylesheet eksternal (`<link>`) dan URL relatif.
- [ ] Mendukung charset selain UTF-8, `<base>`, `media`, dan `@import`.
- [x] Membuat tokenizer HTML tahap awal (belum sesuai seluruh HTML Living Standard).
- [x] Membuat tree builder HTML tahap awal.
- [x] Membuat model DOM berbasis arena node.
- [x] Menambahkan relasi parent/children dan penyimpanan atribut.
- [x] Menambahkan pembuatan node, append, pemindahan node, dan remove.
- [x] Menambahkan API atribut dan pengambilan text content.
- [x] Menambahkan API traversal parent/children, first/last child, serta pencarian elemen berdasarkan tag dan id.
- [x] Menambahkan decoding character reference/entity (bernama dan numerik; parse error belum dilaporkan).
- [x] Membuat tokenizer CSS tahap awal (cakupan subset, belum seluruh CSS Syntax Level 3).
- [x] Membuat parser CSS tahap awal untuk qualified rules, declarations, dan at-rules umum.
- [x] Membuat parser selector CSS tahap awal (tipe, universal, ID, class, atribut presence/equality, descendant, dan child).
- [x] Membuat pencocok selector CSS terhadap DOM untuk subset yang didukung.
- [x] Membuat cascade CSS dasar: selector yang cocok, specificity, `!important`, dan urutan sumber.
- [x] Membuat inheritance, validasi nilai, dan computed style untuk subset properti longhand.
- [x] Menambahkan shorthand (`margin`, `padding`).
- [x] Memproses elemen `<style>` dan atribut `style`.
- [x] Menambahkan warna dari shorthand `background`, `rgba()`, lebih banyak nama warna, serta gaya bawaan tautan, daftar, dan judul.
- [ ] Menambahkan `max-width`, `@media`, dan penanda daftar.

Peningkatan berikut berjalan bertahap dan tidak menghalangi Tahap 3:

- [ ] Meningkatkan tree builder menuju aturan HTML Living Standard.
- [ ] Memperluas properti, satuan, dan nilai warna sesuai spesifikasi.
- [ ] Menambahkan pengujian berbasis corpus standar HTML dan CSS (alat bantu boleh memakai Python).

## Tahap 3 — Layout (keluaran teks)

Hasil layout diuji sebagai teks di CI, tanpa layar.

- [x] Membuat layout tree dari DOM dan computed style (lewati `display: none`).
- [x] Mengimplementasikan block layout dan box model dasar.
- [x] Menambahkan border per sisi beserta shorthand-nya (semua gaya digambar solid).
- [x] Menambahkan perintah CLI yang mencetak pohon kotak dari berkas HTML.
- [x] Mengimplementasikan inline layout dan pemenggalan baris (margin dan padding inline belum diperhitungkan).
- [x] Membawa gaya teks inline (ukuran, tebal, miring, warna, latar) ke layout dan gambar.
- [x] Menambahkan `text-align` (left, center, right).
- [x] Menambahkan margin collapsing antar-saudara.
- [ ] Menambahkan margin collapsing parent-anak dan `inline-block`.

## Tahap 4 — Rendering

- [x] Membuat display list yang netral terhadap platform.
- [x] Menambahkan keluaran SVG untuk melihat hasil render.
- [x] Menambahkan backend `wgpu` tanpa jendela dengan WGSL dan keluaran PNG (persegi panjang saja).
- [x] Menambahkan job CI untuk `crates/render-wgpu`.
- [ ] Meng-commit lockfile `crates/render-wgpu`.
- [ ] Menggambar teks di backend `wgpu`.
- [x] Mengukur lebar teks dengan metrik Liberation Sans bawaan (ASCII, tegak dan tebal).
- [ ] Memuat berkas font, kerning, dan shaping teks non-Latin.
- [ ] Mengevaluasi kebutuhan Skia (C++) untuk teks dan gambar 2D.
- [ ] Menambahkan compositing dan invalidasi frame.

## Tahap 5 — JavaScript dan Web API

Dimulai setelah halaman statis sederhana dapat dirender.

- [ ] Menentukan versi dan metode build V8.
- [ ] Mengintegrasikan V8 ke host C++.
- [ ] Menetapkan siklus hidup isolate dan context.
- [ ] Membuat binding JavaScript ke DOM.
- [ ] Mengimplementasikan event loop dan task queue.
- [ ] Menambahkan Web API secara bertahap.

## Tahap 6 — Keamanan dan kompatibilitas

- [ ] Menerapkan origin dan kebijakan keamanan dokumen.
- [ ] Menetapkan batas akses jaringan dan resource.
- [ ] Menguji kompatibilitas HTML, CSS, dan JavaScript.
- [ ] Menambahkan penanganan crash dan diagnostik.

## Tahap 7 — Kesiapan engine

- [ ] Menetapkan API embedding publik.
- [ ] Menyediakan contoh aplikasi host minimal.
- [ ] Menyiapkan pengujian performa dan regresi.
- [ ] Mendokumentasikan fitur yang didukung dan batasannya.
- [ ] Menyiapkan rilis awal engine.

## Prinsip prioritas

1. Kebenaran dan keamanan sebelum optimasi.
2. Implementasi bertahap dengan tes untuk setiap subsistem.
3. Interoperabilitas antarbahasa harus eksplisit.
4. V8 digunakan sebagai engine JavaScript eksternal; Frockzee membangun host dan Web API-nya.
5. Jangan menyatakan dukungan standar web sebelum ada pengujian yang membuktikannya.

# Arsitektur Frockzee

## Sasaran

Frockzee adalah mesin peramban mandiri. Repositori ini berfokus pada kemampuan inti untuk memuat, memproses, dan menampilkan dokumen web. Antarmuka pengguna browser berada di luar cakupan engine.

Frockzee tidak menggunakan Chromium, WebKit, atau Gecko sebagai engine rendering dasarnya.

## Batas modul dan tanggung jawab subsistem

Batas berikut menjadi kontrak arsitektur awal. Daftar ini menetapkan kepemilikan tanggung jawab, bukan berarti semua modul sudah diimplementasikan.

| Modul | Tanggung jawab | Tidak bertanggung jawab atas |
|---|---|---|
| `platform` | Abstraksi OS: berkas, waktu, thread, dan kemampuan platform | Kebijakan web atau parsing dokumen |
| `net` | Mengambil resource, mengelola respons, dan menerapkan kebijakan jaringan | DOM, CSS, layout, dan eksekusi JavaScript |
| `html` | Tokenisasi HTML dan algoritma tree builder | Kepemilikan model node DOM |
| `dom` | Node, relasi pohon, atribut, mutasi, traversal, dan event DOM | Parsing sintaks HTML/CSS dan layout |
| `css` | Tokenisasi, parsing, selector, cascade, inheritance, dan nilai style | Menggambar piksel atau mengambil resource jaringan |
| `layout` | Mengubah DOM dan style menjadi geometri/layout tree | Parsing HTML/CSS dan backend grafis |
| `paint` | Mengubah hasil layout menjadi display list/perintah gambar | Mengatur DOM atau menjalankan JavaScript |
| `compositor` | Menggabungkan layer/frame dan mengatur invalidasi tampilan | Menentukan semantik HTML/CSS |
| `runtime` | Mengorkestrasi siklus hidup dokumen, task, dan event loop | Mengambil alih kepemilikan internal subsistem |
| `native/v8-host` | Host V8, lifecycle isolate/context, dan adapter binding native | Menjadi pemilik utama DOM atau state engine |

### Arah dependensi

Arah dependensi yang diizinkan:

1. `html` boleh menggunakan API `dom` untuk membangun dokumen; `dom` tidak boleh bergantung pada parser `html`.
2. `css` boleh membaca DOM melalui API publik `dom`; DOM tidak boleh bergantung pada CSS.
3. `layout` membaca DOM dan hasil style; DOM dan CSS tidak boleh bergantung pada layout.
4. `paint` mengonsumsi hasil layout; layout tidak boleh bergantung pada backend paint.
5. `compositor` mengonsumsi display list/layer dari tahap paint.
6. `runtime` mengoordinasikan subsistem melalui API yang ditetapkan, bukan mengakses detail internalnya.
7. `net` dan `platform` menyediakan layanan dasar melalui interface yang sempit; keduanya tidak mengimpor modul tingkat dokumen.
8. Integrasi V8 berkomunikasi dengan Rust melalui boundary C ABI/handle yang eksplisit. V8 tidak menyimpan pointer Rust tanpa aturan lifetime yang terdokumentasi.

### Struktur modul Rust yang dituju

Semua modul inti tetap berada di workspace Rust. Untuk tahap awal, modul dapat berada dalam crate `frockzee-engine-core`; pemisahan menjadi beberapa crate hanya dilakukan jika batas API dan kebutuhan build sudah jelas.

```text
crates/engine-core/src/
├── platform/
├── net/
├── html/
├── dom/
├── css/
├── layout/
├── paint/
├── compositor/
└── runtime/
native/
└── v8-host/
```

Direktori `dom.rs` yang ada saat ini boleh dipertahankan sebagai modul file Rust; pemindahan ke `dom/mod.rs` tidak menjadi syarat tahap ini.

### Aturan batas modul

- Modul hanya mengekspos API publik yang memang dibutuhkan subsistem lain.
- Hindari circular dependency; bila dua subsistem membutuhkan kontrak bersama, letakkan tipe/interface netral pada lapisan yang lebih rendah.
- Jangan berbagi mutable global state antar-modul.
- Kepemilikan data harus jelas; gunakan handle/ID bertipe bila referensi lintas subsistem diperlukan.
- Perubahan kontrak publik harus disertai tes dan pembaruan dokumentasi.
- Struktur ini adalah target arsitektur; status implementasi setiap modul tetap dicatat terpisah.

## Model proses dan thread

### Model proses

Frockzee dikembangkan sebagai engine yang ditanamkan (*embeddable engine*), bukan aplikasi browser lengkap. Karena itu, Frockzee tidak membuat atau mengelola proses UI/browser milik aplikasi host.

Keputusan arsitektur untuk MVP:

- Engine berjalan di dalam proses aplikasi host yang memuatnya.
- Semua dokumen yang dikelola satu instance engine berada dalam proses tersebut pada tahap awal.
- Batas proses dan sandbox OS untuk konten web belum disediakan oleh MVP; aplikasi host bertanggung jawab atas isolasi proses sampai arsitektur multi-proses dirancang dan diimplementasikan.
- API embedding nantinya harus memungkinkan host menjalankan instance engine di proses terpisah tanpa mengubah kontrak internal DOM atau layout.

Arah pengembangan setelah MVP adalah mendukung pemisahan proses renderer dan proses layanan yang diperlukan. Ini merupakan target masa depan, bukan klaim bahwa isolasi situs atau sandbox sudah tersedia.

### Model thread MVP

MVP menggunakan model *single-owner* untuk state dokumen agar mutasi DOM dan urutan eksekusi tetap deterministik. Thread yang direncanakan:

| Thread | Tanggung jawab | Aturan akses |
|---|---|---|
| Host/caller thread | Memanggil API embedding dan menerima hasil/asinkron callback sesuai kontrak | Tidak boleh mengakses struktur internal DOM secara langsung |
| Document thread | Memiliki DOM, menjalankan parsing lanjutan, style, layout, dan task JavaScript dokumen | Satu pemilik untuk state dokumen; mutasi DOM dilakukan di thread ini |
| Network I/O thread | Menjalankan operasi jaringan dan membaca resource secara asinkron | Mengirim hasil melalui message queue; tidak memutasi DOM |
| Compositor thread (tahap rendering) | Menyusun dan mengirim frame berdasarkan data tampilan yang sudah dipublikasikan | Tidak membaca atau mengubah DOM; mengonsumsi snapshot/display list yang aman |
| Worker threads (bila diperlukan) | Pekerjaan CPU yang dapat diparalelkan dan tidak memiliki state DOM utama | Input/output eksplisit; tidak memegang referensi mutable ke DOM |

Pada tahap paling awal, implementasi boleh menjalankan pekerjaan document thread pada thread pemanggil selama API belum asinkron. Ketika thread khusus diperkenalkan, perubahan itu harus mempertahankan aturan kepemilikan dokumen di atas.

### Aturan sinkronisasi dan lifecycle

- DOM dan state dokumen hanya boleh dimutasi oleh document thread.
- Komunikasi antar-thread menggunakan message passing/queue dengan tipe pesan yang jelas; hindari berbagi mutable state.
- Queue yang menerima data dari jaringan atau worker harus memiliki batas kapasitas atau kebijakan backpressure agar produsen tidak dapat membanjiri document thread.
- Data yang dikirim ke compositor harus berupa snapshot atau display list immutable dengan masa hidup yang jelas.
- Callback ke host tidak boleh dijalankan sambil memegang lock internal engine.
- Shutdown harus menghentikan penerimaan task baru, membatalkan atau menyelesaikan pekerjaan asinkron sesuai kebijakan, lalu menutup thread dan resource secara terurut.
- Thread affinity V8 akan ditetapkan pada dokumen kontrak Rust/C++; rancangan awal menempatkan isolate/context dokumen pada document thread.
- Worker JavaScript, bila kelak didukung, memiliki execution context/isolate sendiri dan tidak berbagi DOM mutable secara langsung.

Model ini adalah kontrak desain MVP. Implementasi thread, queue, compositor, dan isolasi proses akan dibuat pada tahap terkait dan harus memiliki tes concurrency/lifecycle sebelum dinyatakan tersedia.

## Kontrak Rust/C++ dan kepemilikan memori

Bagian ini menetapkan aturan boundary native untuk integrasi Rust dengan host C++/V8. Kontrak ini bersifat rancangan; header saat ini masih berupa stub dan belum mengimplementasikan API di bawah.

### Prinsip ABI

- Boundary lintas bahasa menggunakan C ABI (`extern "C"`) dengan tipe data yang representasinya stabil.
- Jangan mengekspos tipe Rust seperti `String`, `Vec<T>`, trait object, enum Rust tanpa representasi ABI, atau reference Rust secara langsung ke C++.
- Jangan mengekspos class C++ atau template C++ ke Rust.
- Gunakan tipe primitif berukuran tetap, pointer opaque, dan pasangan pointer + panjang untuk buffer.
- Semua fungsi publik memiliki kontrak nullability, ownership, lifetime, thread affinity, dan error yang terdokumentasi.
- Perubahan ABI harus disengaja dan diberi versi sebelum API embedding publik dirilis.

### Handle dan ownership

- Objek engine yang dibuat Rust dimiliki Rust. C++ hanya menyimpan opaque handle dan tidak boleh membebaskan memori internal Rust secara langsung.
- Setiap fungsi pembuatan objek harus memiliki fungsi penghancur pasangan yang dipanggil tepat satu kali oleh pemilik handle.
- Handle yang sudah dihancurkan tidak boleh digunakan kembali; implementasi harus memvalidasi handle dan mengembalikan error bila tidak valid.
- Pointer/buffer yang dipinjam dari Rust hanya valid selama durasi pemanggilan fungsi, kecuali API secara eksplisit menyatakan lifetime lain.
- Jika data perlu bertahan setelah pemanggilan, penerima harus menyalin data atau menggunakan API ownership-transfer yang dirancang khusus.
- Memori yang dialokasikan oleh satu sisi harus dibebaskan oleh sisi yang sama melalui fungsi pelepas yang disediakan sisi tersebut.
- Jangan menyimpan pointer ke stack, slice sementara, atau buffer pinjaman setelah fungsi kembali.

### Thread dan lifecycle

- Setiap handle dokumen/JavaScript memiliki thread pemilik yang ditetapkan saat dibuat.
- Fungsi yang mengakses state dokumen atau V8 harus dipanggil pada thread pemilik; pemanggilan dari thread lain harus ditolak atau dikirim melalui task queue.
- Fungsi destroy harus mengikuti urutan shutdown yang ditentukan dan tidak boleh berjalan bersamaan dengan operasi lain pada handle yang sama.
- C++ tidak boleh mengakses DOM melalui pointer internal; akses dilakukan melalui fungsi API yang tervalidasi.
- Callback lintas boundary harus memiliki aturan thread, lifetime user-data, dan mekanisme unregister yang jelas.

### Data, string, dan error

- String lintas boundary direpresentasikan sebagai pointer byte UTF-8 dan panjang eksplisit; terminasi NUL tidak diasumsikan kecuali dinyatakan oleh fungsi.
- Buffer keluaran harus menggunakan pola caller-provided buffer atau pasangan API allocate/release yang jelas.
- Error dikembalikan sebagai kode integer/enum C yang stabil; jangan melempar exception C++ melewati boundary atau membiarkan panic Rust melewatinya.
- Fungsi Rust yang dapat panic harus menangkap panic pada boundary (misalnya dengan `catch_unwind`) dan mengubahnya menjadi kode error; build produksi tidak boleh mengandalkan unwind lintas FFI.
- Pesan error rinci disediakan melalui API terpisah dengan aturan ownership yang eksplisit; kode error tetap menjadi sumber keputusan program.

### Bentuk API konseptual

Nama dan signature berikut hanya ilustrasi kontrak, bukan deklarasi API yang sudah tersedia:

```c
typedef struct FzEngine FzEngine;
typedef struct FzDocument FzDocument;

typedef int32_t FzStatus;

FzStatus fz_engine_create(FzEngine** out_engine);
void fz_engine_destroy(FzEngine* engine);

FzStatus fz_document_create(
    FzEngine* engine,
    const uint8_t* html_utf8,
    size_t html_length,
    FzDocument** out_document
);
void fz_document_destroy(FzDocument* document);
```

Handle bersifat opaque. Fungsi create mengisi output handle hanya jika berhasil; destroy menerima handle yang valid dan dipanggil oleh pemiliknya. Definisi status, validasi handle, serta dukungan concurrency akan ditetapkan saat implementasi FFI dimulai.

### Batas yang belum diimplementasikan

Saat ini `native/v8-host/include/frockzee/v8_host.h` hanya mendeklarasikan fungsi pemeriksaan stub dan implementasi C++ selalu mengembalikan nilai tidak tersedia. Belum ada binding Rust/C++, opaque engine/document handle, transfer buffer, atau lifecycle V8. Dokumen ini menetapkan aturan untuk implementasi mendatang, bukan menyatakan integrasi native sudah berfungsi.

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

Tokenizer CSS berada di `crates/engine-core/src/css/tokenizer.rs`. Implementasi awal mengenali whitespace, identifier, function, at-keyword, hash, string, number, percentage, dimension, tanda baca umum, dan delimiter. Komentar CSS dihapus saat tokenisasi.

Batasan tokenizer:
- belum menerapkan seluruh algoritma CSS Syntax Level 3;
- escape sequence identifier dan decoding escape string belum lengkap;
- URL token, bad-string/bad-url, CDO/CDC, dan pemulihan input rusak belum ditangani sesuai standar.

### CSS parser tahap awal

Parser CSS berada di `crates/engine-core/src/css/parser.rs` dan tersedia melalui modul `css::parser`. API utama `parse_stylesheet(&str)` menghasilkan `Stylesheet` yang berisi:
- qualified rules dengan prelude selector mentah dan daftar deklarasi;
- deklarasi dengan nama properti dan nilai berupa urutan token;
- at-rules dengan nama, prelude, serta isi blok mentah opsional.

Parser mempertahankan token selector dan nilai agar tahap selector parsing serta validasi nilai dapat dikembangkan terpisah. Pemulihan error deklarasi dasar tersedia agar deklarasi rusak tidak selalu menghentikan deklarasi berikutnya.

Batasan parser:
- belum mem-parsing selector menjadi AST selector;
- belum mengevaluasi nilai properti atau memeriksa validitas berdasarkan spesifikasi CSS;
- isi blok at-rule masih dipertahankan sebagai token mentah, belum diparsing menjadi nested rule;
- belum menangani seluruh aturan error recovery CSS Syntax dan CSSOM;
- belum ada inheritance, computed style final, atau layout. Cascade dasar sudah tersedia pada modul `css::cascade`.

Implementasi ini merupakan parser subset awal, bukan parser CSS yang sepenuhnya sesuai standar.

### CSS selector engine tahap awal

Parser dan matcher selector berada di `crates/engine-core/src/css/selector.rs` dan diekspor melalui `css::selector`.

API yang tersedia:
- `parse_selector_list(&str)` untuk membangun AST selector;
- `matches_selector(...)` untuk mencocokkan satu selector kompleks terhadap elemen;
- `matches_selector_list(...)` untuk mencocokkan daftar selector.

Subset yang didukung meliputi selector tipe dan universal, ID, class, atribut presence dan equality, serta combinator descendant dan child. Pencocokan dilakukan dari compound selector paling kanan menuju ancestor.

Batasan:
- belum mendukung pseudo-class/pseudo-element, sibling combinator, namespace, selector escape, maupun operator atribut selain equality;
- specificity dihitung pada modul cascade dasar, tetapi belum mencakup seluruh aturan specificity CSS;
- integrasi masih terbatas pada fungsi cascade dasar, belum menjadi style engine lengkap dengan inheritance dan computed-value processing.

Implementasi ini adalah subset awal dan bukan dukungan penuh CSS Selectors.

### CSS cascade tahap awal

Cascade dasar berada di `crates/engine-core/src/css/cascade.rs` dan tersedia melalui `css::cascade`.

API utama `compute_style(document, element, stylesheets)` menggabungkan deklarasi dari qualified rule yang selector-nya cocok dengan elemen. Implementasi saat ini:
- menghitung specificity dalam urutan ID, class/atribut, dan tipe;
- memilih specificity tertinggi dari selector yang cocok dalam satu selector list;
- memprioritaskan deklarasi `!important` di atas deklarasi normal;
- memakai urutan deklarasi dan urutan stylesheet sebagai pemutus seri;
- menyimpan nilai pemenang sebagai token CSS melalui `ComputedStyle`.

Batasan:
- hanya menangani stylesheet author yang diberikan secara eksplisit;
- belum menangani origin cascade lengkap, inline style, layer, scope, inheritance, initial/inherit/unset, atau computed-value processing;
- nilai properti belum divalidasi dan masih berupa token, sehingga hasilnya belum merupakan computed style final;
- rule at-rule belum diproses sebagai stylesheet aktif.

Ini adalah cascade awal untuk subset selector dan parser yang tersedia, bukan implementasi penuh algoritma cascade CSS.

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

Tersedia: workspace Cargo, crate inti, tokenizer HTML tahap awal dengan unit test, tree builder HTML sederhana, model DOM berbasis arena dengan API mutasi dan traversal dasar, tokenizer CSS tahap awal, parser CSS subset awal, selector parser dan matcher tahap awal, cascade CSS dasar, executable identitas engine, target library C++ berupa stub, serta dokumentasi.

Tersedia: pemuat resource dasar untuk URL `data:` melalui modul `net`; transport HTTP(S) dan akses berkas lokal belum tersedia.

Belum tersedia: parser HTML yang sesuai standar, pemuat resource/jaringan HTTP(S), inheritance dan computed style CSS final, event DOM, integrasi V8, layout, rendering, Web API, serta pengujian kompatibilitas web.

## Sistem error, logging, dan tracing

Bagian ini menetapkan kontrak diagnostik engine. Kontrak ini menjadi pedoman implementasi; sistem logging dan tracing belum dianggap tersedia hanya karena aturan ini sudah didokumentasikan.

### Sistem error

- Kode inti menggunakan error bertipe (*typed errors*) pada batas subsistem. Error harus menyampaikan kategori kegagalan yang dapat ditangani pemanggil, bukan hanya teks pesan.
- Setiap subsistem memiliki tipe error yang sesuai dengan domainnya, misalnya parsing HTML, parsing CSS, DOM, jaringan, runtime, dan platform. Tipe dapat digabungkan pada batas orkestrasi tanpa menghilangkan sumber/kategori asal.
- Pesan error ditujukan untuk diagnosis manusia. Program harus mengambil keputusan berdasarkan varian/kode error yang stabil, bukan mencocokkan teks pesan.
- Bedakan input tidak valid, kegagalan resource/lingkungan, pelanggaran kontrak internal, pembatalan, dan kegagalan fatal. Jangan mengubah input web yang rusak menjadi panic.
- Kesalahan parsing yang dapat dipulihkan harus dicatat sebagai diagnostic atau parse error dan proses dilanjutkan sesuai aturan parser. Hanya kegagalan yang membuat subsistem tidak dapat melanjutkan dengan aman yang boleh menggagalkan operasi.
- Hindari `unwrap()` atau `expect()` pada jalur yang memproses input web, resource eksternal, atau data lintas FFI. Panic bukan mekanisme normal untuk melaporkan error.
- `anyhow` atau error dinamis sejenis, bila kelak digunakan, hanya untuk batas aplikasi/orchestrator yang membutuhkan konteks; API internal dan API publik tetap menggunakan error bertipe.
- Error lintas C ABI dipetakan ke kode status integer yang stabil. Pesan rinci diambil melalui API terpisah dengan ownership dan lifetime yang eksplisit. Panic Rust harus ditangkap di boundary FFI dan tidak boleh melintasi ABI.

### Logging

- Logging menggunakan event terstruktur dengan target subsistem dan level yang konsisten: `error`, `warn`, `info`, `debug`, dan `trace`.
- Library engine tidak mengambil alih konfigurasi global logger atau menentukan output wajib. Aplikasi host menjadi pihak yang menginisialisasi subscriber/lapisan output dan memilih format serta tujuan log.
- Engine menyediakan event diagnostik melalui facade yang dapat digunakan host; implementasi awal diarahkan memakai ekosistem crate `tracing`.
- Pesan log harus ringkas, memiliki konteks yang berguna (misalnya subsistem, operasi, dan kode error), serta tidak menjadikan teks pesan sebagai kontrak API.
- Jangan mencatat isi halaman, kredensial, cookie, token, header sensitif, atau data pribadi secara default. Data eksternal hanya boleh dicatat jika aman, diperlukan, dan telah disanitasi.
- Kegagalan yang sudah dikembalikan sebagai error tidak boleh otomatis menghasilkan log berulang pada setiap lapisan. Lapisan yang menangani atau mengakhiri operasi bertanggung jawab mencatatnya pada level yang tepat.

### Tracing

- Tracing digunakan untuk mengikuti satu operasi lintas subsistem, seperti pemuatan dokumen, parsing, penghitungan style, layout, dan rendering.
- Span harus memiliki nama operasi dan field terstruktur yang stabil serta seperlunya; gunakan ID korelasi dokumen/permintaan jika tersedia.
- Instrumentasi harus memperhatikan biaya: hindari membangun string atau menghitung field mahal ketika level tracing tidak aktif.
- Span tidak boleh menyimpan referensi ke data DOM mutable melintasi thread atau memperpanjang lifetime resource tanpa alasan.
- Operasi lintas thread harus meneruskan ID korelasi atau metadata yang aman secara eksplisit; jangan mengandalkan thread-local context untuk komunikasi antar-thread.
- Host mengendalikan aktivasi filter, sampling, subscriber, dan ekspor trace. Engine tidak mengirim telemetry ke layanan eksternal secara otomatis.

### Kebijakan implementasi

- Saat implementasi dimulai, gunakan `tracing` untuk instrumentasi dan biarkan host memasang `tracing-subscriber` atau lapisan kompatibel sesuai kebutuhan aplikasi.
- Tipe error tetap berada di subsistem pemiliknya; tambahkan konversi hanya pada batas yang memang menggabungkan subsistem.
- Tetapkan kode status C ABI dan pemetaan error saat API FFI nyata dirancang, bukan dengan mengekspos representasi internal Rust.
- Setiap penambahan error/log/trace penting harus disertai tes untuk klasifikasi error dan memastikan data sensitif tidak bocor.
- Dokumentasi ini belum menambahkan dependency, logger global, subscriber, exporter, atau API diagnostik publik. Implementasi tersebut dilakukan pada tahap implementasi yang relevan.

## Threat model dan batas keamanan

Bagian ini mendefinisikan aset, batas kepercayaan, ancaman utama, dan mitigasi yang harus dipertimbangkan selama implementasi. Ini adalah analisis desain, bukan bukti bahwa mitigasi keamanan sudah tersedia.

### Tujuan keamanan

Frockzee harus dirancang untuk memproses dokumen dan resource web yang tidak tepercaya tanpa membiarkan konten tersebut mengambil alih state internal engine, aplikasi host, atau resource di luar izin yang diberikan. Sasaran utamanya:

- menjaga integritas proses host dan state engine;
- menjaga kerahasiaan data host dan data dokumen dari origin yang tidak berhak;
- menjaga ketersediaan melalui batas resource dan pembatalan pekerjaan;
- memastikan batas Rust/C++ dan akses lintas thread memiliki validasi serta ownership yang jelas;
- membuat kegagalan dapat didiagnosis tanpa membocorkan data sensitif.

### Aset yang dilindungi

- Memori dan state proses aplikasi host yang memuat Frockzee.
- DOM, style, runtime JavaScript, dan data setiap dokumen.
- Data aplikasi host, berkas lokal, kredensial, cookie, dan informasi autentikasi.
- Koneksi jaringan, respons resource, cache, serta metadata origin.
- Handle opaque, buffer, callback, dan resource yang melintasi boundary Rust/C++.
- Thread, queue, dan resource komputasi yang memengaruhi ketersediaan engine.

### Batas kepercayaan

1. **Konten web ke engine:** HTML, CSS, JavaScript, URL, header, dan respons jaringan dianggap tidak tepercaya, termasuk konten yang tampak valid.
2. **Engine ke host:** aplikasi host merupakan pemanggil API embedding. Input API host tetap harus divalidasi; engine tidak boleh mengasumsikan semua parameter valid.
3. **Rust ke C++/V8:** boundary native adalah batas sensitif. Pointer, panjang buffer, handle, callback, lifetime, dan thread affinity harus diverifikasi.
4. **Antar-origin:** dokumen dari origin berbeda tidak boleh memperoleh akses silang hanya karena berada dalam proses atau instance engine yang sama.
5. **Antar-thread:** pesan lintas thread harus membawa data yang dimiliki dengan jelas; DOM mutable tidak boleh dibagikan bebas.
6. **Engine ke OS/jaringan:** akses berkas, jaringan, dan resource platform harus melewati kebijakan eksplisit, bukan akses tanpa batas.

### Ancaman dan mitigasi yang direncanakan

| Ancaman | Dampak potensial | Mitigasi yang harus dirancang |
|---|---|---|
| Input HTML/CSS rusak atau sangat besar | Crash, konsumsi memori/CPU berlebihan | Parser defensif, batas ukuran/kedalaman, pemulihan error, fuzzing |
| JavaScript tidak tepercaya | Akses data tanpa izin atau penggunaan resource berlebihan | Integrasi V8 yang dikonfigurasi aman, kebijakan Web API, batas waktu dan resource; isolate bukan pengganti sandbox proses |
| Akses lintas-origin | Kebocoran data antar dokumen | Model origin, same-origin policy, validasi setiap API yang membaca resource lintas-origin |
| URL atau redirect berbahaya | Akses ke jaringan/berkas yang tidak diizinkan | Validasi skema dan tujuan, kebijakan redirect, pembatasan akses jaringan dan resource lokal |
| Bug pointer atau lifetime pada FFI | Use-after-free, korupsi memori, crash | Opaque handle tervalidasi, ownership eksplisit, pasangan create/destroy, validasi null dan panjang, tidak melewatkan panic/exception |
| Race condition antar-thread | Korupsi state atau hasil tidak deterministik | Single-owner DOM, message passing, queue terbatas, lifecycle dan shutdown terurut |
| Konsumsi resource tanpa batas | Denial of service terhadap host | Batas ukuran dokumen/resource, jumlah task, waktu kerja, memori, dan kebijakan pembatalan |
| Log berisi data sensitif | Kebocoran kredensial atau isi dokumen | Redaksi, allowlist field diagnostik, tidak mencatat rahasia secara default |
| Dependency atau build yang disusupi | Kode berbahaya masuk ke engine | Dependency minimal, versi terkunci, audit dan pembaruan dependency, pemeriksaan CI |

Mitigasi pada tabel adalah persyaratan desain yang perlu diterapkan dan diuji pada tahap implementasi terkait. Tabel ini tidak menyatakan semua ancaman telah ditangani.

### Batas keamanan MVP

- MVP berjalan di dalam proses aplikasi host. Konten web yang diproses belum memiliki isolasi proses atau sandbox OS tersendiri.
- V8 isolate/context memisahkan konteks eksekusi JavaScript, tetapi tidak boleh diperlakukan sebagai batas keamanan proses yang cukup untuk melindungi host dari bug native atau eksploitasi runtime.
- Model origin, same-origin policy, CORS, CSP, cookie policy, dan izin API web belum tersedia hanya karena threat model ini ditulis.
- Pemuat resource dan kebijakan akses jaringan/berkas belum diimplementasikan.
- Batas resource, fuzzing, dan hardening parser harus ditambahkan sebelum engine digunakan untuk memproses konten tidak tepercaya dalam skenario produksi.
- Aplikasi host bertanggung jawab menentukan batas proses, izin OS, dan pembatasan lingkungan sampai isolasi tingkat engine dirancang serta diimplementasikan.

### Kriteria sebelum menyatakan aman

Fitur keamanan hanya boleh dinyatakan tersedia setelah implementasi dan pengujian yang sesuai. Minimal, perubahan terkait harus memiliki pengujian negatif untuk input tidak valid, pemeriksaan batas ukuran dan lifetime, pengujian isolasi origin jika relevan, serta pengujian lintas thread/FFI jika menyentuh boundary tersebut. Klaim keamanan harus menyebutkan cakupan dan batas yang benar-benar diuji.

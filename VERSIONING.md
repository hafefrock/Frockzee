# Kebijakan Versi Frockzee

Frockzee mengikuti Semantic Versioning (SemVer) dengan format `MAJOR.MINOR.PATCH` setelah mencapai versi 1.0.0.

## Sebelum versi 1.0.0

Selama pengembangan awal, versi menggunakan format `0.MINOR.PATCH`.

- Perubahan `PATCH` memperbaiki bug tanpa sengaja mengubah perilaku API yang sudah disepakati.
- Perubahan `MINOR` dapat menambahkan kemampuan dan boleh mengubah API karena kontrak publik belum stabil.
- Perubahan yang merusak kompatibilitas harus dijelaskan dalam catatan perubahan dan dokumentasi terkait.

## Setelah versi 1.0.0

- `MAJOR`: perubahan yang tidak kompatibel pada API atau perilaku publik.
- `MINOR`: penambahan fitur yang kompatibel.
- `PATCH`: perbaikan bug dan perubahan kompatibel.

## API dan rilis

- API internal tidak dijamin stabil.
- API embedding dan C ABI hanya dianggap stabil jika secara eksplisit dinyatakan stabil dalam dokumentasi rilis.
- Integrasi V8, format data internal, dan detail implementasi dapat berubah selama belum dinyatakan sebagai kontrak publik.
- Setiap rilis harus mencatat perubahan penting, batas kompatibilitas, dan perubahan yang memerlukan tindakan dari pengguna.
- Tag rilis menggunakan awalan `v`, misalnya `v0.2.0`.

Versi crate mengikuti versi proyek pada workspace selama proyek masih dikelola sebagai satu unit rilis.

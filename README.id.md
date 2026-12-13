# vidi-models — rilis paket model yang dapat diverifikasi

**Bahasa:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Dasar terjemahan: disinkronkan dengan [README.md](README.md) pada 2026-12-13; versi kanonis bahasa Inggris adalah yang berlaku.

**Distribusikan bobot model secara terverifikasi.** Pekerjaan
penambangan VIDI adalah inferensi sungguhan, sehingga penambang
mengunduh paket bobot berukuran besar — dan harus dapat membuktikan
bahwa paket yang mereka unduh adalah paket yang dirilis. Repositori
ini adalah alat yang memungkinkan hal itu: ia melakukan hash pada
sebuah paket, menerbitkan digest `SHA256SUMS`, mengirimkan closure
runtime dalam potongan yang aman terhadap penghentian, dan memeriksa paket yang
diunduh terhadap **anchor yang diperoleh di luar saluran unduhan**.
Bobot **tidak pernah di-commit ke git**; bobot dikirim sebagai
artefak rilis.

---

## 1. Masalah yang dipecahkan

Paket model adalah direktori berisi tensor, sebuah manifes, dan
beberapa file sampingan — beberapa gigabyte. Dua hal dapat salah:

1. **Korupsi transportasi** — satu byte terbalik di jalur, unduhan
   terpotong, transfer yang dilanjutkan menyambung dua file berbeda.
2. **Substitusi** — server tempat Anda mengunduh disusupi dan
   menyajikan paket yang *berbeda tetapi konsisten secara internal*.

Hashing saja memperbaiki (1) tetapi tidak (2): jika file, daftar
checksum, dan tabel potongan semuanya berasal dari saluran yang
sama, sumber jahat dapat menulis ulang semuanya secara koheren.
Perbaikannya adalah nilai kedua yang independen — sebuah **anchor**
— yang Anda peroleh di tempat lain (dari rantai, penjelajah, catatan
rilis bertanda tangan, terminal operator lain). `vidi-models` menjadikan
kedua pemeriksaan sebagai satu perintah.

### Dua tingkat kepercayaan

| tingkat | apa yang dibuktikan | bagaimana |
|---|---|---|
| konsisten internal | file cocok dengan checksum yang tiba bersamanya | selalu diperiksa |
| autentik | checksum tersebut adalah yang dirilis | hanya dengan **anchor** yang cocok |

`verify`/`fetch`
**tidak pernah mengklaim keautentikan tanpa anchor**. Tanpa anchor,
keduanya tetap menjalankan setiap pemeriksaan lokal, lalu mencetak
`UNANCHORED — self-consistent only; <reason>` dan keluar dengan 0.
Bacalah baris itu.

---

## 2. Konsep

| istilah | arti |
|---|---|
| **pack** | direktori file yang akan dirilis (tensor, `manifest.json`, …) |
| **`SHA256SUMS`** | daftar checksum: satu baris `<sha256>  <path>` per file, terurut |
| **anchor** | SHA-256 dari **file** `SHA256SUMS` itu sendiri — satu-satunya nilai yang harus Anda peroleh secara out-of-band |
| **runtime closure** | subset paket yang benar-benar dibaca penambang (lihat `dist`) |
| **dist** | hasilkan distribusi closure runtime (file + tabel potongan + metadata rilis) |
| **fetch** | unduh dist dalam potongan yang dapat dilanjutkan, lalu verifikasi |
| **`models_anchor`** | bidang yang akhirnya akan dibawa oleh jawaban `status` node (direncanakan; `--node` melaporkan UNANCHORED sampai bidang itu dikirim) |

Anchor adalah string 64-hex. `anchor <dir>` mencetaknya;
`verify --anchor <hex>` dan `fetch --anchor <hex>` memeriksanya.

---

## 3. Mulai cepat

```sh
# build (see "Building" below)
cargo build --release

# hash a pack and write SHA256SUMS + manifest.json
vidi-models pack ./pack-0.6b-int8

# the value you publish out-of-band (chain record, release note, …)
vidi-models anchor ./pack-0.6b-int8          # -> 9f2c…

# verify locally (self-consistency only)
vidi-models verify ./pack-0.6b-int8
# verify against an anchor you got elsewhere
vidi-models verify ./pack-0.6b-int8 --anchor <64-hex>

# ship only the miner's runtime closure, then fetch it elsewhere:
vidi-models dist ./pack-0.6b-int8 ./dist-0.6b
vidi-models fetch dir:./dist-0.6b ./restored --anchor <64-hex>
vidi-models fetch http://example.org/dist/ ./restored --anchor <64-hex>
```

`fetch` mengonsumsi sumber **berbentuk dist** (ia memerlukan
`chunks.json` dan `release-manifest.json`, keduanya dihasilkan oleh
`dist`). Unduh ke direktori yang **baru dan kosong**: file sisa apa
pun yang tidak ada dalam `SHA256SUMS` yang masuk akan membuat
verifikasi penutup gagal sebagai `UNLISTED file`.

---

## 4. Perintah

| perintah | apa yang dilakukannya |
|---|---|
| `pack <dir>` | hash setiap file di bawah `<dir>`, tulis `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | hitung ulang setiap hash dan bandingkan; periksa digest sums terhadap anchor eksternal; keluar 1 pada kegagalan apa pun |
| `anchor <dir>` | cetak digest `SHA256SUMS` (nilai yang dicadangkan untuk anchor on-chain) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | jalankan eval runner paket pada dataset seed dan cetak tanda terima digest hasil |
| `dist <src> <out>` | rakit closure runtime `<src>` ke `<out>` dengan tabel potongan |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | unduhan berpotongan yang dapat dilanjutkan (dari `dir:` atau `http://`), lalu verifikasi penuh |

Catatan:

- `pack` melindungi `manifest.json` **wajah model** yang sudah ada
  (yang membawa `weights`/`config`/`freqs_q`/`tied`): ia membiarkan
  file itu identik byte demi byte dan mencantumkannya dalam sums.
  Pada paket file biasa, `manifest.json` adalah keluaran alat ini
  sendiri dan dikecualikan dari hashing, lalu ditulis ulang.
- `verify` menerima kedua mode baris coreutils — teks (`hash␣␣path`,
  yang ditulis `pack`) dan biner (`hash␣*path`, yang dibawa sebagian
  paket terbitan, opsional dengan awalan `\` dari build Windows).
  Byte digest-nya sama.
- `--chunk` pada `fetch` harus sama dengan `chunk_size` yang
  tercatat di `chunks.json`; ketidakcocokan ditolak sebelum transfer
  apa pun (tabel adalah otoritas).
- Dataset `eval` adalah satu seed per baris: 64 karakter hex (tidak
  peka huruf besar-kecil) atau `u64` desimal; baris kosong dan
  komentar `#` dilewati. `--config` di-hash ke dalam tanda terima
  sebagai closure jalankan-ulang; `--out` menulis tanda terima ke
  file.

---

## 5. Bagaimana `verify` memutuskan

1. Baca `SHA256SUMS`; tolak baris apa pun yang path-nya bukan path
   relatif biasa (tanpa `..`, absolut, byte kontrol, `\`, spasi, `?`
   /`#`), dan tolak baris duplikat (path berulang berarti
   penyuntingan manual atau pack ganda).
2. Bandingkan kumpulan path yang tercantum dengan file di disk —
   **file yang hilang dan file yang tidak tercantum sama-sama gagal**
   .
3. Hitung ulang SHA-256 setiap file yang tercantum dan bandingkan.
4. Periksa silang digest `SHA256SUMS` terhadap metadata otoritatif
   bila ada: `release-manifest.json` pada wajah dist, jika tidak
   `manifest.json` pada wajah file.
5. Jika anchor disediakan (`--anchor`, `VIDI_MODELS_ANCHOR`, atau
   `status.models_anchor` node), wajibkan digest sums sama dengannya
   — `ANCHOR MISMATCH` keluar 1. Jika tidak, cetak disposisi
   UNANCHORED.

Hanya langkah 5 yang mengubah "unduhan konsisten secara internal"
menjadi "ini adalah rilisnya". Segala sesuatu sebelumnya dapat
dipalsukan oleh saluran.

---

## 6. Format file

`SHA256SUMS` (stabil byte, anchor mencakup byte-byte ini):

```
<64 lowercase hex>  <relative/path>\n
```

terurut menurut path (garis miring depan), satu baris per file,
akhir baris `\n`. Karena anchor adalah SHA-256 dari byte file ini,
**akhir baris dan pengurutan adalah bagian dari anchor**: file sums
yang diedit menjadi CRLF tidak lagi cocok.

`manifest.json` (wajah file, ditulis oleh `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — bentuk yang sama, ditulis oleh `dist`.
`chunks.json` (hanya dist) mencatat `chunk_size` dan, per file,
`bytes`/`sha256`-nya plus `{off, len, sha256}` per potongan.
`chunks.json` adalah metadata transfer: ia bukan bagian dari sums,
tetapi setiap potongan yang dijelaskannya melalui gerbang hash
selama `fetch`, dan verifikasi penutup memeriksa ulang semuanya
terhadap `SHA256SUMS` yang ter-anchor.

Kontrak tingkat byte lengkap (tata letak direktori, aturan bidang,
model lanjutan, dan pohon keputusan verifikasi) ada di
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Bagaimana kode diorganisasi (`crates/vidi-models/src/main.rs`)

| area | anchor | tanggung jawab |
|---|---|---|
| pengiriman CLI | `main`, `dir_of` | perutean kata kerja; wajah penggunaan keluar 2 |
| keamanan path | `safe_rel` | satu gerbang untuk setiap path metadata: hanya relatif, tanpa traversal/absolut/kontrol/pemisah/nama perangkat Windows |
| inti pack/verify | `collect`, `sha256_file`, `write_sums`, `verify_dir` | telusuri (symlink ditolak), hash, perbandingan tiga arah, pemeriksaan silang |
| anchor | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | perolehan anchor eksplisit/ENV/node; pengungkapan UNANCHORED |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | perakitan closure, tabel potongan, HTTP range GET terbatas, lanjutan yang digerakkan hash |
| eval runner | `hex32`, `parse_seed_line`, `cmd_eval` | gerbang manifes bertipe, forward referensi CPU, digest hasil |
| bersama | `die`, `hex`, tests | wajah exit-1 bertipe; pin unit |

Jalur transfer sengaja **hanya stdlib** (tanpa crate klien HTTP):
permintaan kecil yang terbatas, pembacaan header/body dua fase, dan
tabel potongan yang divalidasi sebelum byte apa pun bergerak.

---

## 8. Kode keluar

| kode | pemicu |
|---|---|
| 0 | sukses — `verify OK` dicetak (mungkin dengan disposisi UNANCHORED) |
| 1 | kegagalan operasional apa pun: IO/transportasi, artefak cacat, ketidakcocokan hash/anchor, potongan rusak, pelanggaran tabel, sidik jari tabel transendental, build pack yang ditolak |
| 2 | penggunaan — perintah tidak dikenal, argumen posisional hilang |
| 9 | kait drill `VIDI_FETCH_DIE_AFTER_CHUNKS` (hanya build debug; nilai cacat diabaikan) |

## 9. Variabel lingkungan

| var | efek |
|---|---|
| `VIDI_MODELS_ANCHOR` | anchor default untuk `verify`/`fetch` saat `--anchor` tidak ada; harus 64 hex atau proses berhenti |
| `VIDI_MODELS_CHUNK` | ukuran potongan `dist` dalam byte (default 64 MiB). **Tidak disetel** → default; **disetel tetapi bukan bilangan bulat positif** → exit 1 bertipe |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | drill khusus debug: batalkan setelah N potongan diambil (exit 9) |

---

## 10. Kondisi batas dan batasan yang diketahui

Baca ini sebelum menulis otomasi di atasnya:

- **Nama file**: path dengan spasi, garis miring terbalik, `?`, `#`, karakter kontrol, bentuk absolut, atau segmen `..` ditolak saat pack (dan lagi saat verify/fetch). Nama perangkat cadangan Windows (`con`, `nul`, `com1`, …) ditolak di Windows. Nama file non-UTF-8 ditolak saat pack dengan kesalahan bertipe.
- **Symlink** dalam sebuah pack ditolak: direktori symlink akan membuat penelusuran berulang dan file symlink akan menghash byte yang tidak dibawa pack.
- **Ukuran potongan**: `dist` menolak potongan lebih besar dari 1 GiB, dan `fetch` menolak tabel semacam itu — kedua wajah berbagi batas yang sama (default 64 MiB).
- **Endpoint**: `fetch` hanya berbicara `http://` polos — tanpa TLS, tanpa pengalihan — dan membangun target permintaan dari nama file tanpa pengodean persen. Nama yang mengandung `%` mungkin memerlukan server HTTP yang menoleransi target mentah.
- **Batas metadata**: badan `chunks.json`/`SHA256SUMS` yang diambil tanpa panjang dibatasi 64 MiB; header respons dibatasi 64 KiB.
- **Tensor eval**: setiap jendela tensor dibatasi 4 GiB; offset/jumlah/bentuk (termasuk jumlah elemen vektor 1-D) dan dimensi config semuanya diperiksa tipenya sebelum mesin dibangun. Eval memuat file bobot ke memori — sesuaikan ukuran mesin.
- **Flag tak dikenal dan argumen berlebih ditolak** oleh setiap kata kerja (exit 2), sehingga salah ketik seperti `--anchro` adalah kesalahan, bukan eksekusi UNANCHORED yang senyap.
- **`fetch` memerlukan direktori keluaran yang bersih** dan sumber berbentuk dist (lihat Mulai cepat); sumber `dir:` tidak boleh berupa direktori keluaran itu sendiri atau bersarang dengannya.
- **`pack` tidak pernah menimpa manifes yang tidak dikenal**: `manifest.json` yang ada dan bukan manifes model maupun wajah file alat ini akan ditolak (manifes model yang terpotong dulu dihancurkan justru oleh jalur ini).

---

## 11. Membangun dan menguji

`cargo build --release` di checkout repositori ini. Eval runner
bergantung pada dua crate dari repositori saudara
[vidi-kernels](https://github.com/vidichain/vidi-kernels) —
`vidi-kernels-ref` (mesin referensi CPU) dan `pow2-pcg64` (derivasi
seed→prompt) — yang diselesaikan sebagai dependensi path lokal di
pohon sumber ini; build mandiri menyelesaikannya dengan cara yang sama saat checkout repositori saudara berada di samping repositori ini (ci mengambilnya dipin pada tag rilisnya).

`cargo test -p vidi-models` menjalankan pin unit plus keluarga
integrasi: determinisme pack, kesetaraan kumpulan path, penolakan
baris duplikat, disposisi anchor, sums mode biner, tabel potongan
bermusuhan, penanaman symlink awal, respons HTTP bermusuhan, dan
gerbang manifes/dataset eval.

---

## 12. Repositori pendamping

[vidi-mine](https://github.com/vidichain/vidi-mine) mengonsumsi
paket-paket ini — `TN_PACK_DIR`-nya menunjuk ke direktori paket yang
dihasilkan oleh `dist`/`fetch` alat ini.
[vidi-node](https://github.com/vidichain/vidi-node) menyimpan rantai
tempat anchor akan dicatat (wajah node belum menyajikan
`models_anchor`, jadi `--node` saat ini melaporkan UNANCHORED dengan
alasan itu; `--anchor` adalah pembawa yang berfungsi hari ini).

Token testnet tidak memiliki nilai.

## Lisensi

Apache-2.0 — lihat [`LICENSE`](LICENSE).

**Jika Anda menggunakan kode ini**, Apache-2.0 mengizinkan Anda
menggunakan, memodifikasi, dan mendistribusikan ulang kode ini —
termasuk dalam produk sumber tertutup dan komersial — tanpa
menerbitkan perubahan Anda sendiri. Sebagai imbalannya, jaga
atribusi tetap terlihat: sertakan [`LICENSE`](LICENSE) bersama kode,
pertahankan pemberitahuan hak cipta/SPDX di file sumber, dan tandai
file yang Anda ubah. Anda tidak perlu mencantumkan VIDI di UI produk
atau pemasaran Anda; kewajiban melekat pada kode yang
didistribusikan. Anda tidak boleh menggunakan nama atau logo VIDI
seolah-olah produk Anda resmi.

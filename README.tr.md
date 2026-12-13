# vidi-models — doğrulanabilir model paketi sürümleri

**Diller:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> **Çeviri temeli:** 2026-12-13 tarihinde [README.md](README.md) ile eşitlendi; İngilizce özgün metin bağlayıcıdır.

**Model ağırlıklarını doğrulanabilir biçimde dağıtın.** VIDI'nin madencilik işi gerçek çıkarımdır, bu yüzden
madenciler büyük ağırlık paketleri indirir — ve indirdikleri paketin
yayımlanan paket olduğunu kanıtlayabilmelidir. Bu depo bunu
mümkün kılan araçtır: bir paketi hash'ler, bir `SHA256SUMS` özeti yayımlar,
çalışma zamanı kapanışını kesilmeye dayanıklı parçalar hâlinde gönderir ve indirilen bir paketi
**indirme kanalının dışından elde edilen bir çapaya** karşı denetler. Ağırlıklar **asla git'e
commit edilmez**; sürüm artifact'ları olarak gönderilir.

---

## 1. Çözdüğü sorun

Bir model paketi tensorlardan oluşan bir dizin, bir manifest ve birkaç yan dosyadır — birkaç
gigabayt. İki şey ters gidebilir:

1. **Taşıma bozulması** — tel üzerinde bir bayt ters döndü, kesik bir indirme,
   iki farklı dosyayı birbirine diken yeniden başlatılmış bir aktarım.
2. **İkame** — indirdiğiniz sunucu ele geçirilmiştir ve
   *farklı ama kendi içinde tutarlı* bir paket sunar.

Tek başına hash'leme (1)'i düzeltir ama (2)'yi düzeltmez: dosyalar, sağlama toplamı listesi ve
parça tablosu hep aynı kanaldan geliyorsa, kötü niyetli bir kaynak hepsini tutarlı biçimde
yeniden yazabilir. Çözüm, başka bir yerden (zincirden, bir gezginden, imzalı bir sürüm notundan,
başka bir operatörün terminalinden) elde ettiğiniz ikinci, bağımsız bir değerdir — bir **çapa**.
`vidi-models` her iki denetimi tek komuta indirger.

### İki güven düzeyi

| düzey | neyi kanıtlar | nasıl |
|---|---|---|
| kendi içinde tutarlı | dosyalar kendileriyle gelen sağlama toplamlarıyla eşleşir | her zaman denetlenir |
| otantik | o sağlama toplamları yayımlananlardır | yalnızca eşleşen bir **çapa** ile |

`verify`/`fetch` **bir çapa olmadan asla otantiklik iddia etmez**. Çapa yokken
yine de her yerel denetimi çalıştırır, sonra
`UNANCHORED — self-consistent only; <reason>` yazdırır ve 0 ile çıkar. O satırı okuyun.

---

## 2. Kavramlar

| terim | anlamı |
|---|---|
| **pack** | yayımlanacak dosya dizini (tensorlar, `manifest.json`, …) |
| **`SHA256SUMS`** | sağlama toplamı listesi: dosya başına bir `<sha256>  <path>` satırı, sıralı |
| **anchor** | `SHA256SUMS` **dosyasının kendisinin** SHA-256'sı — bant dışından elde etmeniz gereken tek değer |
| **runtime closure** | bir paketin madencinin gerçekten okuduğu alt kümesi (bkz. `dist`) |
| **dist** | bir çalışma zamanı kapanışı dağıtımı üretir (dosyalar + parça tablosu + sürüm üst verisi) |
| **fetch** | bir dist'i devam ettirilebilir parçalar hâlinde indirir, sonra doğrular |
| **`models_anchor`** | düğümün `status` yanıtının eninde sonunda taşıyacağı alan (planlı; `--node`, gönderilene kadar UNANCHORED bildirir) |

Çapa 64 onaltılık karakterden oluşan bir dizedir. `anchor <dir>` onu yazdırır; `verify --anchor <hex>`
ve `fetch --anchor <hex>` onu denetler.

---

## 3. Hızlı başlangıç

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

`fetch`, **dist biçimli** bir kaynak tüketir (hem `chunks.json` hem de
`release-manifest.json` gerekir; ikisi de `dist` tarafından üretilir). **Yeni ve boş** bir
dizine indirin: gelen `SHA256SUMS` içinde listelenmeyen artık bir dosya,
kapanış doğrulamasını `UNLISTED file` olarak başarısız kılar.

---

## 4. Komutlar

| komut | ne yapar |
|---|---|
| `pack <dir>` | `<dir>` altındaki her dosyayı hash'ler, `SHA256SUMS` + `manifest.json` yazar |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | her hash'i yeniden hesaplar ve karşılaştırır; toplamlar özetini harici bir çapayla denetler; herhangi bir başarısızlıkta 1 ile çıkar |
| `anchor <dir>` | `SHA256SUMS` özetini yazdırır (zincir üstü çapalama için ayrılmış değer) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | paketin değerlendirme çalıştırıcısını bir tohum veri kümesi üzerinde çalıştırır ve bir sonuç özeti makbuzu yazdırır |
| `dist <src> <out>` | `<src>`'nin çalışma zamanı kapanışını bir parça tablosuyla `<out>` içine bir araya getirir |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | parçalı, devam ettirilebilir indirme (`dir:` veya `http://` kaynağından), ardından tam doğrulama |

Notlar:

- `pack`, mevcut bir **model yüzü** `manifest.json`'u (yani `weights`/`config`/`freqs_q`/`tied`
  taşıyanı) korur: dosyayı bayt bayt aynı bırakır ve toplamlarda listeler. Düz bir dosya
  paketinde `manifest.json` bu aracın kendi çıktısıdır, hash'lemeden hariç tutulur, sonra yeniden yazılır.
- `verify` her iki coreutils satır kipini de kabul eder — metin (`hash␣␣path`, `pack`'in
  yazdığı) ve ikili (`hash␣*path`, bazı yayımlanmış paketlerin taşıdığı, isteğe bağlı olarak
  Windows derlemelerinden gelen baştaki `\` ile). Özet baytları aynıdır.
- `fetch` üzerindeki `--chunk`, `chunks.json` içinde kayıtlı `chunk_size` ile eşit olmalıdır;
  bir uyuşmazlık herhangi bir aktarımdan önce reddedilir (tablo yetkilidir).
- `eval`'in veri kümesi satır başına bir tohumdur: 64 onaltılık karakter (büyük/küçük harf duyarsız) veya
  ondalık bir `u64`; boş satırlar ve `#` yorumları atlanır. `--config`, makbuza yeniden çalıştırma
  kapanışı olarak hash'lenir; `--out` makbuzu bir dosyaya yazar.

---

## 5. `verify` nasıl karar verir

1. `SHA256SUMS`'ı okur; yolu düz göreli bir yol olmayan her satırı reddeder
   (`..`, mutlak, denetim baytları, `\`, boşluklar, `?`/`#` yok), ve yinelenen
   satırları reddeder (tekrarlanan bir yol elle düzenlemeye ya da çift pack'e işaret eder).
2. Listelenen yol kümesini diskteki dosyalarla karşılaştırır — **eksik ve listelenmemiş
   dosyaların ikisi de başarısız olur**.
3. Listelenen her dosyanın SHA-256'sını yeniden hesaplar ve karşılaştırır.
4. Varsa `SHA256SUMS` özetini yetkili üst veriyle çapraz denetler:
   dist yüzünde `release-manifest.json`, yoksa dosya yüzünde `manifest.json`.
5. Bir çapa verildiyse (`--anchor`, `VIDI_MODELS_ANCHOR` veya düğümün
   `status.models_anchor`'ı), toplamlar özetinin ona eşit olmasını şart koşar —
   `ANCHOR MISMATCH` 1 ile çıkar. Aksi hâlde UNANCHORED durumunu yazdırır.

"İndirme kendi içinde tutarlı"yı "bu, sürümdür"e yalnızca 5. adım dönüştürür.
Ondan önceki her şey kanal tarafından sahtelenebilir.

---

## 6. Dosya biçimleri

`SHA256SUMS` (bayt kararlı, çapa tam olarak bu baytları kapsar):

```
<64 lowercase hex>  <relative/path>\n
```

yola göre sıralı (ileri eğik çizgiler), dosya başına bir satır, `\n` satır sonları. Çapa bu dosyanın
baytlarının SHA-256'sı olduğundan, **satır sonları ve sıralama çapanın parçasıdır**:
CRLF'e düzenlenmiş bir toplamlar dosyası artık eşleşmez.

`manifest.json` (dosya yüzü, `pack` tarafından yazılır):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — aynı biçim, `dist` tarafından yazılır. `chunks.json` (yalnızca dist)
`chunk_size` ile her dosya için `bytes`/`sha256` ve her parça için
`{off, len, sha256}` kaydeder. `chunks.json` aktarım üst verisidir: toplamların
parçası değildir, ama tanımladığı her parça `fetch` sırasında hash kapısından geçer
ve kapanış doğrulaması her şeyi çapalı `SHA256SUMS`'a karşı yeniden denetler.

Tam bayt düzeyi sözleşme (dizin düzeni, alan kuralları, devam modeli
ve doğrulama karar ağacı) [`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md) içindedir.

---

## 7. Kod nasıl düzenlenmiştir (`crates/vidi-models/src/main.rs`)

| alan | çapalar | sorumluluk |
|---|---|---|
| CLI dağıtımı | `main`, `dir_of` | fiil yönlendirme; kullanım yüzü 2 ile çıkar |
| yol güvenliği | `safe_rel` | her üst veri yolu için tek kapı: yalnızca göreli, geçiş/mutlak/denetim/ayırıcı/Windows aygıt adı yok |
| pack/verify çekirdeği | `collect`, `sha256_file`, `write_sums`, `verify_dir` | gezinme (symlink'ler reddedilir), hash, üç yönlü karşılaştırma, çapraz denetimler |
| çapa | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | açık/ENV/düğüm çapa edinimi; UNANCHORED açıklaması |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | kapanış birleştirme, parça tablosu, sınırlı HTTP range GET, hash güdümlü devam |
| eval çalıştırıcısı | `hex32`, `parse_seed_line`, `cmd_eval` | tipli manifest kapıları, CPU referans ileri geçişi, sonuç özeti |
| paylaşılan | `die`, `hex`, testler | tipli çıkış-1 yüzü; birim pinleri |

Aktarım yolu bilinçli olarak **yalnızca stdlib**'dir (HTTP istemci crate'i yok): küçük
sınırlı bir istek, iki fazlı başlık/gövde okuması ve herhangi bir bayt hareket etmeden önce
doğrulanan bir parça tablosu.

---

## 8. Çıkış kodları

| kod | tetikleyici |
|---|---|
| 0 | başarı — `verify OK` yazdırıldı (belki UNANCHORED durumuyla) |
| 1 | herhangi bir operasyonel başarısızlık: IO/aktarım, bozuk artifact'lar, hash/çapa uyuşmazlığı, bozuk parça, tablo ihlali, aşkın tablo parmak izi, reddedilen paket derlemesi |
| 2 | kullanım — bilinmeyen komut, eksik konumsal argüman |
| 9 | tatbikat kancası `VIDI_FETCH_DIE_AFTER_CHUNKS` (yalnızca hata ayıklama derlemeleri; bozuk değer yok sayılır) |

## 9. Ortam değişkenleri

| değişken | etkisi |
|---|---|
| `VIDI_MODELS_ANCHOR` | `--anchor` yokken `verify`/`fetch` için varsayılan çapa; 64 onaltılık olmalı yoksa çalışma ölür |
| `VIDI_MODELS_CHUNK` | `dist` parça boyutu, bayt cinsinden (varsayılan 64 MiB). **Ayarlanmamış** → varsayılan; **ayarlanmış ama pozitif tamsayı değil** → tipli çıkış 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | yalnızca hata ayıklama tatbikatı: N indirilen parçadan sonra iptal (çıkış 9) |

---

## 10. Sınır koşulları ve bilinen sınırlamalar

Üzerine otomasyon yazmadan önce bunu okuyun:

- **Dosya adları**: boşluk, ters eğik çizgi, `?`, `#`, denetim karakterleri,
  mutlak biçimler veya `..` bölümleri içeren yollar pack anında (ve verify/fetch'te yeniden)
  reddedilir. Windows'un ayrılmış aygıt adları (`con`, `nul`, `com1`, …) Windows'ta
  reddedilir. UTF-8 olmayan dosya adları pack anında tipli bir hatayla reddedilir.
- Bir paketteki **symlink'ler** reddedilir: symlink'li bir dizin gezinmeyi döngüye
  sokar ve symlink'li bir dosya paketin taşımadığı baytları hash'ler.
- **Parça boyutu**: `dist`, 1 GiB'den büyük bir parçayı reddeder ve `fetch` böyle bir tabloyu
  reddeder — iki yüz aynı üst sınırı paylaşır (varsayılan 64 MiB).
- **Uç noktalar**: `fetch` yalnızca düz `http://` konuşur — TLS yok, yönlendirme yok —
  ve istek hedeflerini dosya adlarından yüzde kodlaması olmadan kurar. `%` içeren
  adlar ham hedeflere tolerans gösteren bir HTTP sunucusuna ihtiyaç duyabilir.
- **Üst veri üst sınırları**: uzunluk olmadan indirilen `chunks.json`/`SHA256SUMS` gövdeleri
  64 MiB ile sınırlıdır; yanıt başlıkları 64 KiB ile sınırlıdır.
- **Eval tensorları**: her tensor penceresi 4 GiB ile sınırlıdır; offset/count/shape
  (tek boyutlu bir vektörün count'u dahil) ve config boyutlarının tümü motor kurulmadan önce tip denetiminden geçer. Eval
  ağırlık dosyasını belleğe yükler — makineyi buna göre boyutlandırın.
- **Bilinmeyen bayraklar ve fazla argümanlar** her fiil tarafından **reddedilir** (çıkış 2),
  bu yüzden `--anchro` gibi bir yazım hatası sessiz bir UNANCHORED çalışması değil, hatadır.
- **`fetch` temiz bir çıktı dizini** ve dist biçimli bir kaynak gerektirir (bkz. Hızlı başlangıç);
  bir `dir:` kaynağı çıktı dizininin kendisi olamaz veya onunla iç içe geçemez.
- **`pack` bilinmeyen bir manifestin asla üzerine yazmaz**: ne model manifesti ne de bu aracın
  dosya yüzü olan mevcut bir `manifest.json` reddedilir (kesik bir model manifesti
  eskiden tam da bu yolla yok ediliyordu).

---

## 11. Derleme ve test

Bu deponun bir checkout'unda `cargo build --release`. Eval çalıştırıcısı, kardeş
[vidi-kernels](https://github.com/vidichain/vidi-kernels) deposundan iki crate'e bağımlıdır
— `vidi-kernels-ref` (CPU referans motoru) ve `pow2-pcg64`
(tohum→prompt türetimi) — bu kaynak ağacında yerel yol bağımlılıkları olarak çözülür;
bağımsız bir derleme, kardeş deponun checkout'u bu deponun yanında olduğunda aynı şekilde çözer (ci onu sürüm tag'ine sabitlenmiş olarak çeker).

`cargo test -p vidi-models` birim pinlerini artı entegrasyon ailelerini çalıştırır:
pack determinizmi, yol kümesi eşitliği, yinelenen satır reddi, çapa durumları,
ikili kip toplamları, düşmanca parça tabloları, symlink önceden yerleştirme, düşmanca HTTP
yanıtları ve eval manifest/veri kümesi kapıları.

---

## 12. Eşlik eden depolar

[vidi-mine](https://github.com/vidichain/vidi-mine) paketleri tüketir — onun
`TN_PACK_DIR`'i bu aracın `dist`/`fetch`'inin ürettiği bir paket dizinini gösterir.
[vidi-node](https://github.com/vidichain/vidi-node), çapanın kaydedileceği zinciri
barındırır (düğüm yüzü henüz `models_anchor` sunmuyor, bu yüzden
`--node` şu anda bu nedenle UNANCHORED bildirir; `--anchor` bugün çalışan taşıyıcıdır).

Test ağı token'larının değeri yoktur.

## Lisans

Apache-2.0 — bkz. [`LICENSE`](LICENSE).

**Bu kodu kullanırsanız**, Apache-2.0 onu kullanmanıza, değiştirmenize ve yeniden dağıtmanıza izin verir
— kapalı kaynaklı ve ticari ürünlerde bile — kendi değişikliklerinizi yayımlamadan.
Karşılığında, atfı görünür tutun: [`LICENSE`](LICENSE) dosyasını kodla birlikte gönderin,
kaynak dosyalardaki telif hakkı/SPDX bildirimlerini koruyun ve değiştirdiğiniz dosyaları işaretleyin.
Ürün arayüzünüzde veya pazarlamanızda VIDI'ye kredi vermek zorunda değilsiniz; yükümlülük
dağıtılan koda bağlıdır. VIDI adını veya logosunu ürününüz resmiymiş gibi
kullanamazsınız.

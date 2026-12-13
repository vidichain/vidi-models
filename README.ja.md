# vidi-models — 検証可能なモデルパックリリース

**言語：** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> 翻訳ベースライン：2026-12-13 に [README.md](README.md) と同期済み。英語の正典が優先です。

**モデルの重みを検証可能に配布する。** VIDI のマイニング作業は本物の推論であるため、マイナーは大きな重みパック  
をダウンロードします。そして、ダウンロードしたパックがリリースされたパックであることを証明できなければなりません。このリ  
ポジトリはそれを可能にするツールです。パックをハッシュし、`SHA256SUMS` ダイジェストを公開し、ランタイムクロ  
ージャを中断に強いチャンクで配布し、ダウンロードしたパックを**ダウンロード経路の外で取得したアンカー**と照合します。  
重みは**決して git にコミットされません**。リリース成果物として配布されます。

---

## 1. 解決する問題

モデルパックとは、テンソル、マニフェスト、いくつかの付随ファイルからなるディレクトリで、数ギガバイトあります。問題は二つ  
あります。

1. **転送の破損** — 通信路上でバイトが反転した、ダウンロードが切り詰められた、再開した転送が二つの異なるファイ  
   ルを継ぎ合わせた。  
2. **すり替え** — ダウンロード元のサーバーが侵害され、*異なるが自己整合的な*パックを配信する。

ハッシュだけでは (1) は解決できますが (2) は解決できません。ファイル、チェックサム一覧、チャンク表がすべて同じ  
経路から来るなら、悪意ある提供元はそれらすべてを整合的に書き換えられます。解決策は第二の独立した値——**アンカー**  
——であり、それを別の場所（チェーン、エクスプローラー、署名付きリリースノート、他のオペレーターの端末）から取得します。  
`vidi-models` は両方のチェックを一つのコマンドにします。

### 二つの信頼レベル

| レベル | 証明する内容 | 方法 |
|---|---|---|
| 自己整合 | ファイルが一緒に届いたチェックサムと一致する | 常に検査 |
| 真正 | そのチェックサムがリリースされたものである | **アンカー**が一致する場合のみ |

`verify`/`fetch` は**アンカーなしで真正性を主張しません**。アンカーがない場合でもすべてのローカルチ  
ェックを実行し、`UNANCHORED — self-consistent only; <reason>` と表示して終  
了コード 0 で終わります。その行を読んでください。

---

## 2. 概念

| 用語 | 意味 |
|---|---|
| **pack** | リリースするファイルのディレクトリ（テンソル、`manifest.json`、…） |
| **`SHA256SUMS`** | チェックサム一覧：ファイルごとに `<sha256>  <path>` の 1 行、ソート済み |
| **anchor** | `SHA256SUMS` **ファイル自体**の SHA-256——帯域外で取得しなければならない唯一の値 |
| **runtime closure** | マイナーが実際に読むパックの部分集合（`dist` を参照） |
| **dist** | ランタイムクロージャの配布物（ファイル + チャンク表 + リリースメタデータ）を生成する |
| **fetch** | dist を再開可能なチャンクでダウンロードし、検証する |
| **`models_anchor`** | ノードの `status` 応答が最終的に持つフィールド（計画中。実装されるまで `--node` は UNANCHORED を報告） |

アンカーは 64 桁の 16 進文字列です。`anchor <dir>` がそれを表示し、  
`verify --anchor <hex>` と `fetch --anchor <hex>` がそれを検査します。

---

## 3. クイックスタート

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

`fetch` は **dist 形式**のソースを消費します（`chunks.json` と  
`release-manifest.json` が必要で、どちらも `dist` が生成します）。**新しく空の**ディ  
レクトリに取得してください。受信する `SHA256SUMS` にない残存ファイルがあると、終了時の検証が  
`UNLISTED file` として失敗します。

---

## 4. コマンド

| コマンド | 内容 |
|---|---|
| `pack <dir>` | `<dir>` 下のすべてのファイルをハッシュし、`SHA256SUMS` + `manifest.json` を書き出す |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | すべてのハッシュを再計算して比較し、sums ダイジェストを外部アンカーと照合し、失敗時は 1 で終了する |
| `anchor <dir>` | `SHA256SUMS` ダイジェスト（オンチェーンアンカリング用に予約された値）を表示する |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | シードデータセット上でパックの eval ランナーを実行し、結果ダイジェストのレシートを表示する |
| `dist <src> <out>` | `<src>` のランタイムクロージャをチャンク表とともに `<out>` に組み立てる |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | チャンク単位の再開可能な取得（`dir:` または `http://` から）、その後に完全検証 |

注記：

- `pack` は既存の**モデル面** `manifest.json`（`weights`/`config`/  
  `freqs_q`/`tied` を持つもの）を保護します。ファイルをバイト単位で同一に保ち、sums に記載します  
  。通常のファイルパックでは、`manifest.json` はこのツール自身の出力であり、ハッシュから除外され、その  
  後書き換えられます。  
- `verify` は coreutils の両方の行モードを受け付けます——テキスト（`hash␣␣path`、  
  `pack` が書く形式）とバイナリ（`hash␣*path`、公開パックによっては Windows ビルド由来の先  
  頭 `\` 付きの場合あり）。ダイジェストのバイトは同じです。  
- `fetch` の `--chunk` は `chunks.json` に記録された `chunk_size` と等  
  しくなければなりません。不一致は転送前に拒否されます（表が権威です）。  
- `eval` のデータセットは 1 行 1 シードです。64 桁の 16 進文字（大文字小文字を区別しない）または  
  10 進の `u64`。空行と `#` コメントはスキップされます。`--config` は再実行クロージャとしてレ  
  シートにハッシュされ、`--out` はレシートをファイルに書き出します。

---

## 5. `verify` の判定方法

1. `SHA256SUMS` を読みます。パスが単純な相対パスでない行（`..`、絶対パス、制御バイト、`\`、空白、  
   `?`/`#` を含む）は拒否し、重複行も拒否します（パスの繰り返しは手編集か二重パックを意味します）。  
2. 記載されたパス集合とディスク上のファイルを比較します——**欠落ファイルも未記載ファイルも失敗します**。  
3. 記載された各ファイルの SHA-256 を再計算して比較します。  
4. 権威あるメタデータがある場合、`SHA256SUMS` ダイジェストを照合します。dist 面では  
   `release-manifest.json`、それ以外のファイル面では `manifest.json` です。  
5. アンカーが提供された場合（`--anchor`、`VIDI_MODELS_ANCHOR`、またはノードの  
   `status.models_anchor`）、sums ダイジェストがそれと等しいことを要求します——  
   `ANCHOR MISMATCH` は終了コード 1 です。そうでなければ UNANCHORED の処分を表示しま  
   す。

「ダウンロードが内部的に整合している」を「これがリリースである」に変えるのはステップ 5 だけです。それより前のすべては  
経路によって偽造され得ます。

---

## 6. ファイル形式

`SHA256SUMS`（バイト安定。アンカーはこの正確なバイトを対象とします）：

```
<64 lowercase hex>  <relative/path>\n
```

パス順（フォワードスラッシュ）にソートされ、1 ファイル 1 行、`\n` 改行です。アンカーはこのファイルのバイトの  
SHA-256 であるため、**改行コードと順序はアンカーの一部**です。CRLF に編集された sums ファイルはも  
はや一致しません。

`manifest.json`（ファイル面、`pack` が書き込み）：

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json`——同じ形状で、`dist` が書き込みます。`chunks.json`（  
dist のみ）は `chunk_size` を記録し、ファイルごとに `bytes`/`sha256`、チャンクごとに  
`{off, len, sha256}` を記録します。`chunks.json` は転送メタデータです。sums の一  
部ではありませんが、それが記述する各チャンクは `fetch` 中にハッシュでゲートされ、終了時の verify がアン  
カー済み `SHA256SUMS` に対してすべてを再確認します。

バイトレベルの完全な契約（ディレクトリレイアウト、フィールド規則、再開モデル、検証決定木）は  
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md) にあります。

---

## 7. コードの構成（`crates/vidi-models/src/main.rs`）

| 領域 | アンカー | 責務 |
|---|---|---|
| CLI ディスパッチ | `main`, `dir_of` | 動詞ルーティング。使用法面は終了コード 2 |
| パス安全 | `safe_rel` | すべてのメタデータパスの単一ゲート：相対のみ、トラバーサル/絶対/制御/区切り文字/Windows デバイス名を禁止 |
| pack/verify コア | `collect`, `sha256_file`, `write_sums`, `verify_dir` | 走査（シンボリックリンク拒否）、ハッシュ、三者比較、照合 |
| anchor | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | 明示/ENV/ノードからのアンカー取得。UNANCHORED の開示 |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | クロージャ組み立て、チャンク表、有界 HTTP range GET、ハッシュ駆動の再開 |
| eval ランナー | `hex32`, `parse_seed_line`, `cmd_eval` | 型付きマニフェストゲート、CPU リファレンスフォワード、結果ダイジェスト |
| 共有 | `die`, `hex`, tests | 型付き exit-1 面。ユニットピン |

転送経路は意図的に**標準ライブラリのみ**です（HTTP クライアント crate なし）。小さな有界リクエスト、二段  
階のヘッダー/ボディ読み取り、そしてバイトが動く前に検証されるチャンク表です。

---

## 8. 終了コード

| コード | トリガー |
|---|---|
| 0 | 成功——`verify OK` を表示（UNANCHORED の処分を伴う場合あり） |
| 1 | あらゆる運用上の失敗：IO/転送、不正な成果物、ハッシュ/アンカーの不一致、破損チャンク、表違反、超越関数表のフィンガープリント、拒否された pack ビルド |
| 2 | 使用法——未知のコマンド、位置引数の欠落 |
| 9 | ドリルフック `VIDI_FETCH_DIE_AFTER_CHUNKS`（デバッグビルドのみ。不正な値は無視） |

## 9. 環境変数

| 変数 | 効果 |
|---|---|
| `VIDI_MODELS_ANCHOR` | `--anchor` がない場合の `verify`/`fetch` のデフォルトアンカー。64 桁の 16 進でないと実行が終了します |
| `VIDI_MODELS_CHUNK` | `dist` のチャンクサイズ（バイト、デフォルト 64 MiB）。**未設定** → デフォルト、**設定されているが正の整数でない** → 型付き終了コード 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | デバッグ専用ドリル：N チャンク取得後に中止（終了コード 9） |

---

## 10. 境界条件と既知の制限

その上に自動化を書く前に読んでください。

- **ファイル名**：空白、バックスラッシュ、`?`、`#`、制御文字、絶対形式、`..` セグメントを含むパスは pack 時に拒否されます（verify/fetch 時にも再び拒否）。Windows の予約デバイス名（`con`、`nul`、`com1`、…）は Windows で拒否されます。非 UTF-8 ファイル名は pack 時に型付きエラーで拒否されます。
- **シンボリックリンク**：パック内のシンボリックリンクは拒否されます。ディレクトリへのシンボリックリンクは走査をループさせ、ファイルへのシンボリックリンクはパックが持たないバイトをハッシュしてしまうからです。
- **チャンクサイズ**：`dist` は 1 GiB を超えるチャンクを拒否し、`fetch` もそのような表を拒否します——二つの面は同じ上限を共有します（デフォルト 64 MiB）。
- **エンドポイント**：`fetch` は平文 `http://` のみを話します——TLS なし、リダイレクトなし——そしてパーセントエンコードなしでファイル名からリクエストターゲットを構築します。`%` を含む名前は生のターゲットを許容する HTTP サーバーを必要とする場合があります。
- **メタデータ上限**：長さなしで取得される `chunks.json`/`SHA256SUMS` の本体は 64 MiB に制限され、レスポンスヘッダーは 64 KiB に制限されます。
- **Eval テンソル**：各テンソルウィンドウは 4 GiB に制限されます。オフセット/カウント/形状（1 次元ベクトルのカウントを含む）と config の次元はすべて、エンジンが構築される前に型チェックされます。Eval は重みファイルをメモリに読み込みます——それに合わせてマシンをサイジングしてください。
- **未知のフラグと余分な引数はすべての動詞で拒否されます**（終了コード 2）。そのため `--anchro` のようなタイプミスは、静かな UNANCHORED 実行ではなくエラーになります。
- **`fetch` にはクリーンな出力ディレクトリ**と dist 形式のソースが必要です（クイックスタートを参照）。`dir:` ソースは出力ディレクトリそのものであってはならず、それと入れ子になってもいけません。
- **`pack` は未知のマニフェストを決して上書きしません**：モデルマニフェストでもこのツールのファイル面でもない既存の `manifest.json` は拒否されます（切り詰められたモデルマニフェストは、まさにこの経路で破壊されていました）。

---

## 11. ビルドとテスト

このリポジトリのチェックアウトで `cargo build --release` を実行します。eval ランナーは兄弟  
[vidi-kernels](https://github.com/vidichain/vidi-kernels) リポ  
ジトリの二つの crate——`vidi-kernels-ref`（CPU リファレンスエンジン）と  
`pow2-pcg64`（シード→プロンプト導出）——に依存し、このソースツリーではローカルパス依存として解決されます。  
単体でも、本リポジトリの隣に兄弟チェックアウトを置けば同じく解決されます（ci は兄弟をリリースタグに固定して取得します）。

`cargo test -p vidi-models` はユニットピンに加えて統合ファミリーを実行します：pack 決定  
性、パス集合の等価性、重複行拒否、アンカー処分、バイナリモード sums、敵対的チャンク表、シンボリックリンクの事前植え  
付け、HTTP 敵対的応答、eval マニフェスト/データセットゲート。

---

## 12. コンパニオンリポジトリ

[vidi-mine](https://github.com/vidichain/vidi-mine) はパックを消費し  
ます——その `TN_PACK_DIR` はこのツールの `dist`/`fetch` が生成したパックディレクトリを指  
します。[vidi-node](https://github.com/vidichain/vidi-node) はアンカ  
ーが記録されるチェーンを保持します（ノード面はまだ `models_anchor` を提供しないため、`--node`  
は現在その理由で UNANCHORED を報告します。`--anchor` が今日の実用的な運搬手段です）。

テストネットのトークンには価値がありません。

## ライセンス

Apache-2.0——[`LICENSE`](LICENSE) を参照。

**このコードを使用する場合**、Apache-2.0 はあなたに使用、変更、再配布を許可します——クローズドソースや商  
用製品での利用も含み——あなた自身の変更を公開する必要はありません。その代わりに、帰属表示を可視のまま保ってください。コ  
ードとともに [`LICENSE`](LICENSE) を配布し、ソースファイル内の著作権/SPDX 表示を保持し、変更  
したファイルを明示してください。製品 UI やマーケティングで VIDI にクレジットする必要はありません。義務は配布さ  
れるコードに付随します。あなたの製品が公式であるかのように VIDI の名称やロゴを使用してはなりません。

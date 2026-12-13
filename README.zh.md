# vidi-models — 可验证的模型包发布

**语言：** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> 翻译基线：已于 2026-12-13 与 [README.md](README.md) 同步；以英文正典为准。

**可验证地分发模型权重。** VIDI 的挖矿工作就是真实推理，因此矿工要下载大型权重包——而且必须能够证明：  
他们下载的包就是被发布的那个包。本仓库正是让这件事成为可能的工具：它为包计算哈希、发布 `SHA256SUMS`  
摘要、以可中断安全的分块方式交付运行时闭包，并用一个**从下载通道之外获得的锚**来校验下载的包。权重  
**从不提交到 git**；它们以发布制品的形式交付。

---

## 1. 它解决的问题

模型包是一个由张量、一个 manifest 和若干附带文件组成的目录——有好几个 GB。有两件事可能出错：

1. **传输损坏**——线路上翻转了一个字节、下载被截断、续传把两个不同的文件拼接在一起。  
2. **替换**——你下载所用的服务器被攻破，提供了一个*不同但自洽*的包。

只做哈希能解决 (1) 但解决不了 (2)：如果文件、校验和清单与分块表都来自同一通道，恶意来源可以把它们全部一  
致地改写。解决办法是第二个独立的值——一个**锚**——你从别处获得它（从链上、浏览器、签名发布说明、其他操作者的终端  
）。`vidi-models` 用一个命令完成这两项校验。

### 两个信任层级

| 层级 | 证明什么 | 方式 |
|---|---|---|
| 自洽 | 文件与随它们一起到达的校验和相符 | 始终检查 |
| 真实 | 这些校验和就是当初发布的那些 | 仅在**锚**匹配时 |

`verify`/`fetch` **在没有锚时从不声称真实性**。没有锚时它们仍会执行全部本地检查，然后打印  
`UNANCHORED — self-consistent only; <reason>` 并以 0 退出。请阅  
读那一行。

---

## 2. 概念

| 术语 | 含义 |
|---|---|
| **pack** | 要发布的文件目录（张量、`manifest.json`、……） |
| **`SHA256SUMS`** | 校验和清单：每个文件一行 `<sha256>  <path>`，已排序 |
| **anchor** | `SHA256SUMS` **文件本身**的 SHA-256——你必须带外获得的那个值 |
| **runtime closure** | 矿工实际读取的包的一个子集（见 `dist`） |
| **dist** | 生成运行时闭包分发（文件 + 分块表 + 发布元数据） |
| **fetch** | 以可续传的分块下载 dist，然后校验 |
| **`models_anchor`** | 节点 `status` 应答最终将携带的字段（计划中；在它上线前 `--node` 报告 UNANCHORED） |

锚是一个 64 位十六进制字符串。`anchor <dir>` 打印它；  
`verify --anchor <hex>` 和 `fetch --anchor <hex>` 校验它。

---

## 3. 快速开始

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

`fetch` 消费一个 **dist 形态**的来源（它需要 `chunks.json` 和  
`release-manifest.json`，两者都由 `dist` 生成）。请把内容抓取到一个  
**全新、空**的目录：任何不在传入 `SHA256SUMS` 中的遗留文件都会让收尾校验以  
`UNLISTED file` 失败。

---

## 4. 命令

| 命令 | 作用 |
|---|---|
| `pack <dir>` | 对 `<dir>` 下的每个文件计算哈希，写出 `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | 重算每个哈希并比较；对照外部锚检查 sums 摘要；任何失败都以 1 退出 |
| `anchor <dir>` | 打印 `SHA256SUMS` 摘要（为链上锚定预留的值） |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | 在种子数据集上运行该包的 eval 运行器，并打印结果摘要回执 |
| `dist <src> <out>` | 把 `<src>` 的运行时闭包连同分块表组装到 `<out>` |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | 分块可续传抓取（来自 `dir:` 或 `http://`），然后做完整校验 |

说明：

- `pack` 保护已有的**模型面** `manifest.json`（带有 `weights`/  
  `config`/`freqs_q`/`tied` 的那种）：它让该文件保持逐字节不变，并将其列入校验和。在  
  普通文件包上，`manifest.json` 是本工具自己的输出，会被排除在哈希之外，然后重写。  
- `verify` 接受两种 coreutils 行模式——文本（`hash␣␣path`，`pack` 写出  
  的形式）与二进制（`hash␣*path`，一些已发布包携带的形式，Windows 构建可能还带前缀 `\`  
  ）。两者的摘要字节相同。  
- `fetch` 上的 `--chunk` 必须等于记录在 `chunks.json` 中的  
  `chunk_size`；不一致会在任何传输开始前被拒绝（以表为准）。  
- `eval` 的数据集每行一个种子：64 个十六进制字符（大小写不敏感）或十进制 `u64`；空行与 `#`  
  注释会被跳过。`--config` 会作为重跑闭包被哈希进回执；`--out` 把回执写入文件。

---

## 5. `verify` 如何判定

1. 读取 `SHA256SUMS`；拒绝任何路径不是普通相对路径的行（不得含 `..`、绝对路径、控制字节、  
   `\`、空格、`?`/`#`），并拒绝重复行（重复路径意味着手工编辑或重复打包）。  
2. 将列出的路径集合与磁盘上的文件比较——**缺失文件与未列出文件都会失败**。  
3. 重算每个列出文件的 SHA-256 并比较。  
4. 在存在权威元数据时，把 `SHA256SUMS` 摘要与其交叉核对：dist 面用  
   `release-manifest.json`，否则文件面用 `manifest.json`。  
5. 如果提供了锚（`--anchor`、`VIDI_MODELS_ANCHOR` 或节点的  
   `status.models_anchor`），则要求 sums 摘要与其相等——  
   `ANCHOR MISMATCH` 以 1 退出。否则打印 UNANCHORED 处置。

只有第 5 步才能把“下载在内部自洽”变成“这就是那次发布”。在它之前的一切都可能被通道伪造。

---

## 6. 文件格式

`SHA256SUMS`（字节稳定，锚覆盖这些确切的字节）：

```
<64 lowercase hex>  <relative/path>\n
```

按路径排序（正斜杠），每文件一行，`\n` 行尾。因为锚是这个文件字节的 SHA-256，  
**行尾和排序都是锚的一部分**：被改成 CRLF 的 sums 文件将不再匹配。

`manifest.json`（文件面，由 `pack` 写出）：

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json`——同样的形状，由 `dist` 写出。`chunks.json`  
（仅 dist）记录 `chunk_size`，以及每个文件的 `bytes`/`sha256` 外加每块的  
`{off, len, sha256}`。`chunks.json` 是传输元数据：它不是 sums 的一部分，  
但它描述的每个块在 `fetch` 期间都会经过哈希门校验，收尾 verify 会针对已锚定的  
`SHA256SUMS` 重新核对一切。

完整的字节级约定（目录布局、字段规则、续传模型与验证决策树）见  
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md)。

---

## 7. 代码如何组织（`crates/vidi-models/src/main.rs`）

| 区域 | 锚点 | 职责 |
|---|---|---|
| CLI 分发 | `main`, `dir_of` | 动词路由；用法面以 2 退出 |
| 路径安全 | `safe_rel` | 每个元数据路径的唯一闸门：仅相对路径，禁穿越/绝对/控制字符/分隔符/Windows 设备名 |
| pack/verify 核心 | `collect`, `sha256_file`, `write_sums`, `verify_dir` | 遍历（拒绝符号链接）、哈希、三方比较、交叉核对 |
| anchor | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | 显式/ENV/节点锚获取；UNANCHORED 披露 |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | 闭包组装、分块表、有界 HTTP range GET、哈希驱动的续传 |
| eval 运行器 | `hex32`, `parse_seed_line`, `cmd_eval` | 类型化 manifest 闸门、CPU 参考前向、结果摘要 |
| 共享 | `die`, `hex`, tests | 类型化 exit-1 面；单元钉 |

传输路径刻意**只用标准库**（没有 HTTP 客户端 crate）：一个小型有界请求、两阶段头/体读取，以及在  
任何字节移动前完成验证的分块表。

---

## 8. 退出码

| 码 | 触发条件 |
|---|---|
| 0 | 成功——打印 `verify OK`（可能带有 UNANCHORED 处置） |
| 1 | 任何操作失败：IO/传输、格式错误的制品、哈希/锚不匹配、损坏的块、表违规、超越函数表指纹、被拒绝的 pack 构建 |
| 2 | 用法——未知命令、缺少位置参数 |
| 9 | drill 钩子 `VIDI_FETCH_DIE_AFTER_CHUNKS`（仅调试构建；格式错误的值被忽略） |

## 9. 环境变量

| 变量 | 作用 |
|---|---|
| `VIDI_MODELS_ANCHOR` | 当 `--anchor` 缺席时 `verify`/`fetch` 的默认锚；必须是 64 个十六进制字符，否则运行终止 |
| `VIDI_MODELS_CHUNK` | `dist` 的分块大小（字节，默认 64 MiB）。**未设置** → 默认值；**已设置但不是正整数** → 类型化退出 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | 仅调试的 drill：在抓取 N 个块后中止（退出 9） |

---

## 10. 边界条件与已知限制

在基于它编写自动化之前请阅读：

- **文件名**：含空格、反斜杠、`?`、`#`、控制字符、绝对形式或 `..` 段的路径在 pack 时被拒绝（在 verify/fetch 时再次拒绝）。Windows 保留设备名（`con`、`nul`、`com1`、……）在 Windows 上被拒绝。非 UTF-8 文件名在 pack 时以类型化错误被拒绝。
- **符号链接**：包中的符号链接被拒绝：指向目录的符号链接会让遍历成环，指向文件的符号链接会哈希包并不携带的字节。
- **分块大小**：`dist` 拒绝大于 1 GiB 的块，`fetch` 也拒绝这样的表——两个面共享同一上限（默认 64 MiB）。
- **端点**：`fetch` 只使用明文 `http://`——无 TLS、无重定向——并且从文件名构建请求目标而不做百分号编码。含 `%` 的名称可能需要能容忍原始目标的 HTTP 服务器。
- **元数据上限**：不带长度抓取的 `chunks.json`/`SHA256SUMS` 正文上限为 64 MiB；响应头上限为 64 KiB。
- **Eval 张量**：每个张量窗口上限为 4 GiB；偏移/计数/形状（包括一维向量的计数）以及 config 维度都会在引擎构建前做类型检查。Eval 会把权重文件加载进内存——请据此为机器定容。
- **未知标志与多余参数会被每个动词拒绝**（退出 2），因此像 `--anchro` 这样的拼写错误是错误，而不是静默的 UNANCHORED 运行。
- **`fetch` 需要一个干净输出目录**和一个 dist 形态的来源（见快速开始）；`dir:` 来源不能是输出目录本身，也不能与其嵌套。
- **`pack` 绝不覆盖未知 manifest**：既不是模型 manifest、也不是本工具文件面的现有 `manifest.json` 会被拒绝（被截断的模型 manifest 过去正是被这条路径销毁的）。

---

## 11. 构建与测试

在本仓库的检出中运行 `cargo build --release`。eval 运行器依赖兄弟仓库  
[vidi-kernels](https://github.com/vidichain/vidi-kernels)  
中的两个 crate——`vidi-kernels-ref`（CPU 参考引擎）与 `pow2-pcg64`（种  
子→提示派生）——在此源码树中作为本地路径依赖解析；独立使用时把兄弟仓 vidi-kernels 的检出放在本仓库旁边即以同样方式解析（ci 以兄弟仓发布的 tag 钉住拉取）。

`cargo test -p vidi-models` 运行单元钉以及集成家族：pack 确定性、路径集合相等、  
重复行拒绝、锚处置、二进制模式 sums、敌意分块表、符号链接预植、HTTP 敌意响应，以及 eval  
manifest/数据集闸门。

---

## 12. 配套仓库

[vidi-mine](https://github.com/vidichain/vidi-mine) 消费这些  
包——它的 `TN_PACK_DIR` 指向由本工具 `dist`/`fetch` 生成的包目录。  
[vidi-node](https://github.com/vidichain/vidi-node) 持有锚将  
被记录的链（节点面尚未提供 `models_anchor`，因此 `--node` 目前以该原因报告  
UNANCHORED；`--anchor` 是当今可用的载体）。

测试网代币没有任何价值。

## 许可证

Apache-2.0——见 [`LICENSE`](LICENSE)。

**如果你使用本代码**，Apache-2.0 允许你使用、修改和再分发它——包括在闭源和商业产品中——而无需公  
开你自己的改动。作为回报，请保持署名可见：随代码附带 [`LICENSE`](LICENSE)，在源文件中保留版  
权/SPDX 声明，并标注你改动的文件。你不必在产品 UI 或营销中致谢 VIDI；义务附着于被分发的代码。你不  
得使用 VIDI 名称或标志，仿佛你的产品是官方的。

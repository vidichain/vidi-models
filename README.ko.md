# vidi-models — 검증 가능한 모델 팩 릴리스

**언어:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> 번역 기준선: 2026-12-13에 [README.md](README.md)와 동기화되었으며, 영어 정본이 우선합니다.

**모델 가중치를 검증 가능하게 배포합니다.** VIDI의 채굴 작업은 실제 추론이므로, 채굴자는 대용량 가  
중치 팩을 내려받아야 하며, 내려받은 팩이 릴리스된 팩임을 증명할 수 있어야 합니다. 이 저장소는 그것을 가  
능하게 하는 도구입니다. 팩을 해시하고, `SHA256SUMS` 다이제스트를 공개하며, 런타임 클로저를 중단  
에 강한 청크로 전달하고, 내려받은 팩을 **다운로드 채널 밖에서 획득한 앵커**와 대조합니다. 가중치는  
**절대 git에 커밋되지 않으며**, 릴리스 아티팩트로 배포됩니다.

---

## 1. 해결하는 문제

모델 팩은 텐서, 매니페스트, 몇몇 부속 파일로 이루어진 디렉터리로, 수 기가바이트에 달합니다. 두 가지가  
잘못될 수 있습니다.

1. **전송 손상** — 통신 회선에서 바이트가 뒤집히거나, 다운로드가 잘리거나, 재개된 전송이 서로 다른  
   두 파일을 이어 붙였습니다.  
2. **치환** — 다운로드한 서버가 침해되어 *다르지만 자기 일관적인* 팩을 제공합니다.

해싱만으로는 (1)은 해결되지만 (2)는 해결되지 않습니다. 파일, 체크섬 목록, 청크 표가 모두 같은 채널  
에서 온다면 악의적인 출처는 그것들을 일관되게 모두 다시 쓸 수 있습니다. 해결책은 두 번째 독립적인 값,  
즉 **앵커**이며, 다른 곳(체인, 탐색기, 서명된 릴리스 노트, 다른 운영자의 터미널)에서 획득합니다.  
`vidi-models`는 두 검사를 하나의 명령으로 만듭니다.

### 두 가지 신뢰 수준

| 수준 | 증명하는 것 | 방법 |
|---|---|---|
| 자기 일관 | 파일이 함께 도착한 체크섬과 일치함 | 항상 검사 |
| 진본 | 그 체크섬이 릴리스된 것임 | **앵커**가 일치할 때만 |

`verify`/`fetch`는 **앵커 없이 진본성을 주장하지 않습니다**. 앵커가 없어도 모든 로컬 검사  
를 수행한 뒤 `UNANCHORED — self-consistent only; <reason>`을 출력하고  
종료 코드 0으로 종료합니다. 그 줄을 읽으십시오.

---

## 2. 개념

| 용어 | 의미 |
|---|---|
| **pack** | 릴리스할 파일의 디렉터리(텐서, `manifest.json`, …) |
| **`SHA256SUMS`** | 체크섬 목록: 파일마다 `<sha256>  <path>` 한 줄, 정렬됨 |
| **anchor** | `SHA256SUMS` **파일 자체**의 SHA-256 — 대역 외에서 획득해야 하는 유일한 값 |
| **runtime closure** | 채굴자가 실제로 읽는 팩의 부분 집합(`dist` 참조) |
| **dist** | 런타임 클로저 배포물(파일 + 청크 표 + 릴리스 메타데이터)을 생성 |
| **fetch** | dist를 재개 가능한 청크로 내려받은 뒤 검증 |
| **`models_anchor`** | 노드의 `status` 응답이 결국 담을 필드(계획 중, 구현 전까지 `--node`는 UNANCHORED를 보고) |

앵커는 64자리 16진수 문자열입니다. `anchor <dir>`이 그것을 출력하고,  
`verify --anchor <hex>`와 `fetch --anchor <hex>`가 검사합니다.

---

## 3. 빠른 시작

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

`fetch`는 **dist 형태**의 소스를 소비합니다(`chunks.json`과  
`release-manifest.json`이 필요하며, 둘 다 `dist`가 생성합니다).  
**새롭고 비어 있는** 디렉터리에 내려받으십시오. 들어오는 `SHA256SUMS`에 없는 잔여 파일이 있으  
면 마무리 검증이 `UNLISTED file`로 실패합니다.

---

## 4. 명령

| 명령 | 하는 일 |
|---|---|
| `pack <dir>` | `<dir>` 아래 모든 파일을 해시하고 `SHA256SUMS` + `manifest.json`을 기록 |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | 모든 해시를 재계산해 비교하고, sums 다이제스트를 외부 앵커와 대조하며, 실패 시 1로 종료 |
| `anchor <dir>` | `SHA256SUMS` 다이제스트(온체인 앵커링용으로 예약된 값)를 출력 |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | 시드 데이터셋에서 팩의 eval 러너를 실행하고 결과 다이제스트 영수증을 출력 |
| `dist <src> <out>` | `<src>`의 런타임 클로저를 청크 표와 함께 `<out>`으로 조립 |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | 청크 단위 재개 가능 다운로드(`dir:` 또는 `http://`), 이어서 전체 검증 |

참고:

- `pack`은 기존의 **모델 면** `manifest.json`(`weights`/`config`/  
  `freqs_q`/`tied`를 가진 것)을 보호합니다. 파일을 바이트 단위로 동일하게 두고 sums에  
  나열합니다. 일반 파일 팩에서는 `manifest.json`이 이 도구 자체의 출력이므로 해싱에서 제외된  
  뒤 다시 작성됩니다.  
- `verify`는 coreutils의 두 줄 모드를 모두 받아들입니다. 텍스트(`hash␣␣path`,  
  `pack`이 쓰는 형식)와 바이너리(`hash␣*path`, 일부 공개 팩이 담는 형식이며  
  Windows 빌드에서는 앞에 `\`가 붙을 수 있음)입니다. 다이제스트 바이트는 같습니다.  
- `fetch`의 `--chunk`는 `chunks.json`에 기록된 `chunk_size`와 같아야 합  
  니다. 불일치는 전송 전에 거부됩니다(표가 권위입니다).  
- `eval`의 데이터셋은 한 줄에 시드 하나입니다. 64자리 16진수(대소문자 무시) 또는 십진  
  `u64`이며, 빈 줄과 `#` 주석은 건너뜁니다. `--config`는 재실행 클로저로 영수증에 해시되  
  고, `--out`은 영수증을 파일에 기록합니다.

---

## 5. `verify`의 판정 방식

1. `SHA256SUMS`를 읽습니다. 경로가 단순 상대 경로가 아닌 줄(`..`, 절대 경로, 제어 바이  
   트, `\`, 공백, `?`/`#` 포함)은 거부하고, 중복 줄도 거부합니다(경로 반복은 수작업 편집이  
   나 이중 팩을 뜻합니다).  
2. 나열된 경로 집합을 디스크의 파일과 비교합니다. **누락 파일과 미나열 파일 모두 실패합니다**.  
3. 나열된 각 파일의 SHA-256을 재계산해 비교합니다.  
4. 권위 있는 메타데이터가 있으면 `SHA256SUMS` 다이제스트를 교차 확인합니다. dist 면에서는  
   `release-manifest.json`, 그 밖의 파일 면에서는 `manifest.json`입니다.  
5. 앵커가 제공되면(`--anchor`, `VIDI_MODELS_ANCHOR`, 또는 노드의  
   `status.models_anchor`) sums 다이제스트가 그것과 같아야 합니다.  
   `ANCHOR MISMATCH`는 1로 종료합니다. 그렇지 않으면 UNANCHORED 처분을 출력합니다  
   .

"다운로드가 내부적으로 일관적이다"를 "이것이 그 릴리스다"로 바꾸는 것은 5단계뿐입니다. 그 이전의 모든  
것은 채널에 의해 위조될 수 있습니다.

---

## 6. 파일 형식

`SHA256SUMS`(바이트 안정, 앵커는 이 정확한 바이트를 대상으로 함):

```
<64 lowercase hex>  <relative/path>\n
```

경로(포워드 슬래시) 순으로 정렬되고, 파일마다 한 줄, `\n` 줄바꿈입니다. 앵커가 이 파일 바이트의  
SHA-256이므로 **줄바꿈과 순서가 앵커의 일부**입니다. CRLF로 편집된 sums 파일은 더 이상 일  
치하지 않습니다.

`manifest.json`(파일 면, `pack`이 작성):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — 같은 형태이며 `dist`가 작성합니다.  
`chunks.json`(dist 전용)은 `chunk_size`를 기록하고, 파일마다 `bytes`/  
`sha256`, 청크마다 `{off, len, sha256}`을 기록합니다. `chunks.json`은 전  
송 메타데이터입니다. sums의 일부는 아니지만, 그것이 기술하는 모든 청크는 `fetch` 중 해시 게이트  
를 거치며, 마무리 verify가 앵커된 `SHA256SUMS`에 대해 모든 것을 다시 확인합니다.

바이트 수준의 전체 계약(디렉터리 레이아웃, 필드 규칙, 재개 모델, 검증 결정 트리)은  
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md)에 있습니다.

---

## 7. 코드 구성(`crates/vidi-models/src/main.rs`)

| 영역 | 앵커 | 책임 |
|---|---|---|
| CLI 디스패치 | `main`, `dir_of` | 동사 라우팅, 사용법 면은 2로 종료 |
| 경로 안전 | `safe_rel` | 모든 메타데이터 경로의 단일 게이트: 상대 전용, 트래버설/절대/제어/구분자/Windows 장치 이름 금지 |
| pack/verify 코어 | `collect`, `sha256_file`, `write_sums`, `verify_dir` | 순회(심볼릭 링크 거부), 해시, 삼자 비교, 교차 확인 |
| anchor | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | 명시/ENV/노드 앵커 획득, UNANCHORED 공개 |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | 클로저 조립, 청크 표, 유계 HTTP range GET, 해시 기반 재개 |
| eval 러너 | `hex32`, `parse_seed_line`, `cmd_eval` | 타입 지정 매니페스트 게이트, CPU 참조 포워드, 결과 다이제스트 |
| 공유 | `die`, `hex`, tests | 타입 지정 exit-1 면, 단위 핀 |

전송 경로는 의도적으로 **표준 라이브러리만** 사용합니다(HTTP 클라이언트 crate 없음). 작은 유계  
요청, 2단계 헤더/본문 읽기, 그리고 바이트가 움직이기 전에 검증되는 청크 표입니다.

---

## 8. 종료 코드

| 코드 | 트리거 |
|---|---|
| 0 | 성공 — `verify OK` 출력(UNANCHORED 처분을 동반할 수 있음) |
| 1 | 모든 운영상 실패: IO/전송, 잘못된 아티팩트, 해시/앵커 불일치, 손상된 청크, 표 위반, 초월 함수 표 지문, 거부된 pack 빌드 |
| 2 | 사용법 — 알 수 없는 명령, 위치 인자 누락 |
| 9 | 드릴 훅 `VIDI_FETCH_DIE_AFTER_CHUNKS`(디버그 빌드 전용, 잘못된 값은 무시) |

## 9. 환경 변수

| 변수 | 효과 |
|---|---|
| `VIDI_MODELS_ANCHOR` | `--anchor`가 없을 때 `verify`/`fetch`의 기본 앵커, 64자리 16진수가 아니면 실행이 종료됨 |
| `VIDI_MODELS_CHUNK` | `dist` 청크 크기(바이트, 기본 64 MiB). **미설정** → 기본값, **설정되었으나 양의 정수가 아님** → 타입 지정 종료 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | 디버그 전용 드릴: N개 청크를 가져온 뒤 중단(종료 9) |

---

## 10. 경계 조건과 알려진 제한

그 위에 자동화를 작성하기 전에 읽으십시오.

- **파일 이름**: 공백, 백슬래시, `?`, `#`, 제어 문자, 절대 형식, `..` 세그먼트가 있는 경로는 pack 시 거부됩니다(verify/fetch 시 다시 거부). Windows 예약 장치 이름(`con`, `nul`, `com1`, …)은 Windows에서 거부됩니다. 비 UTF-8 파일 이름은 pack 시 타입 지정 오류로 거부됩니다.
- **심볼릭 링크**: 팩 안의 심볼릭 링크는 거부됩니다. 디렉터리 심볼릭 링크는 순회를 순환시키고, 파일 심볼릭 링크는 팩이 담지 않은 바이트를 해시하게 되기 때문입니다.
- **청크 크기**: `dist`는 1 GiB를 초과하는 청크를 거부하고, `fetch`도 그러한 표를 거부합니다 — 두 면은 같은 상한을 공유합니다(기본 64 MiB).
- **엔드포인트**: `fetch`는 평문 `http://`만 사용합니다 — TLS 없음, 리다이렉트 없음 — 그리고 퍼센트 인코딩 없이 파일 이름에서 요청 대상을 구성합니다. `%`가 포함된 이름은 원시 대상을 허용하는 HTTP 서버가 필요할 수 있습니다.
- **메타데이터 상한**: 길이 없이 가져오는 `chunks.json`/`SHA256SUMS` 본문은 64 MiB로 제한되고, 응답 헤더는 64 KiB로 제한됩니다.
- **Eval 텐서**: 각 텐서 윈도는 4 GiB로 제한됩니다. 오프셋/개수/형상(1차원 벡터의 원소 개수 포함)과 config 차원은 모두 엔진이 만들어지기 전에 타입 검사됩니다. Eval은 가중치 파일을 메모리에 적재하므로 그에 맞게 머신 크기를 정하십시오.
- **알 수 없는 플래그와 초과 인자는 모든 동사에서 거부됩니다**(종료 2). 따라서 `--anchro` 같은 오타는 조용한 UNANCHORED 실행이 아니라 오류입니다.
- **`fetch`에는 깨끗한 출력 디렉터리**와 dist 형태의 소스가 필요합니다(빠른 시작 참조). `dir:` 소스는 출력 디렉터리 자체이거나 그와 중첩되어서는 안 됩니다.
- **`pack`은 알 수 없는 매니페스트를 절대 덮어쓰지 않습니다**: 모델 매니페스트도 이 도구의 파일 면도 아닌 기존 `manifest.json`은 거부됩니다(잘린 모델 매니페스트가 바로 이 경로로 파괴되곤 했습니다).

---

## 11. 빌드와 테스트

이 저장소의 체크아웃에서 `cargo build --release`를 실행합니다. eval 러너는 형제  
[vidi-kernels](https://github.com/vidichain/vidi-kernels) 저장  
소의 두 crate, 즉 `vidi-kernels-ref`(CPU 참조 엔진)와 `pow2-pcg64`(시드  
→프롬프트 유도)에 의존하며, 이 소스 트리에서는 로컬 경로 의존성으로 해석됩니다. 단독으로도 이 저장소 옆에 형제 체크아웃을 두면 같은 방식으로 해석됩니다(ci는 형제를 릴리스 태그에 고정해 가져옵니다).

`cargo test -p vidi-models`는 단위 핀과 함께 통합 패밀리를 실행합니다: pack 결정  
성, 경로 집합 동등성, 중복 줄 거부, 앵커 처분, 바이너리 모드 sums, 적대적 청크 표, 심볼릭 링크  
사전 심기, HTTP 적대적 응답, eval 매니페스트/데이터셋 게이트.

---

## 12. 동반 저장소

[vidi-mine](https://github.com/vidichain/vidi-mine)이 이 팩을 소비  
합니다 — 그 `TN_PACK_DIR`은 이 도구의 `dist`/`fetch`가 생성한 팩 디렉터리를 가리킵  
니다. [vidi-node](https://github.com/vidichain/vidi-node)는 앵커가  
기록될 체인을 보유합니다(노드 면은 아직 `models_anchor`를 제공하지 않으므로 `--node`는  
현재 그 이유로 UNANCHORED를 보고합니다. `--anchor`가 오늘날 동작하는 운반체입니다).

테스트넷 토큰은 아무 가치가 없습니다.

## 라이선스

Apache-2.0 — [`LICENSE`](LICENSE) 참조.

**이 코드를 사용하는 경우**, Apache-2.0은 사용, 수정, 재배포를 허용합니다 — 폐쇄 소스 및  
상용 제품에서의 사용을 포함하며 — 자신의 변경 사항을 공개할 필요가 없습니다. 반대급부로, 저작자 표시를  
보이게 유지하십시오: 코드와 함께 [`LICENSE`](LICENSE)를 배포하고, 소스 파일의 저작권  
/SPDX 고지를 유지하며, 변경한 파일을 표시하십시오. 제품 UI나 마케팅에서 VIDI를 표기할 필요는 없  
습니다. 의무는 배포되는 코드에 붙습니다. 귀하의 제품이 공식인 것처럼 VIDI 이름이나 로고를 사용해서는  
안 됩니다.

# vidi-models — lançamentos verificáveis de pacotes de modelo

**Idiomas:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Linha de base da tradução: sincronizada com [README.md](README.md) em 2026-12-13; o texto canônico em inglês é a autoridade.

**Distribua pesos de modelo de forma verificável.** O trabalho de mineração do
VIDI é inferência real, então os mineradores baixam grandes pacotes de pesos — e
precisam conseguir provar que o pacote que baixaram é o pacote que foi
publicado. Este repositório é a ferramenta que torna isso possível: ele calcula o
hash de um pacote, publica um digest `SHA256SUMS`, entrega o fecho de runtime em
fragmentos à prova de interrupções e confere um pacote baixado contra uma
**âncora obtida fora do canal de download**. Os pesos **nunca são commitados no
git**; eles são distribuídos como artefatos de release.

---

## 1. O problema que ele resolve

Um pacote de modelo é um diretório de tensores, um manifesto e alguns arquivos
auxiliares — vários gigabytes. Duas coisas podem dar errado:

1. **Corrupção no transporte** — um byte invertido no fio, um download truncado,
   uma transferência retomada que emendou dois arquivos diferentes.
2. **Substituição** — o servidor de onde você baixou está comprometido e serve um
   pacote *diferente mas autoconsistente*.

O hashing sozinho corrige (1) mas não (2): se os arquivos, a lista de somas de
verificação e a tabela de fragmentos vêm todos do mesmo canal, uma fonte
maliciosa pode reescrever todos eles de forma coerente. A solução é um segundo
valor independente — uma **âncora** — que você obtém em outro lugar (da cadeia,
de um explorador, de uma nota de release assinada, do terminal de outro operador).
`vidi-models` transforma as duas verificações em um único comando.

### Dois níveis de confiança

| nível | o que prova | como |
|---|---|---|
| autoconsistente | os arquivos conferem com as somas que chegaram com eles | sempre verificado |
| autêntico | essas somas são as que foram publicadas | só com uma **âncora** correspondente |

`verify`/`fetch` **nunca afirmam autenticidade sem uma âncora**. Sem âncora eles
ainda executam todas as verificações locais, depois imprimem
`UNANCHORED — self-consistent only; <reason>` e saem com 0. Leia essa linha.

---

## 2. Conceitos

| termo | significado |
|---|---|
| **pack** | um diretório de arquivos a publicar (tensores, `manifest.json`, …) |
| **`SHA256SUMS`** | a lista de somas de verificação: uma linha `<sha256>  <path>` por arquivo, ordenada |
| **âncora** | o SHA-256 do **próprio arquivo** `SHA256SUMS` — o único valor que você precisa obter fora de banda |
| **fecho de runtime** | o subconjunto de um pacote que o minerador realmente lê (ver `dist`) |
| **dist** | produz uma distribuição de fecho de runtime (arquivos + tabela de fragmentos + metadados de release) |
| **fetch** | baixa uma dist em fragmentos retomáveis e depois verifica |
| **`models_anchor`** | o campo que a resposta `status` do nó vai acabar carregando (planejado; `--node` informa UNANCHORED até que seja lançado) |

A âncora é uma string de 64 caracteres hexadecimais. `anchor <dir>` a imprime;
`verify --anchor <hex>` e `fetch --anchor <hex>` a conferem.

---

## 3. Início rápido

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

`fetch` consome uma fonte **no formato de uma dist** (ele precisa de
`chunks.json` e `release-manifest.json`, ambos produzidos por `dist`). Baixe em um
diretório **novo e vazio**: qualquer arquivo remanescente que não esteja no
`SHA256SUMS` recebido faz a verificação final falhar como `UNLISTED file`.

---

## 4. Comandos

| comando | o que faz |
|---|---|
| `pack <dir>` | calcula o hash de cada arquivo sob `<dir>`, escreve `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | recalcula cada hash e compara; confere o digest das somas contra uma âncora externa; sai com 1 em qualquer falha |
| `anchor <dir>` | imprime o digest de `SHA256SUMS` (o valor reservado para a ancoragem na cadeia) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | executa o runner de eval do pacote sobre um dataset de sementes e imprime um recibo com o digest do resultado |
| `dist <src> <out>` | monta o fecho de runtime de `<src>` em `<out>` com uma tabela de fragmentos |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | download retomável por fragmentos (de `dir:` ou `http://`), depois verificação completa |

Notas:

- `pack` protege um `manifest.json` de **face de modelo** existente (um que carrega
  `weights`/`config`/`freqs_q`/`tied`): ele deixa o arquivo idêntico byte a byte e
  o lista nas somas. Em um pacote de arquivos simples, `manifest.json` é a própria
  saída desta ferramenta e é excluído do hashing, e então reescrito.
- `verify` aceita ambos os modos de linha do coreutils — texto (`hash␣␣path`, o que
  `pack` escreve) e binário (`hash␣*path`, o que alguns pacotes publicados trazem,
  opcionalmente com uma `\` inicial de builds do Windows). Os bytes do digest são
  os mesmos.
- `--chunk` em `fetch` deve ser igual ao `chunk_size` registrado em `chunks.json`;
  uma divergência é recusada antes de qualquer transferência (a tabela é a
  autoridade).
- O dataset de `eval` é uma semente por linha: 64 caracteres hex (sem diferenciar
  maiúsculas) ou um `u64` decimal; linhas em branco e comentários `#` são
  ignorados. `--config` entra no hash do recibo como fecho de reexecução; `--out`
  escreve o recibo em um arquivo.

---

## 5. Como `verify` decide

1. Lê `SHA256SUMS`; recusa qualquer linha cujo caminho não seja um caminho
   relativo simples (sem `..`, absoluto, bytes de controle, `\`, espaços, `?`/`#`),
   e recusa linhas duplicadas (um caminho repetido significa edição manual ou um
   empacotamento duplo).
2. Compara o conjunto de caminhos listados com os arquivos no disco — **arquivos
   faltando e arquivos não listados falham ambos**.
3. Recalcula o SHA-256 de cada arquivo listado e compara.
4. Confronta o digest de `SHA256SUMS` com metadados autoritativos quando presentes:
   `release-manifest.json` em uma face dist, senão `manifest.json` em uma face de
   arquivos.
5. Se uma âncora foi fornecida (`--anchor`, `VIDI_MODELS_ANCHOR`, ou o
   `status.models_anchor` do nó), exige que o digest das somas seja igual a ela —
   `ANCHOR MISMATCH` sai com 1. Caso contrário, imprime a disposição UNANCHORED.

Só o passo 5 transforma "o download é internamente consistente" em "este é o
release". Tudo antes dele pode ser forjado pelo canal.

---

## 6. Formatos de arquivo

`SHA256SUMS` (estável em bytes, a âncora cobre estes bytes exatos):

```
<64 lowercase hex>  <relative/path>\n
```

ordenado por caminho (barras normais), uma linha por arquivo, finais de linha
`\n`. Como a âncora é o SHA-256 dos bytes deste arquivo, **os finais de linha e a
ordenação fazem parte da âncora**: um arquivo de somas editado para CRLF deixa de
corresponder.

`manifest.json` (face de arquivos, escrito por `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — o mesmo formato, escrito por `dist`. `chunks.json`
(só dist) registra `chunk_size` e, por arquivo, seus `bytes`/`sha256` mais
`{off, len, sha256}` por fragmento. `chunks.json` são metadados de transferência:
não fazem parte das somas, mas cada fragmento que ele descreve é controlado por
hash durante o `fetch`, e a verificação final reconfere tudo contra o
`SHA256SUMS` ancorado.

O contrato completo em nível de byte (layout do diretório, regras de campo, modelo
de retomada e a árvore de decisão de verificação) está em
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Como o código está organizado (`crates/vidi-models/src/main.rs`)

| área | âncoras | responsabilidade |
|---|---|---|
| despacho de CLI | `main`, `dir_of` | roteamento de verbos; a face de uso sai com 2 |
| segurança de caminhos | `safe_rel` | um único portão para cada caminho de metadados: só relativo, sem traversal/absoluto/controle/separadores/nomes de dispositivo do Windows |
| núcleo pack/verify | `collect`, `sha256_file`, `write_sums`, `verify_dir` | varredura (links simbólicos recusados), hash, comparação tripla, confrontos |
| âncora | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | aquisição de âncora explícita/ENV/nó; divulgação UNANCHORED |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | montagem do fecho, tabela de fragmentos, GET HTTP por faixas limitado, retomada guiada por hash |
| runner de eval | `hex32`, `parse_seed_line`, `cmd_eval` | portões de manifesto tipados, forward de referência em CPU, digest do resultado |
| compartilhado | `die`, `hex`, testes | face tipada de saída 1; pins unitários |

O caminho de transferência é deliberadamente **só stdlib** (sem crate de cliente
HTTP): uma requisição pequena e limitada, leitura de cabeçalho/corpo em duas
fases e uma tabela de fragmentos validada antes que qualquer byte se mova.

---

## 8. Códigos de saída

| código | gatilho |
|---|---|
| 0 | sucesso — `verify OK` impresso (possivelmente com a disposição UNANCHORED) |
| 1 | qualquer falha operacional: IO/transporte, artefatos malformados, divergência de hash/âncora, fragmento corrompido, violação de tabela, impressão digital de tabela transcendental, build de pacote recusado |
| 2 | uso — comando desconhecido, argumento posicional faltando |
| 9 | hook de drill `VIDI_FETCH_DIE_AFTER_CHUNKS` (só builds de depuração; valor malformado ignorado) |

## 9. Variáveis de ambiente

| var | efeito |
|---|---|
| `VIDI_MODELS_ANCHOR` | âncora padrão para `verify`/`fetch` quando `--anchor` está ausente; deve ser 64 hex ou a execução morre |
| `VIDI_MODELS_CHUNK` | tamanho do fragmento de `dist` em bytes (padrão 64 MiB). **Não definido** → padrão; **definido mas não um inteiro positivo** → saída tipada 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | drill só de depuração: aborta após N fragmentos baixados (saída 9) |

---

## 10. Condições de contorno e limitações conhecidas

Leia isto antes de escrever automação em cima:

- **Nomes de arquivo**: caminhos com espaços, barras invertidas, `?`, `#`,
  caracteres de controle, formas absolutas ou segmentos `..` são recusados no
  momento do empacotamento (e de novo em verify/fetch). Nomes de dispositivo
  reservados do Windows (`con`, `nul`, `com1`, …) são recusados no Windows. Nomes
  de arquivo não UTF-8 são recusados no momento do empacotamento com um erro
  tipado.
- **Links simbólicos** em um pacote são recusados: um diretório com link
  simbólico faria a varredura entrar em loop e um arquivo com link simbólico faria
  hash de bytes que o pacote não carrega.
- **Tamanho do fragmento**: `dist` recusa um fragmento maior que 1 GiB, e `fetch`
  recusa tal tabela — as duas faces compartilham o mesmo teto (64 MiB por
  padrão).
- **Endpoints**: `fetch` fala apenas `http://` simples — sem TLS, sem
  redirecionamentos — e monta os alvos de requisição a partir dos nomes de arquivo
  sem codificação percentual. Nomes que contêm `%` podem precisar de um servidor
  HTTP que tolere alvos crus.
- **Limites de metadados**: corpos de `chunks.json`/`SHA256SUMS` baixados sem
  comprimento são limitados a 64 MiB; os cabeçalhos de resposta são limitados a
  64 KiB.
- **Tensores de eval**: cada janela de tensor é limitada a 4 GiB;
  offset/count/shape (incluindo o count de um vetor 1-D) e as dimensões da config
  são todos verificados por tipo antes de o motor ser construído. O eval carrega o
  arquivo de pesos na memória — dimensione a máquina de acordo.
- **Flags desconhecidas e argumentos excedentes são recusados** por todos os
  verbos (saída 2), então um erro de digitação como `--anchro` é um erro em vez de
  uma execução UNANCHORED silenciosa.
- **`fetch` precisa de um diretório de saída limpo** e uma fonte no formato de uma
  dist (ver Início rápido); uma fonte `dir:` não pode ser o próprio diretório de
  saída nem aninhar-se com ele.
- **`pack` nunca sobrescreve um manifesto desconhecido**: um `manifest.json`
  existente que não seja nem um manifesto de modelo nem a face de arquivos desta
  ferramenta é recusado (um manifesto de modelo truncado era destruído exatamente
  por este caminho).

---

## 11. Compilação e testes

`cargo build --release` em um checkout deste repositório. O runner de eval depende
de dois crates do repositório irmão
[vidi-kernels](https://github.com/vidichain/vidi-kernels) — `vidi-kernels-ref`
(motor de referência em CPU) e `pow2-pcg64` (derivação seed→prompt) — resolvidos
como dependências de caminho locais nesta árvore de código; um build autônomo os resolve da mesma forma quando o checkout do irmão está ao lado deste repositório (o ci o obtém fixado na sua tag de versão).

`cargo test -p vidi-models` executa os pins unitários mais as famílias de
integração: determinismo de pack, igualdade de conjuntos de caminhos, recusa de
linhas duplicadas, disposições de âncora, somas em modo binário, tabelas de
fragmentos hostis, pré-plantio de links simbólicos, respostas HTTP hostis e
portões de manifesto/dataset de eval.

---

## 12. Repositórios complementares

[vidi-mine](https://github.com/vidichain/vidi-mine) consome os pacotes — seu
`TN_PACK_DIR` aponta para um diretório de pacote produzido pelo `dist`/`fetch`
desta ferramenta. [vidi-node](https://github.com/vidichain/vidi-node) guarda a
cadeia na qual a âncora será registrada (a face do nó ainda não serve
`models_anchor`, então `--node` atualmente informa UNANCHORED com esse motivo;
`--anchor` é o portador que funciona hoje).

Os tokens da testnet não têm valor.

## Licença

Apache-2.0 — ver [`LICENSE`](LICENSE).

**Se você usar este código**, a Apache-2.0 permite usá-lo, modificá-lo e
redistribuí-lo — inclusive em produtos de código fechado e comerciais — sem
publicar suas próprias mudanças. Em troca, mantenha a atribuição visível:
distribua o [`LICENSE`](LICENSE) junto com o código, conserve os avisos de
copyright/SPDX nos arquivos-fonte e marque os arquivos que você alterou. Você não
precisa creditar o VIDI na interface ou no marketing do seu produto; a obrigação
recai sobre o código distribuído. Você não pode usar o nome ou o logo do VIDI como
se seu produto fosse oficial.

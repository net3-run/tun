# itun_bench

Suite de benchmarks de processamento de pacotes e desempenho ponta a ponta do `itun`.

Coleta uniformemente taxa de transferência, latência P50/P99 por unidade, RSS, contagens de troca de contexto e impressões digitais determinísticas de saída, funcionando tanto em dispositivos de memória sem privilégios quanto em dispositivos TUN reais para comparação com outras implementações.

Esta é uma ferramenta de uso interno no workspace, não publicada externamente. As entradas são `examples/bench.rs` e duas seções `[[bench]]` com `harness = false`.

## Avaliação de desempenho

${ ./bench.md }

## Uso básico

```sh
# Executar os dois conjuntos e saída em JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Testar apenas o processamento de pacotes
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Adicionar loopback TUN real; requer permissão para abrir /dev/net/tun, utun ou Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Também é possível executar um único harness diretamente:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Conjuntos

### Conjunto de processamento de pacotes

Não abre dispositivos; mede diretamente o caminho quente de `itun_pkt` e `itun_mux`.

| Cenário | Conteúdo | Unidade |
| --- | --- | --- |
| `ipv6_parse` | Analisar cabeçalhos IPv6 de comprimento fixo e filtrar por endereço de destino, misturando pacotes roteáveis, link-local e multicast | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Recalcular somas de verificação TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Agregação de recepção de segmentos da mesma stream em lote | `batch` |
| `gso_tcp` / `gso_udp` | Segmentação de envio de um superpacote | `split` |
| `mux_cache_hit` | Encaminhamento após acerto no cache de fluxo | `batch` |
| `mux_lpm_miss` | Após limpar o cache, usar correspondência de prefixo mais longo | `batch` |

### Conjunto ponta a ponta

O cenário padrão `serve_local` executa um loopback completo em um `MockTunPair`: a extremidade oposta injeta solicitações, a rede virtual troca endereços e portas antes de reenviar, e a extremidade oposta consome as respostas. Uma ida e volta cobre recepção de pacotes no dispositivo, filtragem, alocação de pool, distribuição na rede e envio no dispositivo.

`--real-tun` adiciona o cenário `real_tun`, executando o mesmo loopback em dispositivos reais:

- Linux: duas configurações, `itun+vnet_hdr` e `itun`.
- macOS: `itun` sobre `utun`.
- Windows: `itun` sobre Wintun.

Com o recurso `cmp` ativado, os cenários reais também executam uma linha de comparação com `tun-rs`.

### Metodologia de medição

Cada cenário primeiro calibra um lote de trabalho para que uma amostra se aproxime da janela-alvo, e então coleta 31 amostras.

Ambos os conjuntos contabilizam os bytes de payload efetivamente movimentados pelo dispositivo, permitindo comparação direta entre linhas de plataformas diferentes.

Cada linha relata:

- `p50_ns` / `p99_ns`: tempo mediano e percentil 99 por unidade de trabalho.
- `mpps` / `throughput_gbps`: derivados do número de pacotes e bytes da amostra mediana.
- `rss_kib`: memória residente de pico do processo.
- `sys_cnt` / `ctx_sw`: trocas de contexto voluntárias e não voluntárias; no Windows não há contagens equivalentes, e ambas as colunas são sempre zero.
- `parity`: impressão digital determinística da saída desse cenário.

As impressões digitais dos dois cenários ponta a ponta são extraídas dos bytes efetivamente retornados pelo dispositivo; portanto, pacotes incorretos alteram a impressão digital, e a ausência de resposta marca a linha como ignorada.

Linhas que não alcançaram o número-alvo de idas e voltas, falharam na abertura do dispositivo ou apresentaram erro durante a medição são marcadas integralmente como ignoradas e não participam da comparação de impressões digitais do relatório.

## Parâmetros de linha de comando

Os parâmetros em tempo de execução vêm após `--`:

- Argumentos posicionais `pkt`, `tun`, `all`: selecionam o conjunto, padrão `all`.
- `--json`: imprime um relatório em JSON na saída padrão, para parsing por scripts de coleta multi-host.
- `--real-tun`: adiciona cenários de dispositivos reais que exigem privilégios.
- `--sec <segundos>`: janela-alvo por amostra, faixa de `0.001` a `1.0`, padrão `0.05`.
- `--filter <substring>`: mantém apenas linhas cujo nome do cenário ou da implementação contenha a substring.
- `--bench`: flag que o Cargo passa a alvos com `harness = false`; o programa a ignora.

`--features cmp` é um recurso de compilação do Cargo, não um parâmetro em tempo de execução; ele compila a implementação de comparação `tun-rs` no binário.

Parâmetros desconhecidos são impressos no stderr e ignorados; scripts de envolvimento podem anexar seus próprios parâmetros sem interromper coletas de longa duração.

## Relatório JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "modelo de CPU"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

Os campos numéricos são apenas placeholders, não resultados de medição.

Descrição dos campos:

- `parity`: cobre apenas linhas não ignoradas no formato `cenário/implementação:impressão_digital_de_saída`, ordenado e em hash, independente do tempo de execução; portanto, hosts e builds diferentes produzem o mesmo valor desde que a saída seja idêntica.
- `meta`: sistema operacional, arquitetura, nível de paralelismo disponível e modelo de CPU detectado de forma melhor-possível.
- `unit`: número de execuções por unidade cronometrada, por exemplo, um pacote, um lote ou uma segmentação.
- `iter`: número de unidades por amostra.
- `skip`: quando não vazio, indica que a linha não foi medida; os demais campos numéricos são zero.

Linhas ignoradas não entram na impressão digital do relatório: uma falha de permissão ou dispositivo ocupado não equivale a incerteza de saída; o script de coleta compara separadamente quais cenários foram ignorados e o motivo.

## Coleta multi-host

O `bench/bench.js` compila nativamente e coleta dados em cada host, conforme a lista de hosts em `~/.config/action/bench.js`, grava os relatórios brutos em `bench/data/<host>.json`, valida os fingerprints entre hosts e depois envia os gráficos, além de renderizar a visão geral e os detalhes nos arquivos `i18n/zh/bench.md` e `bench/detail.md` de cada crate avaliado: `itun`, `itun_pkt`, `itun_mux`, `itun_bench`, bem como `itun_linux`, `itun_mac` e `itun_win`, correspondentes às linhas referentes a placas de rede reais.

```sh
./itun_bench/bench/bench.js                 # todos os hosts da lista
./itun_bench/bench/bench.js --local         # apenas o host local
./itun_bench/bench/bench.js --host n1,winyx # hosts especificados
./itun_bench/bench/bench.js --real-tun      # adiciona linhas de dispositivos reais e usa --features cmp
./itun_bench/bench/bench.js --render        # não coleta; re-renderiza a partir do cache
./itun_bench/bench/bench.js --offline       # mantém os links SVG existentes, não faz upload
./itun_bench/bench/bench.js --timeout 1800  # limite de tempo real por host, padrão 1800 s
```

A coleta grava via diretório de estagiamento; se um host falhar ou exceder o limite, o bom resultado anterior é preservado e nenhum arquivo parcialmente escrito é incluído no ciclo atual.

- Hosts com falha são removidos da junção do ciclo; os demais continuam com validação e renderização. Apenas quando nenhum host restar o ciclo inteiro é abortado.
- Compara o conjunto de linhas ignoradas, a impressão digital do relatório, as impressões digitais compartilhadas entre as famílias de loopback e de dispositivos reais, e as impressões digitais internas das linhas de dispositivos reais.
- `--render --offline` apenas lê o cache e regenera tabelas e gráficos.

## Dispositivos reais e comparação

Os cenários reais requerem permissão para abrir `/dev/net/tun` (Linux), `utun` (macOS) ou Wintun (Windows), e alteram as tabelas de endereçamento e roteamento do host. Recomenda-se executá-los em hosts dedicados ou namespaces isolados.

- O Linux geralmente requer `CAP_NET_ADMIN`, o macOS requer root e o Windows requer privilégios de administrador.
- Hosts sem permissão marcam as linhas reais como ignoradas, em vez de interromper o ciclo de coleta.
- No Windows, ambas as implementações resolvem `wintun.dll` por si mesmas; para uma localização não padrão, defina `ITUN_WINTUN_DLL` e o script de coleta a repassará ao ambiente de execução remoto.

A comparação com `tun-rs` só existe com o recurso `cmp` ativado. Usa os mesmos endereços IPv6, MTU e tráfego de loopback UDP; a metodologia de medição é idêntica às linhas de `itun`, permitindo leitura direta das linhas no mesmo host.

A visão geral desta suíte está em 「Avaliação de desempenho」, no início do documento; todos os cenários e os detalhes das placas de rede reais estão em 「Detalhes da avaliação de desempenho」, no final do documento; as seções correspondentes de cada crate são geradas a partir dos dados da mesma rodada.

## Testes

A aritmética mais propensa a erros silenciosos no relatório é coberta por `tests/`: interpolação P50/P99, conversão de taxas e exclusão de linhas ignoradas da impressão digital do relatório. Ative o recurso `test-util` e execute:

```sh
cargo test -p itun_bench --features test-util
```

## Detalhamento da avaliação de desempenho

${ ./bench/detail.md }

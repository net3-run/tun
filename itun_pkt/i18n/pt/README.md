# itun_pkt

Pool de pacotes, análise de cabeçalhos, filtragem de ruído, soma de verificação e engine de GRO/GSO para interface de rede virtual puramente IPv6.

O backend da plataforma o utiliza para transportar pacotes de entrada e saída, e a rede virtual o utiliza para implementar encapsulamento e segmentação; ambos os lados compartilham a mesma geometria de buffers, evitando mover ou zerar o payload em caminhos críticos.

Pool de memória de núcleo único baseado em [hio_buf](https://crates.io/crates/hio_buf), com alocação por níveis de blocos alinhados a página.

## Avaliação de desempenho

${ ./bench.md }

## Capacidades principais

### Buffers sem zeramento

`PktPool` restringe o `hio_buf::BufPool` aos quatro níveis de tamanho necessários para pacotes, completando a alocação em uma única chamada a `alloc_one`.

`PktBuf` registra o início, o comprimento e o intervalo inicializado `init_lo..init_hi` do payload. Novos blocos não são zerados; apenas quando a API precisa expor bytes não inicializados como `&[u8]` as fronteiras correspondentes são preenchidas, permitindo que o caminho de recebimento de pacotes não gere nenhum tráfego de zeramento.

Reserva de cabeçalho e cauda são ambas offsets de ponteiro: edições com `push_head` / `pull_head` e `push_tail` / `pull_tail` não movem o payload; `spare_head_mut` e `spare_tail_mut` escrevem diretamente na área de reserva antes do commit.

Reserva padrão de cabeçalho de 128 bytes, reserva de cauda de 32 bytes, com 64 slots pré-alocados por lote. `block_byte` retorna o tamanho do bloco do pool no qual a geometria dada se encaixa, `block_cap` retorna a capacidade de payload do mesmo bloco após descontar as reservas de cabeçalho e cauda, `cfg_fits_block` verifica se a geometria de recebimento cabe no maior bloco do pool (incluindo o cabeçalho fixo IPv6) e `max_block_byte` fornece o limite superior do bloco do pool.

### Análise e filtragem

`Ipv6View::parse` faz uma verificação de limites no cabeçalho IPv6 de tamanho fixo e recorta a view conforme o comprimento de payload declarado no cabeçalho; retorna `None` quando a versão não é 6 ou o comprimento declarado excede o buffer.

`flow_hash` faz hash apenas dos campos que não variam por pacote individual: rótulo de fluxo, endereços de origem/destino, próximo cabeçalho e portas TCP/UDP/SCTP imediatamente após o cabeçalho fixo. Comprimento de payload, classe de tráfego e número de saltos não participam, de modo que pacotes de diferentes tamanhos do mesmo fluxo caem na mesma fila.

A leitura de portas exige que o cabeçalho da camada de transporte esteja imediatamente após o cabeçalho fixo; com cabeçalhos estendidos, `src_port` e `dst_port` retornam `None`, sem percorrer cabeçalhos.

`should_keep` filtra apenas pelo endereço de destino, pois é ele que determina se o pacote é destinado a este host. `FilterCfg::strict` descarta simultaneamente `fe80::/10` e `ff00::/8`; pacotes não-IPv6 são sempre descartados.

### Identidade de fluxo

`FlowKey` é a identidade de fluxo compartilhada entre GRO e mux. `FlowKey::new(src, dst)` constrói uma chave contendo apenas o par de endereços a partir de dois endereços `u128`; `addr_hash` retorna o hash do par de endereços, usado pelo cache de fluxo do mux para selecionar grupos. Os campos pertencem à implementação interna e não fazem parte da interface pública.

### Soma de verificação

A implementação da soma de verificação segue o RFC 1071, somando palavras de 32 bits em endian nativo em 8 canais paralelos de acumulação `u64` e depois dobrando em 16 bits, evitando cadeias longas de dependência e facilitando a vetorização automática.

- `inet_csum` acumula um trecho de bytes na soma inicial fornecida pelo chamador.
- `ipv6_pseudo_sum` acumula o pseudo-cabeçalho IPv6; `compute_partial_csum` retorna a soma parcial que um dispositivo de offload pode retomar diretamente.
- `fill_l4_csum` aceita pacotes TCP/UDP com IPv6 de tamanho fixo, zera o campo de soma de verificação in-place e escreve o valor completo; retorna `false` sem alterar o pacote quando o cabeçalho está truncado, o campo de comprimento é inconsistente ou o protocolo não é suportado.
- Quando o resultado calculado é 0, escreve-se `0xffff`, para evitar que a ponta oposta interprete um campo zero como "soma de verificação desabilitada".

### Agregação de recebimento

`GroTable::coalesce` mescla linearmente segmentos do mesmo fluxo por sexta-tupla (incluindo `NetId`) dentro de um lote, preservando a ordem original dos pacotes sobreviventes e retornando a quantidade de segmentos mesclados.

Apenas segmentos TCP ACK com dados são mesclados; handshakes, desmontagem de conexão e segmentos com outros flags não participam. UDP não é mesclado por padrão; `coalesce_with(batch, true)` o ativa, destinado a caminhos de envio com offload de segmentação UDP negociado.

A agregação respeita o limite de 16 bits de comprimento de payload do IPv6 e o limite de bloco do pool: ao exceder, a agregação atual termina e os segmentos seguintes se tornam novas cabeças de agregação. Cada agregação modificada recalcula a soma de verificação da camada de transporte apenas uma vez, ao final do lote; pacotes não modificados mantêm sua soma de verificação original.

`UDP_GSO_SEG_MAX` é o limite de segmentos que o kernel aceita em um único super-pacote GSO de UDP (em kernels antigos, 64); a agregação no lado de envio não deve ultrapassá-lo.

### Segmentação de envio

`gso_split` divide um super-pacote TCP/UDP conforme `PktMeta::gso_size` e os acrescenta ao lote de saída; o último segmento recebe os bytes restantes. Cada segmento herda `net_id` e `flow_hash` do pacote de origem e limpa o descritor GSO. `gso_split_with` permite especificar reservas de cabeçalho e cauda por segmento, para que a fila cumpra suas próprias promessas de geometria.

`GSO_SEG_MAX` limita o número de segmentos expandidos por chamada, evitando que um `gso_size` extremamente pequeno estoure um pacote em dezenas de milhares de alocações. Um super-pacote com payload zero ainda gera um pacote comum. Segmentos TCP incrementam o número de sequência e preservam `FIN`/`PSH` apenas no último segmento; o primeiro segmento preserva `CWR`.

Em caso de falha na segmentação, os segmentos iniciais já anexados ao lote de saída permanecem; o chamador deve reverter ou descartar o lote, sem enviar produtos parciais para a rede.

`wire_ready` reescreve todo o lote para a forma que um dispositivo sem offload pode enviar diretamente à rede: super-pacotes são substituídos por seus segmentos na ordem original, e somas de verificação pendentes são completadas in-place. Pacotes que não podem ser reescritos são removidos do lote, em vez de falhar o lote inteiro, pois cada pacote restante deve ser passável para a rede como está. Quando não há pacotes de offload no lote, apenas uma verificação de descritor é feita, sem tocar nos dados.

### Ferramentas de teste

A funcionalidade `test-util` fornece construtores de pacotes `udp6`, `udp6_flow` e `tcp6` com soma de verificação correta, além de `echo_swap`, que troca endereços e portas e recalcula a soma de verificação; disponíveis para testes, exemplos e suítes de benchmark.

## Uso

O fluxo abaixo é consistente com `examples/pkt_pool.rs`: alocar um pacote do pool, escrever o payload IPv6/UDP, analisar o cabeçalho e completar a soma de verificação.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("não é um pacote IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // O campo de soma de verificação é originalmente zero; fill_l4_csum o completa in-place.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("falha no cálculo da soma de verificação".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interface

### `PktPool::alloc_one`

Seleciona o menor nível de tamanho disponível conforme `headroom + tailroom + cap` e aloca um pacote vazio. Retorna `NoSpace` quando os três são zero, a soma transborda ou nenhum nível comporta a geometria. O nível de tamanho pode ser maior que o solicitado; o excedente é incorporado à reserva de cauda.

### `PktBuf::rx_buf_mut`

Retorna uma janela gravável de `head - prefix` até o fim do bloco; os bytes permanecem em estado "possivelmente não inicializado". O backend posiciona o ponteiro de leitura do kernel diretamente nesta janela, sem zerar antes.

### `PktBuf::commit_rx`

Após o retorno de uma chamada de recebimento, commita os `total` bytes efetivamente gravados como payload e avança o início em `prefix`. Este é um método `unsafe`: quando retorna `true`, o kernel deve ter inicializado os primeiros `total` bytes dessa janela.

### `PktBuf::put_payload`

Anexa um trecho de bytes ao final do payload, escrevendo diretamente na região de destino sem zerar previamente. Retorna `false` e o pacote permanece inalterado quando há espaço insuficiente.

### `PktBatch`

`new` pré-aloca um lote de slots; `with_capacity` define a capacidade customizada; `drain` e `drain_prefix` preservam o vetor subjacente e limpam os elementos; `retain` retém in-place apenas os pacotes que atendem à condição. O lote também implementa `TunBatch`, permitindo que `alloc_one` aloque diretamente do pool ao qual pertence.

### `Ipv6View::parse`

Analisa o cabeçalho IPv6 de tamanho fixo e valida o comprimento de payload declarado. A view retornada empresta o prefixo do pacote; leituras e gravações subsequentes devem encerrar o empréstimo o mais cedo possível.

### `Ipv6View::should_keep`

Determina a retenção com base no endereço de destino. Equivalente ao `should_keep(pkt, cfg)` independente, que é apenas a composição de análise e verificação.

### `Ipv6View::flow_hash`

Retorna o hash de fluxo, usado para seleção de fila e manutenção de afinidade de fluxo. Cabeçalhos estendidos não geram erro; a parte de portas é simplesmente tratada como ilegível.

### `FlowKey`

Identidade de fluxo compartilhada entre GRO e mux. `FlowKey::new(src, dst)` constrói uma chave contendo apenas o par de endereços a partir de dois endereços `u128`; `addr_hash` retorna o hash do par de endereços, usado pelo cache de fluxo do mux para seleção de buckets. Os campos são implementação interna e não pertencem à interface pública.

### `fill_l4_csum`

Completa a soma de verificação para pacotes TCP/UDP com IPv6 de tamanho fixo. Aceita apenas cabeçalhos de camada de transporte que este crate possa decodificar completamente; outros protocolos ou pacotes malformados retornam `false`.

### `GroTable::coalesce`

Agrega in-place e retorna a quantidade mesclada. `coalesce_with(batch, udp)` controla se UDP é mesclado; caminhos de envio sem offload de segmentação UDP negociado devem passar `false`.

### `gso_split` / `gso_split_with`

Divide o super-pacote conforme o descritor e acrescenta ao lote de saída. Usa por padrão reservas de 128/32 bytes; quando a fila compromete outra geometria, use `gso_split_with`.

### `GSO_SEG_MAX`

Limite de segmentos expandidos por chamada única de `gso_split`, fixado em 2048.

### `wire_ready`

Reescreve todos os pacotes com GSO ou soma de verificação pendente no lote como pacotes comuns prontos para envio direto à rede. Sem pacotes de offload, o overhead é apenas uma verificação de descritor por pacote.

### Funções auxiliares de soma de verificação

- `inet_csum(data, initial)`: acumula um trecho de bytes conforme o RFC 1071 na soma inicial de 64 bits do chamador.
- `csum_fold(acc)`: dobra o acumulador de 64 bits em uma soma de complemento de 16 bits.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: soma parcial do pseudo-cabeçalho IPv6.
- `compute_partial_csum(...)`: retorna a semente de soma de verificação que um dispositivo de offload pode retomar diretamente.

### Constantes de protocolo

`IPV6_HDR_LEN` é 40; `PROTO_TCP`, `PROTO_UDP` e `PROTO_ICMPV6` são respectivamente 6, 17 e 58, usados para construção e análise de pacotes.

### Funções auxiliares de geometria e filtragem

- `block_byte(headroom, tailroom, mtu)`: retorna o número de bytes do bloco do pool correspondente à geometria; retorna `None` quando não cabe.
- `block_cap(headroom, tailroom, mtu)`: retorna a capacidade de payload do bloco do pool após descontar as reservas de cabeçalho e cauda; retorna `None` quando não cabe.
- `cfg_fits_block(headroom, tailroom, mtu)`: verifica se a geometria de recebimento cabe no maior bloco do pool, já considerando o cabeçalho IPv6 de tamanho fixo.
- `max_block_byte()`: limite superior do bloco do pool.
- `should_keep(pkt, cfg)`: analisa e determina se um pacote deve ser mantido; `FilterCfg::strict()` descarta endereços de destino link-local e multicast.

### Construtores de teste

A funcionalidade `test-util` exporta `udp6`, `udp6_flow`, `tcp6` e `echo_swap`. Eles geram pacotes com soma de verificação correta, para reuso em testes, exemplos e suítes de benchmark, sem entrar em builds de release.

## Dependências

- [itun_trait](https://crates.io/crates/itun_trait): contrato de pacotes e lotes, `PktMeta` e `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): pool de blocos alinhados a página com níveis de tamanho.
- [ihash](https://crates.io/crates/ihash): hash de fluxo.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }

# itun_mac

macOS `utun` transmissão e recepção vetorial em lote e backend de controle nativo BSD.

Via XNU `recvmsg_x` / `sendmsg_x`, uma única chamada de sistema move até 64 pacotes de dados, e duas seções de `iovec` separam o cabeçalho de 4 bytes da família de protocolo do payload IPv6; o caminho de recepção não move nem zera o payload.

O plano de controle usa diretamente `ioctl` BSD e mensagens de rota `PF_ROUTE`, sem iniciar processos `ifconfig` ou `route`.

## Avaliação de desempenho

${ ./bench.md }

## Capacidades principais

### Transmissão e recepção em lote

Um único socket de controle `utun` é uma única fila, independentemente do número de filas configuradas; quando se necessita de multicore, a camada superior faz o fan-out por hash de fluxo em uma única fila.

`MacTunQueue` detecta os símbolos privados `recvmsg_x` e `sendmsg_x` na abertura:

- Quando os símbolos estão disponíveis, uma única chamada move até 64 pacotes.
- Quando o sandbox oculta os símbolos, faz-se fallback automático para `recvmsg` / `sendmsg` por pacote.

Os slots de recepção pré-alocam pacotes do pool; o segundo iovec aponta diretamente para o payload do pacote, e o primeiro para uma área scratch de 4 bytes da família de protocolo. Após a escrita do kernel, apenas o comprimento real é submetido, sem cópia e sem zeramento.

Na transmissão, cada slot restaura a marca de família IPv6 e envia em duas seções de iovec; um ciclo de recepção sobrescreve esses slots scratch, portanto cada transmissão reescreve.

Filas vazias ficam suspensas aguardando a prontidão do kqueue via `hio`; filas que acabaram de receber pacotes fazem algumas tentativas imediatas antes de suspender. Sem o runtime `hio`, retorna `NotSupported`.

O comprimento máximo de quadro que um slot de recepção comporta é determinado pelo bloco do pool menos as reservas de cabeçalho e rodapé; assim, `mtu_bound` pode ser menor que o tamanho do bloco; quadros que excedem o limite não são recebidos.

### Plano de controle

`MacTunCtl` gerencia a ativação/desativação da interface, MTU, endereços IPv6 e rotas:

- Flags da interface e MTU usam `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Endereços usam `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, com `IN6_IFF_NODAD` na adição.
- Rotas usam `RTM_ADD` / `RTM_DELETE` no socket `PF_ROUTE`.

Ao trocar o prefixo do endereço, primeiro se remove a forma antiga e depois se adiciona a nova, pois o Darwin aceita um segundo alias mas mantém a máscara antiga. A remoção do endereço não reescreve a linha de rota do kernel, apenas limpa a fonte preferida que o ancora na snapshot: o kernel mantém a linha e o sistema escolhe outro endereço-fonte; reescrever pode até remover a rota.

Ao trocar o prefixo do endereço, a rota que o ancora é capturada primeiro e reinstalada após o endereço ser re-adicionado:

- Falha na remoção: a snapshot é alterada para a forma sem fonte.
- Remoção bem-sucedida, mas falha na re-adição com fonte: tenta-se re-adicionar uma rota sem fonte para evitar um buraco negro no destino; apenas se essa fallback também falhar, a entrada é removida da snapshot.

A snapshot de rotas mantém apenas uma entrada por prefixo de destino, pois o socket de rota faz correspondência por destino mais máscara. `EEXIST` na adição indica que já existe rota com esse prefixo, mas não é garantido que foi instalada por este handle, portanto não é registrada na snapshot; a remoção só envia destinos registrados na snapshot, evitando a remoção acidental de rotas do próprio host.

## Uso

`utun` tem o nome da unidade alocado pelo kernel, portanto primeiro se abre a fila para obter o nome e depois se passa o nome, MTU e o limite superior que a fila suporta ao plano de controle:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // O plano de controle aplica primeiro o MTU e sobe a interface.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

A transmissão e recepção de pacotes segue o mesmo padrão dos outros backends:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Permissões

Criar o socket de controle `utun`, modificar flags da interface e MTU, adicionar/remover endereços e rotas requer permissão de root.

Sem permissão suficiente, o erro é mapeado para `TunError::PermissionDenied`. O crate não eleva privilégios por conta própria; quando for necessário executar como serviço de sistema ou elevar privilégios, pode-se usar [elev](https://crates.io/crates/elev) em conjunto com o recurso `hot` do `itun`.

## Interface

### `MacTunQueue::open`

Abre uma fila `utun` conforme `TunCfg`. Nome vazio ou `utun` deixa o kernel alocar a unidade; `utun<N>` solicita uma unidade específica. Erro é retornado quando a configuração é inválida, a geometria de recepção não cabe no bloco do pool, ou a configuração do socket falha; falha no ajuste de buffers não impede a abertura.

### `MacTunQueue::name`

Retorna o nome da interface alocado pelo kernel.

### `MacTunQueue::mtu_bound`

Retorna o MTU máximo que pode ser recebido dado o bloco do pool e as reservas atuais. O plano de controle usa isso para rejeitar MTUs que seriam truncados na recepção.

### `MacTunCtl::open`

Abre o plano de controle, aplica o MTU e sobe a interface. `max_mtu` geralmente recebe `queue.mtu_bound()`; MTU abaixo do mínimo IPv6 retorna `InvalidMtu`, acima do limite retorna `NoSpace`.

### Implementação de `TunCtl` em `MacTunCtl`

Fornece `name`, `if_idx`, `mtu`, `set_mtu`, adição/remoção de endereços e rotas e leitura de volta. A remoção de endereços e rotas é idempotente; rotas são correspondidas por destino.

## Dependências

- [itun_trait](https://crates.io/crates/itun_trait): tipos de fila, plano de controle e endereço.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, análise IPv6, soma de verificação e fragmentação.
- [hio](https://atomgit.com/net3/hio): espera de prontidão via kqueue, fornecida pelo recurso `watch`.
- [libc](https://crates.io/crates/libc): sockets de controle Darwin, ioctl e mensagens de rota.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }

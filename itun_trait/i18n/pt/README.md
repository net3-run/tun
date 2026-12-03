# itun_trait

Camada de contrato do plano de dados e do plano de controle de uma NIC virtual IPv6 pura.

Backends de plataforma, mecanismos de processamento de pacotes e redes virtuais superiores dependem apenas dos tipos e traits definidos aqui, portanto cada camada precisa ser implementada uma única vez e não precisa saber se a camada subjacente é Linux TUN, macOS `utun`, Wintun ou um dispositivo simulado em memória.

Este crate não possui dispositivos, buffers nem runtime, e também não especifica como a rede virtual endereça o peer.

Todos os métodos assíncronos retornam `impl Future` puro, com lista de captura explícita `use<..>`, sem `dyn`, futures boxed ou restrições `Send`: o runtime atribui núcleos exclusivos por thread, e um future pode manter empréstimos `!Send` durante toda a sua execução.

## Capacidades principais

### Pacotes e lotes zero-copy

`TunPkt` reserva um trecho gravável antes e depois do payload: cabeçalhos de encapsulamento, nonce AEAD e tags de autenticação são lidos e gravados in-place, e os bytes do payload não são movidos.

`TunBatch` carrega pacotes na ordem de chegada e reutiliza o vetor subjacente; o caminho de envio chama diretamente `alloc_one` para alocar do pool ao qual o lote pertence, sem tocar no pool em si.

### Filas assíncronas

`TunQueue` oferece envio e recebimento em lote. O recebimento anexa ao lote fornecido pelo chamador e retorna a quantidade adicionada nesta chamada; `Ok(0)` indica que não há pacotes no momento. Cancelar o future de recebimento deve deixar o lote intacto, pois o runtime o coloca em corrida com o sinal de desligamento.

O envio retorna o número de entradas iniciais realmente consumidas pelo dispositivo; as entradas restantes ficam para a próxima rodada. O backend pode mesclar pacotes do mesmo fluxo, portanto esse número pode ser menor que o de pacotes passados. Uma falha de envio pode já ter consumido parcialmente; o chamador só pode descartar o lote inteiro e não pode tentar novamente, para evitar duplicação no link.

### Plano de controle

`TunCtl` é um handle síncrono no núcleo do dispositivo; `CtlSink` é um ponto de submissão assíncrona que pode ser mantido em qualquer núcleo; `CtlCmd` é o conjunto de comandos compartilhado pelos dois: adicionar/remover endereços, adicionar/remover rotas, sincronizar a tabela inteira e ajustar a MTU.

- Um endereço retém apenas uma forma de prefixo; a exclusão atua pela identidade do endereço, e uma entrada que já não existe é considerada sucesso.
- Um prefixo de destino gerenciado retém apenas uma rota; a exclusão atua pela identidade, e a ausência também é considerada sucesso.
- Linhas criadas pelo próprio sistema não são removidas por exclusões derivadas do snapshot; adições e remoções comuns também não reescrevem linhas do sistema.
- `sync_addr_li` e `sync_route_li` são a reconciliação da máquina inteira: comparam por endereço ou prefixo de destino e enviam apenas as diferenças. Quando o mesmo endereço aparece repetido, a última grafia prevalece; trocar de prefixo é uma exclusão mais uma adição.
- Ambos os lados da comparação de rotas passam por `norm_route`. A implementação padrão mascara o prefixo de destino para o endereço de rede e converte a origem preferencial não especificada em `None`; o Linux adicionalmente converte a metric `0` na prioridade padrão do kernel `1024`, portanto `metric: 0` no Linux significa prioridade padrão, não curinga. A implementação deve ser idempotente e fazer `add_route`, `del_route` e `route_li` usarem a mesma forma.

### Snapshot do plano de controle

`CtlCache` mantém os endereços e rotas instalados em um dispositivo, para que `TunCtl::addr_li` e `TunCtl::route_li` não precisem ler o kernel a cada chamada.

Ele mantém apenas o snapshot e as regras de identidade; chamadas de sistema, idempotência de errno e formas normalizadas de cada plataforma ficam no backend:

- Um endereço retém apenas uma forma de prefixo; a exclusão atua pela identidade do endereço, removendo todas as formas de prefixo desse endereço.
- Por padrão, um prefixo de destino retém apenas uma rota; no Linux, as rotas gerenciadas são diferenciadas por prefixo de destino mais metric; no macOS, no Windows e em dispositivos simulados, a deduplicação é feita pelo prefixo de destino.
- Ao substituir pela tabela inteira do kernel, apenas itens completamente duplicados são removidos, portanto rotas do kernel com o mesmo destino e múltiplas metrics ainda ficam visíveis até que o backend exclua as linhas antigas.
- Após a exclusão de um endereço, as rotas fixadas nele têm apenas a origem preferencial limpa; a linha em si é mantida.

### Ciclo de vida da rede virtual

`Vnet` define quatro fases: anexação, recebimento de pacotes, polling de envio e desanexação. O handle de controle é passado por chamada em vez de ser armazenado na rede; portanto, a rede não pode manter handles que sobrevivam ao tempo de vida do dispositivo.

Os valores de reserva de cabeçalho, reserva de cauda e MTU declarados por `VnetSpec` só podem ser menores ou iguais aos valores configurados em `TunCfg`. A geometria do buffer de recebimento é determinada pelo dispositivo; `run_pinned` rejeita declarações mais amplas antes de abrir o dispositivo, e `serve_local` não tem `TunCfg` para comparar, ficando a cargo do chamador.

### Descrição de pacote e tipos de endereço

`PktMeta` tem tamanho fixo de no máximo 16 bytes e carrega hash de fluxo, `NetId`, tamanho de segmento GSO, posição e estado do checksum. Pacotes GSO têm três estados: sem offload e checksum completo, sem offload mas checksum pendente, e com offload de segmentação; com offload, o slot do checksum é derivado do tipo de offload, e `needs_csum` deixa de ser autoritativo.

`Ipv6Cidr` mantém os bits de host no momento da construção, porque a declaração de endereço deve ser enviada ao kernel como está; apenas `network` e `Ipv6Route::masked` tratam a rede mascarada como identidade. `is_claimable` verifica apenas o endereço e rejeita endereços link-local, multicast, loopback e não especificados; o comprimento do prefixo é julgado pelo chamador, e o backend retorna `NotSupported` de forma uniforme para essas declarações.

O `pref_src` de `Ipv6Route` tem efeito no Linux e no macOS; as linhas de encaminhamento do Windows não têm esse campo e ele participa apenas da diferença de cache; `metric` tem efeito no Linux e no Windows; as mensagens de rota do macOS não têm esse campo, e ele igualmente participa apenas da diferença de cache.

Os valores padrão de `TunCfg` já permitem abrir diretamente uma NIC IPv6 de fila única: MTU 1500, reserva de cabeçalho de 128 bytes, reserva de cauda de 32 bytes, filtragem de ruído link-local e multicast, e `vnet_hdr` habilitado. O nome é limitado a letras, dígitos, `_`, `-` e `.`, com no máximo 15 bytes, e não pode terminar com ponto ou espaço.

## Implementação mínima

Implemente uma rede que apenas limpa o lote de recebimento e declara um endereço na anexação:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Na anexação, grava o endereço IPv6 virtual; uma falha encerra esta execução.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // O lote é reutilizado; se a rede quiser reter pacotes, deve copiá-los para fora.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Retorna 0 quando não há pacotes pendentes para envio; o caminho de envio espera o próximo evento do dispositivo para fazer novo polling.
    Ok(0)
  }
}
```

## Interface

### `Vnet`

Ponto de entrada único para o ciclo de vida da rede. `on_attach` e `on_detach` são bem-sucedidos por padrão; `on_tun_rx` e `poll_tun_tx` devem ser implementados. O runtime faz polling concorrente do recebimento e de `poll_tun_tx`; se o recebimento terminar primeiro, o future de envio é descartado, portanto a rede pode colocar pacotes no lote antecipadamente, mas cada pacote já colocado no lote deve poder ser enviado individualmente.

### `VnetSpec`

Declara a reserva de cabeçalho, a reserva de cauda e o comprimento máximo de pacote necessários pela rede. Os valores padrão coincidem com `TunCfg`.

### `TunQueue`

Fila do dispositivo. `recv_batch` só pode ser cancelado durante a fase de espera por pacotes; `send_batch` não garante segurança a cancelamento e só é descartado durante a desmontagem do dispositivo.

### `TunCtl`

Handle de controle síncrono. `apply_cmd` despacha `CtlCmd` para métodos concretos; `sync_addr_li` e `sync_route_li` fornecem reconciliação por diferença mínima; `norm_route` define a forma com que o dispositivo armazena rotas.

### `CtlSink`

Ponto de submissão de controle assíncrono. `submit` submete um comando e completa depois que o dispositivo o aplica; os demais métodos são atalhos para as operações de mesmo nome em `TunCtl`. A sincronização da tabela inteira também é uma reconciliação do dispositivo inteiro; quando várias redes compartilham um dispositivo, deve-se adicionar e remover item por item.

### `CtlCache`

Snapshot de endereços e rotas compartilhado pelos backends. `addr_li` / `route_li` retornam listas somente leitura, ordenadas e sem duplicatas; `replace_addr_li` / `replace_route_li` substituem pela tabela inteira do kernel; `record_addr` / `forget_addr` mantêm uma forma de prefixo por identidade de endereço; `addr` obtém a primeira forma desse endereço; `contains_addr` verifica se a forma exata existe; `record_route` / `forget_route` mantêm uma rota por prefixo de destino; `record_route_at` / `forget_route_at` servem ao Linux para manter por prefixo de destino mais metric; `route_other_metric` procura linhas antigas com o mesmo destino e outra metric; `clear_pref_src` limpa a origem preferencial das rotas fixadas após a exclusão de um endereço. Chamadas de sistema e tratamento de errno não fazem parte deste tipo.

### `CtlCmd`

Enumeração de comandos de controle: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Interface de edição in-place da cabeça e da cauda de um pacote. Cada operação ou tem sucesso, ou mantém o pacote inalterado: quando a reserva é insuficiente, retorna `false` ou `None`, sem truncar o payload.

### `TunBatch`

Contêiner de lote ordenado: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` é usado para remover os pacotes iniciais já recebidos pelo dispositivo.

### `TunCfg`

Configuração do dispositivo. `validate` verifica, antes de abrir, a MTU mínima, se o número de filas é diferente de zero e a validade do nome da interface; a plataforma ainda pode rejeitar valores aceitos por este tipo, e isso é reportado pelo backend concreto.

### `Ipv6Cidr`

Endereço mais comprimento de prefixo. Suporta `FromStr`: um endereço sem prefixo é interpretado como `/128`, e `addr/prefix` é interpretado como o prefixo correspondente; um prefixo maior que 128 retorna `InvalidCidr`. `is_claimable` determina se o endereço pode ser declarado.

### `Ipv6Route`

Prefixo de destino, origem preferencial e metric. `masked` mascara o destino para o endereço de rede e converte a origem preferencial não especificada em `None`.

### `NetId`

Identificador de rede virtual que entra em `PktMeta` junto com o pacote, permitindo ao classificador distinguir redes sem analisar o payload repetidamente.

### `TunError`

Erro unificado do contrato. O backend mapeia falhas do sistema operacional para variantes semânticas como `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; erros não classificáveis são mantidos como `Io`.

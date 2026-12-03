# itun_win

Backend de controle do Windows Wintun com anéis de memória compartilhada e IP Helper.

Carrega dinamicamente `wintun.dll`, conecta o evento de leitura ao mecanismo de pacotes de espera IOCP do `hio` e realiza uma cópia necessária entre o anel compartilhado e o pacote do pool.

O plano de controle chama o IP Helper por LUID da interface, configura a MTU, desativa a detecção de endereço duplicado e gerencia endereços IPv6 e rotas.

## Avaliação de desempenho

${ ./bench.md }

## Capacidades principais

### Vinculação dinâmica do Wintun

`Wintun` carrega a biblioteca e resolve todos os pontos de entrada no primeiro uso; o caminho quente apenas chama ponteiros de função.

Ordem de carregamento padrão:

1. Caminho especificado pela variável de ambiente `ITUN_WINTUN_DLL`.
2. `wintun.dll` no mesmo diretório do executável.
3. Ordem de busca padrão do sistema.

As duas primeiras etapas são executadas primeiro para evitar que entradas maliciosas em `PATH` sequestrem a DLL por meio de um nome de arquivo simples; quando for necessário evitar completamente a busca padrão, a implantação deve definir a variável de ambiente ou colocar a DLL ao lado do executável.

Se já existir um adaptador com o mesmo nome, ele é aberto diretamente; caso contrário, é criado; o GUID do adaptador é derivado do nome, e a identidade permanece estável após reinicializações.

O Wintun tem apenas um par de anéis compartilhados por adaptador, portanto, independentemente do valor configurado em `queue_cnt`, apenas uma fila é aberta; a distribuição entre vários núcleos é feita pela camada superior por hash de fluxo. Apenas uma sessão é permitida por adaptador; se um adaptador com o mesmo nome for aberto por outro processo, retorna `AlreadyExists`.

### Recebimento de pacotes

`WinTunQueue` obtém pacotes do anel de recepção, analisa e filtra IPv6, copia para o pacote do pool e então libera imediatamente o slot do anel.

Quando o anel está vazio, o evento read-wait da sessão é entregue à ponte de pacotes de espera IOCP do `hio`, sem ocupar uma thread de polling. Eventos síncronos não informam desconexão nem erro, então a espera tem um limite de 1 segundo; o próximo recebimento converte o adaptador desaparecido em `ERROR_HANDLE_EOF` e não fica suspenso permanentemente.

Cada recebimento processa no máximo 64 rodadas, para evitar que uma tempestade de filtragem ocupe um núcleo inteiro; só espera se ainda não tiver obtido pacotes na rodada atual; se já obtiver pacotes, retorna imediatamente ao chamador.

### Envio de pacotes

O Wintun não tem offload de segmentação nem de checksum; antes do envio, usa primeiro `wire_ready` para dividir o superpacote GSO em segmentos normais e completar os checksums.

Em seguida, reserva um slot do anel de envio para cada pacote, copia a carga útil e submete:

- Quando o anel está cheio, cede a execução algumas vezes para dar tempo de a thread do adaptador esvaziá-lo.
- Se ainda estiver cheio, mantém os pacotes restantes para a próxima rodada e retorna a quantidade enviada.
- Pacotes com carga útil vazia são considerados diretamente consumidos.

Em caso de falha, os pacotes iniciais já submetidos são mantidos fora do lote; o chamador descarta essas entradas para evitar duplicação em uma nova tentativa.

### Plano de controle

`WinTunCtl` endereça por LUID da interface; renomear o adaptador não redireciona comandos para outra interface.

Ao abrir, define a linha da interface como:

- `DadTransmits = 0`, para que novos endereços não precisem aguardar a detecção de endereço duplicado.
- Desativa os anúncios de roteador e a configuração gerenciada/stateful, para evitar que o sistema injete endereços que o túnel removerá em seguida.
- `NlMtu` usa o valor configurado.

O snapshot de endereços e rotas é semeado a partir do kernel na abertura, portanto reabrir o dispositivo continua idempotente:

- Ao adicionar um endereço, se ele já existir mas com prefixo diferente, lê a linha existente para atualizá-la com o novo prefixo.
- Excluir um endereço inexistente é considerado sucesso.
- As rotas são endereçadas por interface, prefixo de destino e próximo salto; apenas linhas on-link de `MIB_IPPROTO_NETMGMT` são instaladas e removidas.
- A exclusão de rotas só envia os prefixos de destino registrados no snapshot, para evitar excluir por engano linhas criadas por outros processos após `open`.
- As linhas criadas automaticamente pelo sistema para endereços da interface não são reescritas nem excluídas.
- As linhas de encaminhamento do Windows não têm campo de origem preferencial; `pref_src` participa apenas da diferença de cache; em linhas conflitantes, a metric é gravada de volta com o valor solicitado.

## Uso

Abrir usando a ordem de busca padrão:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Especificar o caminho da DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Retorna LibLoad quando o caminho não existe ou a biblioteca não pode ser carregada.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

O recebimento e o envio de pacotes seguem o mesmo padrão dos outros backends:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Permissões e implantação

Criar ou abrir um adaptador Wintun e configurar a interface e endereços/rotas do IP Helper exigem privilégios de administrador.

`wintun.dll` deve ser implantada junto com o programa; falhas de carregamento retornam `Error::LibLoad`, e pontos de entrada ausentes retornam `Error::Symbol`. Quando faltam permissões, o status Win32 é mapeado para `TunError::PermissionDenied`.

O crate não eleva privilégios por conta própria nem desinstala o pacote de driver: o driver Wintun é um recurso compartilhado em nível de máquina, gerenciado pela parte responsável pela implantação.

## Interface

### `itun_win::open`

Carrega o Wintun usando a ordem de busca padrão, abre ou cria o adaptador, inicia a sessão e retorna `(WinTunCtl, Vec<WinTunQueue>)`. Retorna erro quando a configuração é inválida, a geometria não cabe no bloco do pool, o carregamento da biblioteca falha ou uma chamada Win32 falha.

### `itun_win::open_with_dll`

O mesmo que `open`, mas carrega a DLL a partir de um caminho explícito; se o caminho não estiver disponível, retorna `LibLoad`.

### `DLL_ENV`

Nome da variável de ambiente que substitui o caminho da DLL; o valor é `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementa `TunQueue<Batch = PktBatch>`; `queue_idx` é sempre 0. O recebimento copia para o pacote do pool, e o envio divide o pacote e grava no anel compartilhado.

### `WinTunCtl`

Implementa `TunCtl`, fornecendo `name`, `if_idx`, `mtu`, `set_mtu`, inclusão/remoção e leitura de endereços e rotas. A MTU não pode ser maior que o valor de abertura; excluir um endereço ou rota que já não existe é considerado sucesso.

## Dependências

- [itun_trait](https://crates.io/crates/itun_trait): tipos de fila, plano de controle e endereço.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, análise de IPv6 e segmentação com `wire_ready`.
- [hio](https://atomgit.com/net3/hio): ponte de pacotes de espera IOCP fornecida pelo recurso `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): carregamento do Wintun e chamadas ao IP Helper.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }

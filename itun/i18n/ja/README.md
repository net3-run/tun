# itun

[hio](https://atomgit.com/net3/hio) を基盤とするクロスプラットフォーム IPv6 仮想 NIC ファサードライブラリ。

Linux・macOS・Windows のカーネルインターフェース差異をビジネスコードから隔離し、コアにバインドされた送受信ループ、シングルコアパケットプール、ランタイムのアドレス・ルーティング制御、および 1 つの仮想 NIC による複数仮想ネットワークのマルチプレクシング機能を提供する。

ネットワーク・トンネル・転送プロトコルの実装は本 crate にのみ依存すればよく、プラットフォーム後端を直接選択する必要はない。

## 性能評価

${ ./bench.md }

## モジュール構造

- [itun_trait](https://crates.io/crates/itun_trait)：IPv6 デバイス制御、ダイナミックアドレス／ルーティング変更、`TunQueue` と `Vnet` の非同期契約。
- [itun_pkt](https://crates.io/crates/itun_pkt)：ゼロクリアのシングルコア `PktPool`（デフォルト 128 バイトのヘッダー予約と 32 バイトのトレーラー予約）、IPv6 パース・フィルタ、RFC 1071 検査和、GRO/GSO エンジン。
- [itun_linux](https://crates.io/crates/itun_linux)：`IFF_MULTI_QUEUE` によるコアごとの独立キュー、`IFF_VNET_HDR` による TCP/UDP の GSO/GRO オフロード、`AF_NETLINK` 制御および `IFA_F_NODAD`。
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` に `recvmsg_x` / `sendmsg_x` を組み合わせたバッチ・ベクトル化送受信、および BSD `ioctl` / `PF_ROUTE`。
- [itun_win](https://crates.io/crates/itun_win)：Wintun 共有メモリリング経由で IOCP を利用したパケット待ち、IP Helper による `DadTransmits = 0` 設定。
- [itun_mock](https://crates.io/crates/itun_mock)：特権不要の決定論的双方向シミュレーション NIC。
- [itun_mux](https://crates.io/crates/itun_mux)：プレフィックス重複検証テーブル、最小制御インクリメント、シングルコアのフローキャッシュ付きディスパッチャー（`mux` フィーチャによりデフォルトで有効化）。
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：クロスプラットフォームの特権昇格とシステムサービス、DLL・実行ファイルのホットアップグレード監視および旧バージョンの非同期リカバリー（`hot` フィーチャにより有効化）。

プラットフォーム後端はコンパイル期別名 `PlatCtl`、`PlatQueue`、`open_plat` で選択され、パケットパスと制御パスのいずれにも `dyn` ディスパッチは存在しない。

## hio との関係

ランタイム、チャネル、シグナル処理は [hio](https://atomgit.com/net3/hio) に統合済み、パケットブロック割当は [hio_buf](https://crates.io/crates/hio_buf) に統合済み。

本 crate は hio の `chan` と `signal` フィーチャを有効にする：

- `CtlHandle` は `hio::chan` のロックフリー MPMC チャネルとワンショット応答ユニットを用い、制御コマンドを任意のコアからデバイスコアへ送出する。
- `stop::ctrl_c` は `hio::signal` のワンショット停止観察を用い、プロセスシグナル後端と同一のラッチを共有する。

各プラットフォーム後端は `watch` フィーチャを有効化し、`hio::watch::wait_raw_fd` で TUN ファイルディスクリプタ、制御ソケット、または Wintun イベントの就绪を待機する（スピンポーリングしない）。

ビジネスコードは `itun` にのみ依存すればよく、hio のプラットフォームドライバを直接選択・設定する必要はない。

## 実行方法

`run_pinned` は `&TunCfg` とインデックス指定で仮想ネットワークを生成するクロージャを受け取る。`serve_local` はオープン済みのキュー、制御面、パケットプール、仮想ネットワーク 1 個を受け取る。

### `serve_local`

現在のスレッドが 1 つのキューを専有し、送受信を同一ラウンド内で交互に処理する。シングルコア転送、テスト、呼び出し側がスレッドを自律管理する場面に向いている。

制御チャネルは同一コア上で並行駆動されるため、ローカルでもクロスカコアでも提交した制御コマンドが制御コアをウェイクアップし、定時ポーリングに頼らない。

### `run_pinned`

`queue_cnt` でコアにバインドして実行する。各コアの仮想ネットワークはクロージャがインデックスで生成する。クロージャは 2 回呼び出される：デバイスオープン前に `Vnet::spec` のみを読み取り収容できないジオメトリを拒否し、その後そのコア上で実際に動作するインスタンスを生成する。生成コンストラクタは排他リソースを占有してはならない（探査インスタンスは即破棄されるため）。

キュー数とコア数の対応関係：

- 後端が返すキュー数がコア数と等しい場合、各コアが 1 キューを専有しデバイスを直接駆動する。
- 後端が 1 キューのみ公開する場合（`utun`、Wintun）、0 番コアがデバイスを保持し、フローハッシュで残りのコアにパケットを扇出する。
- キュー数がコア数でも 1 でもない場合（0、または 1 超えかつコア数と異なる）は後端非対応とみなしエラーを返す。残りのキューを複数のコアに強引に分割しない。

扇出ルーティングキーは片方向 5 元組ハッシュであり、同一コネクションの両方向は異なるコアに割り当てられるため、フロー状態は方向ごとに分離する必要がある。

扇出パスのチャネルが満杯時は NIC でのパケットドロップとして扱い、制御コアをブロックしない。アップストリームの応答はバッチあたり最大約 `64 - 64/(コア数+1)` を占有し、自コアのエグレスに空間を確保する。

直結、扇出 owner、ワークコアのいずれのエグレスも受信／ダウンストリームと並行ポーリングする：`poll_tun_tx` が長期間 `Pending` のままでもパケット受信と停止応答は継続し、キャンセル可能でなければならない。`Ok(0)` を返した後、次の受信・応答・ダウンストリームイベントまで再ポーリングしない。

### ジオメトリ検証

受信バッファのジオメトリは `TunCfg` が決定し、`Vnet::spec` はそれ以下のみ要求できる。ヘッダー予約、トレーラー予約、または MTU が設定値を超えると、`run_pinned` はデバイスオープン前に当該ネットワークを拒否し、約束より狭いブロックを渡さない。

`serve_local` は `TunCfg` にアクセスできないため、この比較は呼び出し側の責任とする。

### 停止とエラー

いずれかのコアが終了（エラーまたは stop）すると、残りのコアへ停止をブロードキャストする。直結でも扇出でも挙動は同一。

全終了後に返すのはインデックス最小の失敗コアのエラーであり、時間的に最早のものではない。`Closed` はフォールバックのみ、実エラーがあればそれを返す。

`run_pinned` には停止パラメータがなく、stop ソースは永久に完了しないため、エラーでのみ終了する。クリーン停止が必要な場合は `run_pinned_with_stop` を用い、終了後各コアが通常の `on_detach` を経由し `Ok(())` を返す。

## グレースフルシャットダウン

`run_pinned_with_stop` は停止ファクトリを受け取る。ファクトリはコアごとに 1 回呼び出され、**いずれかの** future が完了するとランナーは停止イベントを残りへブロードキャストする。`Notify::notify_one` のストレージ許可は「未だ poll していない」ウィンドウを十分カバーするが、`notify_waiters` は待機者がいない場合イベントを失う。

`itun::stop::ctrl_c` は最初の Ctrl+C で完了し、Unix では `SIGTERM` にも同時に応答する。hio ランタイム内で初めて poll されたときにアームされる。シグナルをアームできない後端では future が永久に保留され、デバイスを動作状態に保つ（シグナル機構の欠如をサイレントシャットダウンに変えない）。

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // ファクトリはコアごとに 1 回呼び出し；いずれかの future が完了すると全コアを停止する。
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

制御面は制御ハンドルを保持するコア上にのみ存在する。当該コアは残りのコアの `on_detach` が終わるまでコマンドを処理し続け、ポート閉止の待機は 5 秒上限があるため、各コアは detach 内でアドレス・ルーティングをクリーンアップできる。ただし呼び出しの返却は各コアの future が終了したかに依存し、ネットワーク自体が永久に返さない場合は強制的にキャンセルされない。

`serve_local` も同様に `stop` future を受け取る。完全なローカルシミュレーション停止例は `examples/ctrl_c.rs` を参照。

描画ループ内で future を待たずにポーリングが必要な場合、[hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) の `CtrlC` ラッチを使う：

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio ランタイム内で Ctrl+C と Unix SIGTERM をアームする。
  if !sig.watch_shutdown() {
    // 現在のスレッドが hio ランタイム外では、シグナルはアームされない。
    return;
  }
  loop {
    // 1 フレームを描画；フレームごとにアトミックリード 1 回のみ、future は生成しない。
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` と `hio_ctrl_c` は同一のシグナル後端を共有する。`watch` / `watch_shutdown` を呼び出さない限り、ラッチの保持自体ではプロセスハンドラがインストールされず、グローバルな副作用も生じない。

## ダイナミック制御

各エントリポイントでは、複製可能な `CtlHandle` が仮想ネットワークに渡される。下流タスクはデバイス稼働中に仮想 IPv6 アドレス・ルーティングの追加・削除や MTU 調整を行える。

ハンドルは 1 つのコマンドを提交し制御コアの適用を待つ：全過程ロックフリー、コマンド自体は複製でなく move、キューは拡張時のみ割当。

- 既に終了した実行で作成したハンドルは即座に `Closed` を返す。
- ランナーが制御サービスを保持していない状態で作成したハンドルは次回実行を待つ（制御コアが存在しコマンドを処理するのはそのときのため）。
- 制御サービスは実行終了時に現在のジェネレーションをクローズし空の新ジェネレーションを開くため、競合で遅れて到着した提交でも `Closed` が得られ、永久に無応答にはならない。

## 使用デモ

### カスタム仮想ネットワークとダイナミック制御

`Vnet` を実装してカーネルからの IPv6 パケットを処理し、`CtlSink` 経由でランタイム時にアドレス・ルーティングの追加削除や MTU 調整を行う：

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // マウント時に初期仮想 IPv6 アドレスを書き込む。
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // 予約トレーラーにカプセル化タグをインプレースで付加（ペイロード移動不要）。
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // 初パケット時にアドレス・ルーティング追加と MTU 調整を一括実行し、以降のバッチでシステムコールを繰り返さない。
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

完全な実行可能例は `examples/echo_mock.rs` を参照。

### ローカル実行

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` は `itun::mock` にあり、crate ルートでは再エクスポートしない。`CtlServer`、`serve_local`、`run_pinned_with_stop` は `itun` ルートから直接インポートする。

### 複数仮想ネットワークによる 1 NIC 共有ディスパッチ

デフォルト有効の `mux` モジュールは `ClaimTable` でプレフィックス重複を検証し最小制御インクリメントを下発、`MuxRouter` によりフローキャッシュ経由で該当仮想ネットワークへディスパッチする：

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // 第 3 引数はデバイス自体の MTU：最後に MTU を宣言したネットワークが離脱する際にこれを使って復元する。
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

完全な例は `examples/mux_demo.rs` を参照。

## インターフェース

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

現在のコアで 1 キューと 1 仮想ネットワークを駆動する。まず `Vnet::spec` がプールブロックで収容可能かを検証し、ネットワークをマウント、送受信を交互に処理、停止またはエラー後に `on_detach` を実行する。ループ失敗が優先報告され、なければアンマウント失敗を報告する。

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

`queue_cnt` でコアバインドし、各コアに 1 仮想ネットワークを割り当てる。`Placement` が CPU を選択し、デフォルトで物理パフォーマンスコアを優先する。停止ソースがない場合、デバイスエラーまたは扇出ワークコア終了時のみ返却する。

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

`run_pinned` と同じだが、各コアに 1 つの停止 future が付与される。いずれかが完了すると停止をブロードキャストし `Ok(())` で終了する。コア数・トポロジー・ジオメトリはデバイスオープン前に検証される。

### `CtlServer::new`

オープン済みの同期デバイス制御ハンドルをラップする。各デバイスコアにはサービスインスタンスを 1 つのみ持つべき。

### `CtlServer::handle`

現在の制御ジェネレーションを指す `CtlHandle` を作成する。実行終了後はこのハンドルがコマンドを提出しても `Closed` を返す。実行開始前に作成したハンドルは次回実行を待つ。

### `CtlServer::ctl`

サービスが保持する同期デバイスハンドルを借用し、実行前の設定や実行後の読み戻しに用いる。

### `CtlHandle`

`CtlSink` を実装、`'static + Send + Sync + Clone`。`submit` は `CtlCmd` をロックフリーキューに投入し制御コアでの適用後に完了；アドレス・ルーティング・MTU のショートカットメソッドは `CtlSink` が提供する。

### `stop::ctrl_c`

最初の Ctrl+C を待機し、Unix では `SIGTERM` も同時待機。`run_pinned_with_stop` のファクトリまたは `serve_local` の stop future として使用。利用可能なシグナル後端がない場合は永久保留。

### `open_plat`

ターゲットプラットフォームに応じてデバイスをオープンし `(PlatCtl, Vec<PlatQueue>)` を返す。Linux はインターフェースをアップし、macOS はまずキューをオープンしてから名前ベースで制御面を構築、Windows は Wintun アダプタ・セッションをオープンまたは作成する。

### `PlatCtl` / `PlatQueue`

コンパイル期に選択されるプラットフォーム制御ハンドルとキュー型：Linux は `LinuxTunCtl` / `LinuxTunQueue`、macOS は `MacTunCtl` / `MacTunQueue`、Windows は `WinTunCtl` / `WinTunQueue`。それぞれ `TunCtl` と `TunQueue<Batch = PktBatch>` を実装する。

### `Error`

ファサード層エラー：`Tun(TunError)` は契約違反、`Io(std::io::Error)` はランタイムまたはデバイスの OS 層エラーを転送。

### `Result`

`Result<T>` は `std::result::Result<T, Error>` の別名で、`serve_local`、`run_pinned`、`run_pinned_with_stop` で使用する。

## オプションフィーチャ

- `mux`（デフォルト）：`itun_mux` を `itun::mux` として再エクスポートし、1 NIC で複数仮想ネットワークをマルチプレクス。
- `mock`：`itun_mock` を `itun::mock` として再エクスポートし、特権不要のテストデバイスを提供。`MockTunPair` はここからのみインポート可能。
- `hot`：`elev` をそのまま再エクスポート；`hotup` を `itun::hot`、`hotup::abi` を `itun::abi` として再エクスポート。特権昇格・システムサービス・DLL/実行ファイルのホットアップグレードに使用。
- `full`：`mux`、`hot`、`mock` を同時に有効化。

## 性能評価明細

${ ./bench/detail.md }

# itun_linux

Linux ネイティブのマルチキューとオフロードアクセラレーションを備えた TUN バックエンド。

`IFF_MULTI_QUEUE` により各コアに独立したキュー記述子をバインドし、`IFF_VNET_HDR` によりパケットヘッダの予約領域で virtio オフロードヘッダをその場で読み書きし、ネイティブ `AF_NETLINK` により IPv6 アドレスとルートを管理する。

Linux 上でコアごとの専有キュー、GSO/GRO オフロード、低いシステムコールオーバーヘッドを必要とするオーバーレイネットワークやフォワーディングプログラムの構築に適している。

## 性能評価

${ ./bench.md }

## コア機能

### デバイスとキュー

`LinuxTun::open` は TUN インターフェースを1つ作成し、制御ハンドルと設定数に応じて開いたキューを返す。最初のキューがインターフェースを作成し、カーネルが名前を割り当てる。残りのキューは同じインターフェースにアタッチする。キュー数の上限は 256。

`vnet_hdr` を有効にすると、各キューはパケットヘッダの予約領域で 10 バイトの `virtio_net_hdr` を読み書きする。ヘッダ予約は少なくとも 10 バイト必要である。

デバイスを開く際にオフロード機能をネゴシエートする：

- `TUN_F_CSUM`、`TUN_F_TSO6`、`TUN_F_USO6` を要求する。
- 古いカーネルが `TUN_F_USO6` を拒否した場合は TCP オフロードのみにフォールバックし、デバイスは引き続き正常に開ける。`LinuxTunCtl::udp_gso` は UDP セグメンテーションオフロードが利用可能かどうかを報告する。
- `vnet_hdr` を無効にする場合はデバイスレベルのオフロードマスクをクリアし、永続インターフェースが前のプロセスの設定を引き継がないようにする。

オープン時に `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` でデバイスの集約上限を「プールブロック − ヘッダ予約 − テール予約」に抑え、64 KiB 近くの集約を読み込んだ後に受け皿がなくなることを避ける。古いカーネルがこの属性を受け付けない場合はスキップし、上限に極めて近い集約が1つ失われるだけで、オープンには影響しない。

### 受信

キュー記述子は `O_NONBLOCK` で開く。受信のたびに非ブロッキング読み取りを1回試みる。空のキューは記述子を `hio` の `wait_raw_fd` に渡し、準備完了後に再度読み取る。ビジーウエイトはしない。

`vnet_hdr` を有効にすると2段の `readv` を使用する。第1段はパケットヘッダの予約領域へ直接読み込み、第2段は再利用可能な 64 KiB のオーバーフローバッファへ読み込む。最初の iovec を超える GSO スーパーパケットは、収容できるプールブロックへ1回だけコピーし、その後通常どおり投入する。

パケット受信後：

- virtio ヘッダをデコードして 10 バイトのフレームを剥がす。解析できないフレームはそのまま破棄する。
- GSO 記述子を持つパケットはキューのジオメトリに従って通常セグメントに分割し、分割に失敗した場合は追加済みのセグメントをロールバックする。
- `needs_csum` のパケットはその場でチェックサムを補完し、マークをクリアする。
- 宛先アドレスに基づいてリンクローカル/マルチキャストフィルタリングを行い、その後フローハッシュを計算する。

直前にパケットを受信したキューは、追加で数回即時リトライしてから待機に入ることで、バッチごとに1回のスケジューリング往復を減らす。アイドル状態のキューは最初の空読み取り後に待機する。

`hio` ランタイムがない場合、キューは `NotSupported` を返し、panic しない。

### 送信

`vnet_hdr` を有効にしていない場合は、まず `wire_ready` で GSO やチェックサム補完待ちのパケットを、そのままワイヤへ送出できる通常パケットに書き換える。

`vnet_hdr` を有効にした場合：

- まずカーネルが拒否する不正な記述子を除外し、1つのパケットで書き込みラウンド全体が失敗しないようにする。
- バッチ内に少なくとも2つのパケットがある場合は同一フローをマージし、小さなセグメントをスーパーパケットに合成して、カーネルに1回でセグメント化させる。
- UDP マージは `TUN_F_USO6` のネゴシエーションが成功した後にのみ有効になる。
- 各パケットは常駐の 10 バイト scratch ヘッダで `writev` を行い、元のパケットを変更しない。

送信時に `EAGAIN` が発生した場合は、書き込み可能になるまで待機する。短い書き込みは一部のバイトがすでに送出されたことを示すため、そのパケットはエラーとともに破棄され、再試行されない。

### 制御プレーン

`LinuxTunCtl` はネイティブ `AF_NETLINK` を通じて IPv6 アドレスとスタティックルートを追加・削除し、`ip` や `ifconfig` を呼び出さない。

- アドレス注入時に `IFA_F_NODAD` を有効にし、重複アドレス検出の遅延をスキップする。
- アドレスとルートのスナップショットは、オープン時、インターフェースの起動/停止時、プレフィックス衝突時に更新される。通常の追加はカーネルの確認に基づいて記録し、アドレス削除後はルートスナップショットを再読み取りする。カーネルが同時に、ルートにピン留めされた優先ソースを解除するためである。
- 1つのアドレスにつき1つのプレフィックスのみを保持する。同じアドレスの別のプレフィックスは削除してから追加し、削除時にはルートにピン留めされた優先ソースをクリアする。
- metric `0` はカーネル既定のプライオリティ `1024` に正規化される。
- スナップショットに記録されたルートのみを削除する。システムや他のプロセスが確立した同一宛先のルートを誤って削除することはない。
- オフロードを無効にする際はデバイスマスクをクリアする。

## 使用方法

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // アドレスとルートは、インターフェースが up 状態になってから初めて有効になる。
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // カーネルが UDP セグメンテーションオフロードをネゴシエートしていないため、送信側は UDP データグラムをマージしない。
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // 各キューはそれぞれのコアにバインドする必要がある。ここでは単一キューの受信呼び出しのみを示す。
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

制御プレーンによるアドレスとルートの追加・削除：

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // 優先ソースは、このインターフェース上で既に宣言されたアドレスでなければならない。
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## 権限

`/dev/net/tun` のオープン、`TUNSETIFF`、インターフェースの MTU とフラグの変更、netlink によるアドレスとルートの追加・削除には `CAP_NET_ADMIN` が必要であり、通常は root で実行する。

権限が不足している場合、OS のエラーは `TunError::PermissionDenied` にマッピングされる。crate 自体は権限昇格を行わない。権限昇格やサービス化が必要な場合は、`itun` の `hot` フィーチャーと組み合わせて [elev](https://crates.io/crates/elev) を使用できる。

## インターフェース

### `LinuxTun::open`

デバイスを作成し、`(LinuxTunCtl, Vec<LinuxTunQueue>)` を返す。設定が不正な場合、キュー数が 256 を超える場合、ヘッダ予約が virtio ヘッダを収められない場合、ジオメトリがプールブロックを超える場合、または OS 呼び出しが失敗した場合にエラーを返す。

### `LinuxTunQueue`

`TunQueue<Batch = PktBatch>` を実装し、`queue_idx`、`recv_batch`、`send_batch` を提供する。キューはそれぞれ独立したコアにバインドすべきである。

### `LinuxTunCtl::set_up`

`SIOCGIFFLAGS` / `SIOCSIFFLAGS` を用いて `IFF_UP` のみを切り替え、他のフラグを保持し、アドレスとルートのスナップショットを更新する。

### `LinuxTunCtl::udp_gso`

デバイスが `TUN_F_USO6` を受け入れるかどうかを報告する。これが真の場合にのみ、送信側は UDP セグメントをマージする。

### `LinuxTunCtl` の `TunCtl` 実装

`name`、`if_idx`、`mtu`、`set_mtu`、`add_addr`、`del_addr`、`addr_li`、`add_route`、`del_route`、`route_li`、`norm_route` を提供する。MTU はオープン時の値を超えることはできない。アドレスとルートの削除はデバイス識別子で照合し、既に存在しない場合は成功とみなす。

## 依存関係

- [itun_trait](https://crates.io/crates/itun_trait)：キュー、制御プレーン、アドレスタイプ。
- [itun_pkt](https://crates.io/crates/itun_pkt)：プール、IPv6 解析、チェックサム、GRO/GSO。
- [hio](https://atomgit.com/net3/hio)：`watch` フィーチャーが提供するファイル記述子の準備完了待機。
- [libc](https://crates.io/crates/libc)：TUN ioctl と netlink システムコール。

## 性能評価の詳細

${ ./bench/detail.md }

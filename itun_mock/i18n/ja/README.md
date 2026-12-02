# itun_mock

特権不要の双方向仮想ネットワークカードエミュレーター。

メモリ上で2つの仮想リンクを接続し、管理者権限・カーネルドライバー・実デバイスなしで、パケット受信・フィルタリング・分流・バックプレッシャー・制御プレーンの一連のプロセスを完結して実行できます。

単体テスト・サンプル・ベンチマークスイートに適用でき、Miri 下でも実行可能です。

## コア機能

### ペア端点

`MockTunPair::new` は `TunCfg` に基づいて両端を構築します。各端は独立した制御プレーンと `queue_cnt` 本のキューを持ちます。名前が空の場合は `mock0` と `mock1` にそれぞれ命名され、名前が設定されている場合は両端が同一の名前を共有します。これは同じ仮想リンクを表しているためです。

キューは `Rc<RefCell<..>>` を基盤とし、オブジェクト全体が `!Send` です。置換先のシングルスレッドランタイムと同様に、作成したスレッド上で保持する必要があります。

### データプレーン

ある端に送信されたパケットは、まずその端独自のノイズおよび MTU フィルタリングを経た後、IPv6 5 タプルをハッシュして対端のいずれかのキューに投递されます。これにより実マルチキューネットワークカードの RSS 動作をシミュレートします。

プールブロックは対端間で直接引き継がれ、往復で移動されるのはポインタ1つだけでペイロードの複製は行われません。ブロックの最後の所有者が解放されると元のプールに復帰します。

各キューは最大 `QUEUE_CAP`（64）個のパケットを保持できます：

- `send_batch` は収容可能かつ順序ルーティング済みのプレフィックスのみを受け付けます。最初のパケットですらかつけない場合は 0 を返し、残りはバッチ内に残ります。
- `recv_batch` は空のキューでサスペンドし、対端が書き込みてウェイクアップするまで待機します。バックプレッシャーとキャンセルセーフティの検証に使用できます。

送信・受信の双方でノイズおよび MTU 超過のフィルタリングを行います。実バックエンドは受信側でのみフィルタリングするのに対し、モックはより厳格です。

受信では送信側の `PktMeta`（`net_id` および GSO ディスクリプタを含む）をそのまま再利用し、実デバイスでのディスクリプタ再構築はシミュレートしません。デバイス間メタデータに依存するテストはモックでのみ成り立ちます。

各端のキュー数は `queue_cnt` に厳密に一致するため、マルチキュー分流のケースは Linux のみを代表します。macOS と Windows の実バックエンドは 1 つのキューしかオープンしません。

### 制御プレーン

`MockTunCtl` はメモリ上で MTU・仮想 IPv6 アドレス・ルーティングテーブルを維持し、リアルタイムで読み戻して動的制御の効果を検証できます。セマンティクスは実バックエンドと一致します：

- 1 アドレス 1 プレフィックス、1 宛先プレフィックス 1 ルート、削除は ID 単位で有効化されます。
- リンクローカル・マルチキャスト・ループバック・未指定アドレスには `NotSupported` を返します。
- アドレス削除はピン留めされたルートのプライマリソースをクリアします。
- `add_route` は metric が異なる場合のみ行を置換します。Linux・Windows と一致します。macOS は旧行を保持するため、metric 変更には `sync_route_li` で削除 1 回＋追加 1 回が必要です。
- `del_route` は宛先プレフィックスで削除します。macOS・Windows と一致します。Linux は宛先＋metric で削除し、スナップショット行のみ削除します。
- プレフィックス変更でプライマリソースはクリアされません。macOS・Windows と一致します。Linux ではクリアされます。
- `norm_route` は Linux に従い metric `0` を `1024` に折り畳みます。

モックは Linux の metric 折り畳み規則を採用し、同一宣言が 3 バックエンドで比較的一致的になるようにします。`del_addr` はピン留めされたルートのプライマリソースをクリアします。Linux・macOS と一致します。厳密な Linux ルート削除セマンティクスが必要な場合は、mux テスト内のデバイスモックを使用してください。

オープン時に `vnet_hdr` の 10 バイト先頭リザーブとキュー数上限 256 を検証します。Linux と一致します。`set_mtu` は IPv6 最小値未満またはオープン時 MTU 超の値を拒否します：パケット受信ウィンドウはオープン時に決定済みであり、実デバイスと同様に再オープンして拡大するしかありません。

## 使用法

以下のフローは `examples/pair_echo.rs` と一致します：一端にアドレスを追加し、もう一端から IPv6/UDP パケットを送信し、対端で受信して制御プレーンを読み戻します。

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// IPv6/UDP パケットを構築します。モックデバイスは IPv6 ヘッダーのみでフィルタリング・分流を行います。
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // 対端は IPv6 5 タプルをハッシュして投递します。シングルキューの場合、必ずこのキューに格納されます。
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "送信 {sent} パケット、受信 {got} パケット、最初のペイロード {} バイト",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}、アドレス={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## インターフェース

### `MockTunPair::new`

設定に基づき両端を構築します。設定が不正、受信ジオメトリがプールブロックに収まらない、`vnet_hdr` の先頭リザーブが 10 バイト未満、キュー数が 0 または 256 超の場合、エラーを返し、半端なオブジェクトを残しません。

### `MockSide`

各端の公開フィールド 2 つ：`ctl` は制御プレーン、`queue_li` は `queue_idx` 順に並べたキューです。

### `MockTunQueue::rx_len`

このキューで現在待機しているパケット数を返します。テストでは `recv_batch` がサスペンドする前にキューが空でないことを確認できます。

### `QUEUE_CAP`

1 本の受信キューの容量。64 に固定です。

### `MockTunCtl`

`TunCtl` を実装し、`name`・`if_idx`・`mtu`・`set_mtu`・アドレスとルートの追加・削除・読み戻し、および `norm_route` を提供します。追加・削除はいずれもイデムポテントであり、`sync_addr_li` と `sync_route_li` は特殊ケースなしで収束します。

## 依存関係

- [itun_trait](https://crates.io/crates/itun_trait)：デバイス・キュー・制御プレーン・仮想ネットワークの契約。
- [itun_pkt](https://crates.io/crates/itun_pkt)：プールブロック・IPv6 パース・ノイズフィルタリング。
- [hio](https://atomgit.com/net3/hio)：`sync` 特徴量で提供されるシングルスレッドウェイクアッププリミティブ。

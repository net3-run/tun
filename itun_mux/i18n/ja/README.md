# itun_mux

複数の独立した仮想ネットワークが同一のTUNデバイスを共用できるようにする。

制御面はまず各ネットワークのアドレスとルーティングプレフィックスが互いに重複しないことを証明し、その後各変更を最小インクリメントに圧縮する。データ面は宛先アドレスの最長プレフィックス一致に基づいて分流し、有界フローキャッシュによって検証済みのフローを対応するネットワークに固定する。

同一ホスト上で複数のオーバーレイネットワークを動作させ、かつすべてのトラフィックが1本の仮想ネットワークインターフェースと1組のコアにバインドされた送受信ループを共有したい場合に適用される。

## 性能評価

${ ./bench.md }

## コア機能

### 排他宣言

`MuxClaim` はネットワークが占有するローカルアドレス、ルーティング、MTUを記述する。両側のリストはすべて集合として扱う：ソート・重複排除後に比較し、呼び出し側が指定した順序はインクリメントに影響しない。

同一宣言内の同一アドレスについては最も広いプレフィックスのみを保持し、同一宛先プレフィックスについては最低のmetricのみを保持する。これはカーネルが最終的に保持するエントリと一致する。

`ClaimTable::upsert` はまずすべての検証を行い、その後一括でコミットする：

- アドレスは宣言可能である必要がある。リンクローカル、マルチキャスト、ループバック、未指定アドレスは `NotSupported` を返す。
- ルーティングのpreferred sourceは当該ネットワークのアドレスに属していなければならない。そうでなければ `Conflict` を返す。カーネルはアドレスが消失した際にルーティングのpreferred sourceを解放するため、他のネットワークがそのアドレスを削除すると、この宣言がデバイスに対して永続的に先行した状態となり、後続のインクリメントでは修復できない。
- 新宣言は他のネットワークのアドレスやルーティングプレフィックスと重複してはならない。重複する場合 `Conflict` を返す。拒否された宣言は部分的に適用されない。

アドレスのプレフィックス変更は、それにピン留めされているルーティングも一緒に書き直され、preferred sourceがアドレスの再インストール後に復元される。アドレスが永続的に削除された場合、そのネットワークのピン留めされているルーティングのpreferred sourceがクリアされる。

### 最小インクリメントと失敗復旧

`MuxDelta` は実際に変更されたエントリのみを保持する：アドレスの追加・削除、ルーティングの追加・削除、新しい最小MTU、または「MTUを宣言していた最後のネットワークが退出した」フラグ。

`ClaimTable::sync_ctl` はインクリメントを同期デバイスハンドルにリプレイする。第3引数はデバイスオープン時のMTUで、MTUを宣言していた最後のネットワークが退出した場合に復元に使用される。

- リプレイ前に、インクリメントが現在のテーブル（共有MTUを含む）に対応していることを検証する。この間に新しい宣言からインクリメントが生成された場合、古いインクリメントは `Superseded` を返し、デバイスを古い状態に巻き戻すことはない。
- アドレスとルーティングを先に適用し、MTUは最後に適用する。デバイスが特定のMTUを拒否した場合でも、同一インクリメントのアドレスとルーティングが連鎖的に停止することはない。
- 削除が追加より先に実行され、アドレスが一時的に2回出現することはない。デバイスで既に一致したエントリはスキップされるため、同一インクリメントのリプレイは冪等である。
- アドレスの削除はピン留めされたルーティングのpreferred sourceをクリアするため、ルーティングスナップショットはアドレス段階の後に読み取り、その後の追加で該当行を書き直せるようにする。

いずれかのステップが失敗すると、テーブルは修復待ちとしてマークされる。次の宣言変更時に現在の全エントリを再報告し、失敗したインクリメントで完了しなかった削除を補う。そうでなければ、削除済みのネットワークのアドレスやルーティングがデバイス上に永続的に残る。

`ClaimTable::submit` は非同期の `CtlSink` 経由でコミットし、同一の鮮度検証と失敗記録を再利用する。`MuxDelta::submit` はテーブルが使えない環境での裸のコミット入口である：デバイススナップショットの比較やインクリメントが最新であるかの検証ができず、`ClaimTable` にアクセスできない場所で使用する。

### ロックフリー分流

`MuxRouter` はプレフィックスの長さでハッシュバケットを構築し、最長プレフィックスから最短プレフィックスの順に照会する。同一フローのソースアドレスが宛先プレフィックス内にない場合、一致したネットワークに属していなければならない。

收发パスはすべてロック取得なし、原子変数にアクセスせず、パケットごとのヒープ割り当てを行わず、中間のバッファバッチも経由しない：

- `dispatch_rx` は宛先アドレスでネットワークを選択し、ソースアドレスの帰属を検証した後、`PktMeta::net_id` に書き込み、元の順序でコールバックに渡す。
- `collect_tx` は宛先アドレスが送信ネットワークに属するのみを検証する。仮想ネットワークはデバイスハンドルを保持する同プロセスのコードであり、ソースアドレスのなりすまちはこのレイヤーで防げる境界ではない。宛先のみを検証することで、ネットワークが正当にリンクローカルソースアドレスを使用することも可能になる。

`FlowCache` は `itun_pkt::FlowKey` のアドレスペアをキーとし、`addr_hash` でセットを選択する。4-wayセットアソシエティブ方式を採用し、固定上限 `FLOW_CACHE_LIMIT`（4096エントリ）、エントリは `FLOW_TTL_SEC`（180秒）使用なしで期限切れとなる。型は `itun_pkt` で定義され、`itun_mux` は同名の型をエクスポートしない。テーブル全体のクリアは世代番号により定数時間で完了し、ヒープにはアクセスしない。

プレフィックスリストが変更されていないホットリロード（例：MTUのみの調整）ではフローキャッシュを保持する。プレフィックスが変更された場合、キャッシュ内のネットワークがピン留めしている宛先アドレスを既に所有していない可能性があるため、キャッシュをクリアする。

### ファサード

`Mux` は `ClaimTable` と `MuxRouter` を同時に保持する。宣言変更1回で制御テーブル、ルーティングプレフィックス、インクリメントを同時に更新し、テーブルのみを更新してルーティングを忘れることで、トラフィックが削除済みのネットワークに引き続き振り分けられることを防ぐ。

2つのオブジェクトは独立使用も可能である：異なるコアで制御面とデータ面を駆動する必要がある場合、`ClaimTable` と `MuxRouter` を直接組み合わせればよい。

## 使い方

以下のフローは `examples/claim_router.rs` と一致する：2つの重複しないプレフィックスを宣言し、競合する宣言が拒否されることを検証した後、パケットを宛先プレフィックスに応じて対応ネットワークに渡す。

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// IPv6/UDPパケットを構築する。分流はアドレスのみ読み取り、トランスポート層のチェックサムは検証しない。
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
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

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a アドレス +{}、ルーティング +{}；net_b アドレス +{}、ルーティング +{}；有効MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // 1つのアドレスやルーティングは1つのネットワークにのみ属し、重複する宣言は適用前に拒否される。
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("{net:?} へのルーティング、ペイロード {} バイト", pkt.payload().len());
  });
  Ok(())
}
```

インクリメントをデバイスに適用する際は、同期ハンドルを使用する：

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // 第3引数はデバイスオープン時のMTUで、最後のMTU宣言が退出した場合に復元に使用される。
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## インターフェース

### `ClaimTable::upsert`

1つのネットワークの完全な宣言を置き換え、最小インクリメントを返す。検証に失敗した場合はテーブルもデバイスも変更されない。

### `ClaimTable::add_addr` / `del_addr`

既存の宣言にアドレスを1つ追加または削除し、インクリメントを返す。アドレスが既に宣言にある場合や存在しない場合は空インクリメントを返し、システムコールは発生しない。

### `ClaimTable::add_route` / `del_route`

既存の宣言にルーティングを1本追加または削除し、インクリメントを返す。ルーティングはまずネットワークアドレスで正規化された後、比較に参加する。

### `ClaimTable::remove`

1つのネットワークを削除し、解放された全アドレスとルーティングを返す。

### `ClaimTable::claim` / `effective_mtu`

特定ネットワークの現在の宣言と、すべてのマウント済みネットワークの宣言における最小MTUを読み取る。

### `ClaimTable::sync_ctl`

インクリメントを `TunCtl` にリプレイする。まず鮮度をチェックし、失敗時は修復待ち状態を記録する。MTUは最後に適用される。

### `ClaimTable::submit`

インクリメントを `CtlSink` 経由で非同期コミットする。検証と失敗記録は `sync_ctl` と同じ。

### `MuxDelta::is_empty`

インクリメントがデバイス操作を一切含まないかを判定する。

### `MuxDelta::submit`

`ClaimTable` が利用できない場合にインクリメントを直接コミットする：まず削除、次に追加、最後にMTU。鮮度の検証ができないため、重複コミットはデバイス操作の冪等性による収束にのみ依存する。

### `MuxRouter::upsert`

1つのネットワークが持つ宛先プレフィックスをインストールまたは置き換える。プレフィックスリストは正規化後に比較し、リストが変更された場合のみバケットを再構築してフローキャッシュをクリアする。

### `MuxRouter::remove`

ネットワークを削除し、ピン留めされたフローをクリアする。

### `MuxRouter::dispatch_rx`

宛先アドレスの最長プレフィックス一致を行い、ソースアドレスの帰属を検証した上で `net_id` を書き込み、コールバックに渡す。一致しないか、ソースが当該ネットワークに属さないパケットは破棄される。

### `MuxRouter::collect_tx`

宛先アドレスが `net` に属するパケットをNICの出力バッチにマージし、`net_id` を書き込む。その他のパケットは破棄される。

### `MuxRouter::flow_len`

現在ピン留めされているフロー数を返す。キャッシュのジッターを観察するために使用。

### `FlowCache::get` / `insert`

公開のキャッシュ照会・書き込みインターフェース。キー型は `itun_pkt` から提供される：

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // アドレスペアのみを含むキー。その他のフィールドは itun_pkt の内部実装。
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` はタイムスタンプを更新せず、`insert` はセットが満杯の場合、期限切れエントリまたは最古のエントリを上書きする。

### `Mux`

`new`、`upsert`、`remove`、`router_mut`。`upsert` は宣言テーブルとルーティングプレフィックスを同時に更新する。拒否された場合は両方とも変更されない。

## 依存関係

- [itun_trait](https://crates.io/crates/itun_trait)：アドレス、ルーティング、`TunCtl`、`CtlSink`、`NetId`。
- [itun_pkt](https://crates.io/crates/itun_pkt)：IPv6パース、パケットバッチ、フローキャッシュキー `FlowKey`。
- [ihash](https://crates.io/crates/ihash)：プレフィックステーブルとフローキャッシュのハッシュ。
- [coarsetime](https://crates.io/crates/coarsetime)：フローキャッシュの粗粒度クロック。

## 性能評価の詳細

${ ./bench/detail.md }

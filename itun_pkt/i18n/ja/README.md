# itun_pkt

純 IPv6 仮想 NIC 向けのパケットプール、ヘッダパース、ノイズフィルタリング、チェックサム、および GRO/GSO エンジン。

プラットフォームバックエンドはこれにより送受信を担い、仮想ネットワークはこれによりカプセル化とセグメンテーションを実現する。両側が同一のバッファジオメトリを共有し、ホットパス上でペイロードの移動やゼロクリアを回避する。

[hio_buf](https://crates.io/crates/hio_buf) ベースの単コアメモリプール。ページアライメントブロックで階層分配を行う。

## 性能ベンチマーク

${ ./bench.md }

## コア機能

### ゼロクリア無用バッファ

`PktPool` は `hio_buf::BufPool` をパケットに必要な 4 つのサイズ階層に絞り込み、`alloc_one` 1 回で割り当てを完了する。

`PktBuf` はペイロードの先頭、長さ、初期化済み区間 `init_lo..init_hi` を記録する。新規ブロックはゼロクリアせず、API が未初期化バイトを `&[u8]` として公開する必要のある場合のみ対応境界を補完するため、受信パスではゼロクリアトラフィックが一切発生しない。

ヘッダとテールのリザベーションはどちらもポインタオフセットである：`push_head` / `pull_head`、`push_tail` / `pull_tail` による編集はペイロードを移動せず、`spare_head_mut` と `spare_tail_mut` はコミット前にリザーブ領域へ直接書き込む。

デフォルトのヘッダリザベーションは 128 バイト、テールリザベーションは 32 バイト、バッチあたり 64 スロットを事前確保する。`block_byte` は指定ジオメトリが該当するプーブロックサイズを返し、`block_cap` は同一ブロックからヘッダ・テールリザベーションを差し引いた後のペイロード容量を返し、`cfg_fits_block` は受信ジオメトリが最大プーブロック（IPv6 定長ヘッダ含む）に収まるかを判定し、`max_block_byte` はプーブロック上限を示す。

### パースとフィルタリング

`Ipv6View::parse` は定長 IPv6 ヘッダに対して 1 回の境界検査を行い、ヘッダに宣言されたペイロード長でビューを切り出す。バージョンが 6 でない、または宣言長がバッファを超える場合は `None` を返す。

`flow_hash` は単一パケットで変らないフィールドのみハッシュする：フローラベル、送信元/宛先アドレス、ネクストヘッダ、および定長ヘッダに直結する TCP/UDP/SCTP のポート。ペイロード長、トラフィッククラス、ホップリミットは含まないため、同一フローの異なるサイズのパケットは同一キューに振り分けられる。

ポート読み取りには転送層ヘッダが定長ヘッダに直結していることを要する。拡張ヘッダがある場合は `src_port` と `dst_port` が `None` を返し、ヘッダウォーキングは行わない。

`should_keep` は宛先アドレスのみでフィルタする。宛先アドレスがそのパケットが自ホスト向けかを決定するためである。`FilterCfg::strict` は `fe80::/10` 与 `ff00::/8` を同時に破棄する。非 IPv6 パケットは常に破棄される。

### フローアイデンティティ

`FlowKey` は GRO と mux が共有するフローアイデンティティである。`FlowKey::new(src, dst)` は 2 つの `u128` アドレスでアドレスペアのみを含むキーを構築し、`addr_hash` はアドレスペアのハッシュを返す。mux フローキャッシュはこれでグループを選択する。フィールドは内部実装であり、公開 API には含まれない。

### チェックサム

チェックサム実装は RFC 1071 に従い、ネイティブエンドアンで 32 ビットワードを 8 つの並列 `u64` 累加レーン上で和算し、16 ビットへフォールドする。これにより長い依存チェーンを回避し、自動ベクトル化にも対応する。

- `inet_csum` はバイト列を呼び出し側が指定した初期和に累加する。
- `ipv6_pseudo_sum` は IPv6 疑似ヘッダの和を累加する。`compute_partial_csum` はオフロード HW が直接継続計算できる部分和を返す。
- `fill_l4_csum` は定長 IPv6 の TCP/UDP パケットを受け付け、チェックサムフィールドをその場でゼロ化してから完全値を書き込む。ヘッダが切り詰められている、長さフィールドが矛盾している、プロトコルが非対応の場合は `false` を返し、パケットは一切変更しない。
- 計算結果が 0 の場合は `0xffff` を書き、対向がゼロフィールドを「チェックサム無効」と解釈することを防ぐ。

### 受信コalesce

`GroTable::coalesce` は 1 バッチ内において 6 タプル（`NetId` 含む）で同一フローのセグメントを線形にマージし、生存パケットの元の順序を保持する。マージされた数を返す。

データを持つ TCP ACK セグメントのみをマージ対象とし、ハンドシェイク、 unlink、その他のフラグ付きセグメントは対象外。UDP はデフォルトでマージせず、`coalesce_with(batch, true)` で有効化される。UDP セグメンテーションオフロードをネゴシエート済みの送信パス向け。

コalesce は IPv6 の 16 ビットペイロード長上限とプーブロック上限を遵守する。超過時は現在の集約を終了し、以降のセグメントが新しい集約ヘッダとなる。変更された各集約はバッチ終了時に転送層チェックサムを 1 回のみ再計算し、未変更のパケットは元のチェックサムを維持する。

`UDP_GSO_SEG_MAX` はカーネルが 1 つの UDP GSO スーパーパケットで受け入れるセグメント上限（旧カーネルでは 64）。送信側コalesce はこれを超過してはならない。

### 送信セグメンテーション

`gso_split` は TCP/UDP スーパーパケットを `PktMeta::gso_size` ごとに分割し出力バッチへ追記する。最後のセグメントが残りバイトを取得する。各セグメントはソースパケットの `net_id` と `flow_hash` を継承し、GSO 記述子をクリアする。`gso_split_with` はセグメントごとのヘッダ・テールリザベーションを指定でき、キューが自らのジオメトリコミットメントを実行するのに使う。

`GSO_SEG_MAX` は 1 回の展開におけるセグメント数を制限し、極端に小さい `gso_size` で 1 パケットが数万回の割り当てに膨らむのを防ぐ。ゼロペイロードのスーパーパケットも通常パケット 1 個を生成する。TCP セグメンテーションはシーケンス番号をインクリメントし、`FIN`/`PSH` は最終セグメントのみ保持する。先頭セグメントは `CWR` を保持する。

セグメンテーション失敗時、出力バッチに既に追記された先頭セグメントは残ったまま存在するため、呼び出し側はバッチをロールバックまたは破棄しなければならない。未完成品をワイヤーに乗せてはならない。

`wire_ready` はバッチ全体をオフロード HW なしで直接送信可能な形態に書き換える：スーパーパケットを元の順序でセグメントに置き換え、未記入のチェックサムをその場で完成させる。書き換え不能なパケットはバッチから除去し、ラウンド全体を失敗にしない。残る各パケットがそのままでワイヤーに乗れることが求められるためである。オフロードパケットが無い場合は記述子チェック 1 回のみ行い、データには触れない。

### テストユーティリティ

`test-util` 機能はチェックサムが正しい `udp6`、`udp6_flow`、`tcp6` のパケットビルダ、およびアドレスとポートを交換してチェックサムを再計算する `echo_swap` を提供する。テスト、サンプル、ベンチマークスイートで共有される。

## 使用方法

以下のフローは `examples/pkt_pool.rs` と一致する：プールから 1 パケットを割り当て、IPv6/UDP ペイロードを書き込み、ヘッダをパースし、チェックサムを補完する。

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("IPv6 パケットではありません")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // チェックサムフィールドはもともとゼロであり、fill_l4_csum がその場で補完する。
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("チェックサム計算に失敗".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## 接口

### `PktPool::alloc_one`

`headroom + tailroom + cap` で最小の可用サイズ階層を選択し、空パケットを 1 個割り当てる。三者が全てゼロ、加算オーバーフロー、またはどの階層にも収まらない場合は `NoSpace` を返す。サイズ階層は要求より大きくなる場合があり、余分はテールリザベーションに合流される。

### `PktBuf::rx_buf_mut`

`head - prefix` からブロック末尾までの書き込み可能ウィンドウを返す。バイトは「未初期化の可能性あり」の状態で保持される。バックエンドはカーネルのリードポインタをこのウィンドウに直接置き、事前にゼロクリアしない。

### `PktBuf::commit_rx`

受信呼び出しが戻った後、実際に書き込まれた `total` バイトをペイロードとしてコミットし、先頭を `prefix` だけ前進させる。これは `unsafe` メソッドであり、`true` を返す場合、カーネルは当該ウィンドウの先頭 `total` バイトを必ず初期化済みでなければならない。

### `PktBuf::put_payload`

バイト列をペイロードテールに追記する。目標領域へ直接書き込み、事前ゼロクリアはしない。容量不足時は `false` を返し、パケットは変更されない。

### `PktBatch`

`new` は 1 バッチ分のスロットを事前確保し、`with_capacity` は容量をカスタマイズする。`drain` と `drain_prefix` は基底ベクタを保持しつつ要素を空にする。`retain` は条件を満たすパケットをその場で保持する。バッチは `TunBatch` も実装しているため、`alloc_one` で所属プールから直接割り当てられる。

### `Ipv6View::parse`

定長 IPv6 ヘッダをパースし、宣言ペイロード長を検証する。返されるビューはパケットのプレフィックスを借用するため、以降の読み書きは借用を早めに解放すべきである。

### `Ipv6View::should_keep`

宛先アドレスで保持可否を判定する。独立関数 `should_keep(pkt, cfg)` と等価であり、後者は単にパースと判定の組み合わせである。

### `Ipv6View::flow_hash`

フローハッシュを返す。キュー選択とフローアフィニティ維持に使う。拡張ヘッダがある場合もエラーにはならない。ポート部分は読み取り不可として扱うのみ。

### `FlowKey`

GRO と mux が共有するフローアイデンティティ。`FlowKey::new(src, dst)` は 2 つの `u128` アドレスでアドレスペアのみを含むキーを構築し、`addr_hash` はアドレスペアのハッシュを返す。mux フローキャッシュのバケット割当に使う。フィールドは内部実装であり、公開 API に属さない。

### `fill_l4_csum`

定長 IPv6 の TCP/UDP パケットについてチェックサムを補完する。本 crate が完全デコードできる転送層ヘッダのみを受け付け、その他のプロトコルまたは不正パケットは `false` を返す。

### `GroTable::coalesce`

その場でコalesce し、マージ数を返す。`coalesce_with(batch, udp)` で UDP マージの可否を制御する。UDP セグメンテーションオフロードをネゴシエートしていない送信パスは `false` を渡すべき。

### `gso_split` / `gso_split_with`

記述子に従いスーパーパケットを分割し出力バッチへ追記する。デフォルトは 128/32 バイトのリザベーション。キューが別ジオメトリをコミットしている場合は `gso_split_with` を使う。

### `GSO_SEG_MAX`

1 回の `gso_split` 展開におけるセグメント数の上限。固定で 2048。

### `wire_ready`

バッチ内の GSO 付きまたはチェックサム未記入のパケットを全て、そのままワイヤーに出せる通常パケットへ書き換える。オフロードパケットが無い場合はオーバーヘッドはパケットあたり記述子チェック 1 回のみ。

### チェックサム補助関数

- `inet_csum(data, initial)`：バイト列を RFC 1071 に従い呼び出し側の 64 ビット初期和に累加する。
- `csum_fold(acc)`：64 ビット累加器を 16 ビット 1 補数加和にフォールドする。
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`：IPv6 疑似ヘッダの部分和。
- `compute_partial_csum(...)`：オフロード HW が直接継続計算できるチェックサムシードを返す。

### プロトコル定数

`IPV6_HDR_LEN` は 40。`PROTO_TCP`、`PROTO_UDP`、`PROTO_ICMPV6` はそれぞれ 6、17、58。パケット構築とパース判定に使用する。

### ジオメトリとフィルタリング補助関数

- `block_byte(headroom, tailroom, mtu)`：当該ジオメトリが該当するプーブロックのバイト数を返す。収まらない場合は `None`。
- `block_cap(headroom, tailroom, mtu)`：当該プーブロックからヘッダ・テールリザベーションを差し引いたペイロード容量を返す。収まらない場合は `None`。
- `cfg_fits_block(headroom, tailroom, mtu)`：受信ジオメトリが最大プーブロックに収まるかを判定する。IPv6 定長ヘッダは考慮済み。
- `max_block_byte()`：プーブロックの上限。
- `should_keep(pkt, cfg)`：パケットをパースして保持可否を判定する。`FilterCfg::strict()` はリンクローカルとマルチキャスト宛先アドレスを破棄する。

### テストパケットビルダ

`test-util` 機能は `udp6`、`udp6_flow`、`tcp6`、`echo_swap` をエクスポートする。これらはチェックサムが正しいパケットを生成し、テスト・サンプル・ベンチマークスイートで再利用する。リリースビルドには含まれない。

## 依存

- [itun_trait](https://crates.io/crates/itun_trait)：パケットとバッチの契約、`PktMeta`、`TunError`。
- [hio_buf](https://crates.io/crates/hio_buf)：ページアライメントブロックプールとサイズ階層化。
- [ihash](https://crates.io/crates/ihash)：フローハッシュ。

## 性能ベンチマーク詳細

${ ./bench/detail.md }

# itun_mac

macOS の `utun` バッチベクタ送受信とネイティブ BSD 制御バックエンド。

XNU の `recvmsg_x` / `sendmsg_x` を用いて 1 システムコールで最大 64 パケットを送受信し、2 セグメントの `iovec` で 4 バイトのプロトコルファミリヘッダと IPv6 有効荷重を分離する。受信パスでは有効荷重を移動もクリアもしない。

制御プレーンは BSD `ioctl` と `PF_ROUTE` ルーティングメッセージを直接使用し、`ifconfig` や `route` プロセスを起動しない。

## パフォーマンス評価

${ ./bench.md }

## コア機能

### バッチ送受信

`utun` 制御ソケット 1 つが 1 キューに対応する（設定されたキュー数に関係ない）。マルチコアが必要な場合は、上位レイヤーが単一キュー上でフローハッシュによりファンアウトする。

`MacTunQueue` はオープン時に非公開シンボル `recvmsg_x` と `sendmsg_x` を探索する：

- シンボルが利用可能な場合、1 回の呼び出しで最大 64 パケットを移動する。
- サンドボックスがシンボルを隠している場合、自動的に 1 パケット毎の `recvmsg` / `sendmsg` にフォールバックする。

受信スロットはプールのパケットを事前割り当てし、2 番目の iovec がパケット有効荷重を直接指し、1 番目は 4 バイトのプロトコルファミリスクラッチ領域を指す。カーネルの書き込み完了後は実際のリングのみを提出し、コピーもクリアもしない。

送信時は各スロットで IPv6 ファミリマーカを復元し、2 セグメントの iovec で送信する。受信ラウンド 1 回でこれらのスクラッチスロットが上書きされるため、各送信時に書き戻す。

空キューは `hio` の kqueue 就绪待ちでサスペンドする。直ちにパケットを受信したキューはまず数回即時リトライしてからサスペンドする。`hio` が無いランタイムでは `NotSupported` を返す。

受信スロットが収容可能なフレーム長はプールのブロックサイズからヘッダおよびテールの予約を引いた値で決まるため、`mtu_bound` はブロックサイズより小さい場合がある。限界を超えるフレームは受信されない。

### 制御プレーン

`MacTunCtl` がインターフェースの起動/停止、MTU、IPv6 アドレスおよびルーティングを管理する：

- インターフェースフラグと MTU は `SIOCGIFFLAGS` / `SIOCSIFMTU` を経由する。
- アドレスは `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` を経由し、追加時は `IN6_IFF_NODAD` を付ける。
- ルーティングは `PF_ROUTE` ソケット上の `RTM_ADD` / `RTM_DELETE` を経由する。

アドレスのプレフィックス変更時は旧形状を先に削除してから追加する。Darwin は 2 回目のエイリアスを受け入れつつ旧マスクを保持するためである。アドレス削除はカーネルのルーティングエントリを書き換えず、スナップショット上でそれを固定していた優先ソースのみをクリアする。カーネルはそのエントリを保持しシステムに別のソースアドレスを選択させるため、書き戻すとむしろルーティングが削除される可能性がある。

アドレスのプレフィックス変更時に、それを固定していたルーティングは先に取得され、アドレスが再設定された後に再インストールされる：

- 削除失敗：スナップショットをソースなし形態に変更する。
- 削除は成功したがソース付き再追加が失敗した場合：ソースなしルーティングを可能な限り再追加して目的地のブラックホールを回避する。このフォールバックも失敗した場合のみスナップショットから当該エントリを削除する。

ルーティングスナップショットは各宛先プレフィックスにつき 1 件のみ保持する（ルーティングソケットは宛先＋マスクでマッチするため）。追加時に `EEXIST` が返るのは既存ルーティングがそのプレフィックスを所有していることだが、本ハンドルがインストールしたとは限らないためスナップショットに記録しない。削除時もスナップショットに記録された宛先のみ発行し、ホスト自身のルーティングを誤削除することを防ぐ。

## 使用方法

`utun` のユニット名はカーネルが割り当てるため、先にキューをオープンして名前を取得し、その名前・MTU・キューが許容できる上限を制御プレーンに渡す：

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // 制御プレーンが先に MTU を適用しインターフェースをアップする。
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

パケットの送受信は他のバックエンドと同一：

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

## 権限

`utun` 制御ソケットの作成、インターフェースフラグと MTU の変更、アドレスおよびルーティングの追加・削除には root 権限が必要。

権限不足時はエラーが `TunError::PermissionDenied` にマッピングされる。crate 自身は権限昇格を行わない。システムサービスとして実行する、あるいは権限昇格が必要な場合は、`itun` の `hot` 機能と組み合わせて [elev](https://crates.io/crates/elev) を使用可能。

## インターフェース

### `MacTunQueue::open`

`TunCfg` に従って `utun` キューを 1 つオープンする。名前が空または `utun` の場合はカーネルがユニットを割り当て、`utun<N>` は指定ユニットを要求する。設定が不正、受信パケットのサイズ構成がプールブロックに収まらない、ソケット設定が失敗した場合にエラーを返す。バッファチューニングの失敗はオープンには影響しない。

### `MacTunQueue::name`

カーネルが割り当てたインターフェース名を返す。

### `MacTunQueue::mtu_bound`

現在のプールブロックと予約を差し引いた後で受信可能な最大 MTU を返す。制御プレーンはこれを用いて受信時に切り詰められる MTU を拒否する。

### `MacTunCtl::open`

制御プレーンをオープンし、MTU を適用してインターフェースをアップする。`max_mtu` は通常 `queue.mtu_bound()` を渡す。MTU が IPv6 の最小値を下回ると `InvalidMtu`、上限を超えると `NoSpace` が返される。

### `MacTunCtl` の `TunCtl` 実装

`name`、`if_idx`、`mtu`、`set_mtu`、アドレスおよびルーティングの追加・削除と読み戻しを提供する。アドレスとルーティングの削除はいずれもべき等。ルーティングは宛先でマッチする。

## 依存

- [itun_trait](https://crates.io/crates/itun_trait)：キュー、制御プレーン、アドレス型。
- [itun_pkt](https://crates.io/crates/itun_pkt)：プール、IPv6 パース、チェックサムとフラグメンテーション。
- [hio](https://atomgit.com/net3/hio)：`watch` 機能で提供する kqueue 就绪待ち。
- [libc](https://crates.io/crates/libc)：Darwin 制御ソケット、ioctl とルーティングメッセージ。

## パフォーマンス評価明細

${ ./bench/detail.md }

# itun_win

Windows Wintun 共有メモリリングと IP Helper 制御バックエンド。

`wintun.dll` を動的にロードし、読み取りイベントを `hio` の IOCP 待機パッケージ機構に接続し、共有リングとプールパッケージ間で1回分の必要なコピーを行う。

制御面はインターフェース LUID で IP Helper を呼び出し、MTU を設定し、重複アドレス検出を無効化し、IPv6 アドレスとルーティングを管理する。

## 性能評価

${ ./bench.md }

## コア機能

### Wintun の動的バインディング

`Wintun` は初回使用時にライブラリをロードし全エントリポイントを解決し、ホットパスでは関数ポインタのみを呼び出す。

デフォルトのロード順序：

1. 環境変数 `ITUN_WINTUN_DLL` で指定されたパス。
2. 実行ファイルの同じディレクトリにある `wintun.dll`。
3. システムのデフォルト検索順序。

最初の2ステップを優先実行することで、悪意のある `PATH` 項目による素のファイル名での DLL ハイジャックを防止する。デフォルト検索を完全に回避する場合は、デプロイ時に環境変数を設定するか、DLL を実行ファイルの隣に配置すること。

同名アダプタが存在する場合は直接オープンし、なければ作成する。アダプタ GUID は名前から導出され、再起動後もアイデンティティが安定して維持される。

Wintun の各アダプタには1組の共有リングしかなく、`queue_cnt` が何に設定されていても1つのキューのみをオープンし、マルチコアは上位層がフローハッシュでファンアウトする。1つのアダプタに1つのセッションのみを許可し、同名アダプタが別のプロセスでオープンされた場合は `AlreadyExists` を返す。

### パケット受信

`WinTunQueue` は受信リングからパケットを取得し、IPv6 を解析・フィルタリングした後にプールパッケージにコピーし、即座にリングスロットを解放する。

リングが空の場合は、セッションの read-wait イベントを `hio` の IOCP 待機パッケージブリッジに渡し、ポーリングスレッドを占有しない。同期イベントはディスコネクトやエラーを報告しないため、待機には 1 秒の上限を設ける。次のパケット受信で消失したアダプタを `ERROR_HANDLE_EOF` に変換し、永久にハングしない。

1回の受信処理は最大 64 ラウンドまで処理し、フィルタリングストームでコア全体を占有するのを防ぐ。このラウンドでまだパケット未取得の場合は待機し、取得済みであれば即座に呼び出し元に返す。

### パケット送信

Wintun にはセグメント分割やチェックサムオフロードがなく、送信前に `wire_ready` で GSO スーパーパケットを通常のセグメントに分割し、チェックサムを補完する。

その後、各パケットについて送信リングのスロットを予約し、ペイロードをコピーしてコミットする：

- リングが満杯の場合はまず実行権を数回先送りし、アダプタスレッドが排空する時間を確保する。
- 依然満杯の場合は残りのパケットを次ラウンドに持ち越し、送信済み数を返す。
- ペイロードなしのパケットは消費済みとみなす。

失敗時はコミット済みの先行パケットをバッチの外に保持し、呼び出し元がこれらのエントリを破棄することで、リトライによる重複を防止する。

### 制御面

`WinTunCtl` はインターフェース LUID でアドレス付けし、アダプタの改名でコマンドが別のインターフェースにリダイレクトされることはない。

オープン時にインターフェース行を設定する：

- `DadTransmits = 0` とし、新規アドレス作成時に重複アドレス検出の待機が不要になる。
- ルーティングアドバタイズとマネージド/ステートフル設定を無効化し、システムがトンネルに注入した後に削除されるアドレスを回避する。
- `NlMtu` に設定値を使用。

アドレスとルーティングのスナップショットはオープン時にカーネルからシードされ、デバイスの再オープン時も冪等性を維持する：

- アドレス追加時に既存だがプレフィックスが異なる場合、既存行を読み取り新しいプレフィックスに更新する。
- 存在しないアドレスの削除は成功とみなす。
- ルーティングはインターフェース、宛先プレフィックス、ネクストホップでアドレス付け；`MIB_IPPROTO_NETMGMT` のオンリンク行のみをインストールおよび削除する。
- ルーティング削除時はスナップショットに記録された宛先プレフィックスのみを適用し、`open` 後に他のプロセスが作成した行を誤って削除するのを防ぐ。
- システムがインターフェースアドレス用に自動作成した行は書き換えや削除の対象にならない。
- Windows のフォワード行には優先ソースフィールドがなく、`pref_src` はキャッシュの差分にのみ関与する；メトリックは競合行に対して要求値を書き戻す。

## 使用

デフォルト検索順序でオープン：

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL パス指定：

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // パスが存在しないかライブラリがロードできない場合、LibLoad を返す。
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

パケットの送受信は他のバックエンドと同様：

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

## 権限とデプロイ

Wintun アダプタの作成またはオープン、インターフェースおよび IP Helper アドレス/ルーティングの設定には管理者権限が必要。

`wintun.dll` はプログラムとともにデプロイする必要がある；ロード失敗は `Error::LibLoad`、エントリポイント欠如は `Error::Symbol` を返す。権限不足時は Win32 ステータスが `TunError::PermissionDenied` にマッピングされる。

crate は自動的に権限を昇格せず、ドライバパッケージをアンインストールすることもない：Wintun ドライバはマシンレベルの共有リソースであり、デプロイ側で管理する。

## インターフェース

### `itun_win::open`

デフォルト検索順序で Wintun をロードし、アダプタをオープンまたは作成し、セッションを開始して `(WinTunCtl, Vec<WinTunQueue>)` を返す。設定が不正、ジオメトリがプールブロックに収まらない、ライブラリロード失敗、または Win32 呼び出し失敗の場合はエラーを返す。

### `itun_win::open_with_dll`

`open` と同じだが、明示的なパスから DLL をロード；パスが利用不可の場合 `LibLoad` を返す。

### `DLL_ENV`

DLL パス上書き用の環境変数名、値は `ITUN_WINTUN_DLL`。

### `WinTunQueue`

`TunQueue<Batch = PktBatch>` を実装、`queue_idx` は常に 0。受信はプールパッケージにコピー、送信はパケット分割後共有リングに書き込む。

### `WinTunCtl`

`TunCtl` を実装、`name`、`if_idx`、`mtu`、`set_mtu`、アドレスとルーティングの追加/削除/読み戻しを提供。MTU はオープン値を超えてはならない；存在しないアドレスやルーティングの削除は成功とみなす。

## 依存

- [itun_trait](https://crates.io/crates/itun_trait)：キュー、制御面、アドレス型。
- [itun_pkt](https://crates.io/crates/itun_pkt)：プール、IPv6 解析、`wire_ready` セグメント分割。
- [hio](https://atomgit.com/net3/hio)：`watch` フィーチャによる IOCP 待機パッケージブリッジ。
- [windows-sys](https://crates.io/crates/windows-sys)：Wintun ロードと IP Helper 呼び出し。

## 性能評価詳細

${ ./bench/detail.md }

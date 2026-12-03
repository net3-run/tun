# itun_win

Unaza e kujtesës së ndarë Wintun në Windows dhe backend-i i kontrollit IP Helper.

Ngarkon dinamikisht `wintun.dll`, lidh eventin e leximit me mekanizmin e paketave të pritjes IOCP të `hio` dhe kryen një kopjim të nevojshëm midis unazës së ndarë dhe paketave të pool-it.

Plani i kontrollit thërret IP Helper sipas LUID-së së ndërfaqes, konfiguron MTU-në, çaktivizon zbulimin e adresave të dyfishta dhe menaxhon adresat dhe rutat IPv6.

## Vlerësimi i performancës

${ ./bench.md }

## Aftësitë kryesore

### Lidhja dinamike me Wintun

`Wintun` ngarkon librarinë gjatë përdorimit të parë dhe zgjidh të gjitha pikat e hyrjes; në shtegun e nxehtë kryen vetëm thirrje përmes pointerëve të funksioneve.

Rendi parazgjedhur i ngarkimit:

1. Shtegu i specifikuar nga variabli i mjedisit `ITUN_WINTUN_DLL`.
2. `wintun.dll` në të njëjtën direktori me skedarin ekzekutues.
3. Rendi parazgjedhur i kërkimit të sistemit.

Dy hapat e parë kryhen së pari për të shmangur rrëmbimin e DLL-së përmes emrit të thjeshtë të skedarit nga elemente keqdashëse në `PATH`; kur duhet shmangur plotësisht kërkimi parazgjedhur, gjatë vendosjes duhet të caktohet variabli i mjedisit ose DLL-ja duhet të vendoset pranë skedarit ekzekutues.

Nëse ekziston tashmë një adapter me të njëjtin emër, ai hapet drejtpërdrejt; përndryshe krijohet. GUID-i i adapterit rrjedh nga emri, kështu që identiteti mbetet i qëndrueshëm pas rindezjes.

Wintun ka vetëm një çift unazash të ndara për secilin adapter, prandaj, pavarësisht nga vlera e konfiguruar për `queue_cnt`, hapet vetëm një radhë; shpërndarja në shumë bërthama kryhet nga shtresa e sipërme përmes degëzimit sipas hash-it të rrjedhës. Një adapter lejon vetëm një sesion; kur një adapter me të njëjtin emër hapet nga një proces tjetër, kthehet `AlreadyExists`.

### Marrja e paketave

`WinTunQueue` merr paketat nga unaza e marrjes, i analizon dhe filtron sipas IPv6-it, i kopjon në paketa të pool-it dhe pastaj liron menjëherë slotet e unazës.

Kur unaza është bosh, eventi read-wait i sesionit i dorëzohet urës së paketave të pritjes IOCP të `hio`, pa zënë një thread sondazhi. Eventet sinkrone nuk raportojnë shkëputje apo gabime, prandaj pritja ka një kufi prej 1 sekonde; marrja e radhës e shndërron zhdukjen e adapterit në `ERROR_HANDLE_EOF` dhe nuk mbetet pezull përgjithmonë.

Një marrje e vetme kryen së shumti 64 raunde përpunimi, për të shmangur që një stuhi filtrimesh të zërë një bërthamë të tërë; pritet vetëm nëse në raundin aktual nuk është marrë ende asnjë paketë, ndërsa nëse është marrë paketë, kthehet menjëherë te thirrësi.

### Dërgimi i paketave

Wintun nuk ka offload për segmentim apo checksum-e; para dërgimit, `wire_ready` ndan super-paketat GSO në segmente të zakonshme dhe plotëson checksum-et.

Pastaj, për secilën paketë rezervohet një slot në unazën e dërgimit, kopjohet ngarkesa dhe kryhet dorëzimi:

- Kur unaza është plot, lihet disa herë e drejta e ekzekutimit për t'i dhënë kohë thread-it të adapterit që ta zbrasë.
- Nëse është ende plot, paketat e mbetura ruhen për raundin tjetër dhe kthehet numri i paketave të dërguara.
- Paketat me ngarkesë boshe konsiderohen drejtpërdrejt si të konsumuara.

Në rast dështimi, paketat në krye, tashmë të dorëzuara, mbeten jashtë batch-it; thirrësi i hedh këto elemente për të shmangur dyfishimet nga riprovimi.

### Plani i kontrollit

`WinTunCtl` adresohet sipas LUID-së së ndërfaqes, kështu që riemërtimi i adapterit nuk i ridrejton komandat te një ndërfaqe tjetër.

Gjatë hapjes, rreshti i ndërfaqes vendoset si më poshtë:

- `DadTransmits = 0`, kështu që adresat e reja nuk duhet të presin zbulimin e adresave të dyfishta.
- Çaktivizohen njoftimet e router-it dhe konfigurimi i menaxhuar/me gjendje, për të shmangur që sistemi të injektojë adresa që tuneli do t'i fshijë më pas.
- `NlMtu` përdor vlerën e konfiguruar.

Snapshot-et e adresave dhe rutave inicializohen nga kerneli gjatë hapjes, kështu që rihapja e pajisjes mbetet idempotente:

- Kur shtohet një adresë, nëse ajo ekziston tashmë, por me prefiks tjetër, lexohet rreshti ekzistues për ta përditësuar me prefiksin e ri.
- Fshirja e një adrese që nuk ekziston konsiderohet sukses.
- Rutat adresohen sipas ndërfaqes, prefiksit të destinacionit dhe hop-it të radhës; instalohen dhe fshihen vetëm rreshtat on-link me `MIB_IPPROTO_NETMGMT`.
- Për fshirjen e rutave përdoren vetëm prefikset e destinacionit të regjistruara në snapshot, për të shmangur fshirjen gabimisht të rreshtave krijuar nga procese të tjera pas `open`.
- Rreshtat e krijuar automatikisht nga sistemi për adresat e ndërfaqes nuk ndryshohen dhe nuk fshihen.
- Rreshtat e forward-imit në Windows nuk kanë fushë për burimin e preferuar; `pref_src` merr pjesë vetëm në krahasimin e ndryshimeve të cache-it, ndërsa metrika në rreshtat konfliktues rishkruhet me vlerën e kërkuar.

## Përdorimi

Hapja sipas rendit parazgjedhur të kërkimit:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Specifikimi i shtegut të DLL-së:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Kthehet LibLoad nëse shtegu nuk ekziston ose libraria nuk mund të ngarkohet.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Marrja dhe dërgimi i paketave janë të njëjta si në backend-et e tjera:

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

## Lejet dhe vendosja

Krijimi ose hapja e adapterit Wintun, konfigurimi i ndërfaqes dhe i adresave/rutave me IP Helper kërkojnë të drejta administratori.

`wintun.dll` duhet të shpërndahet me programin; dështimi i ngarkimit kthen `Error::LibLoad`, ndërsa mungesa e një pike hyrjeje kthen `Error::Symbol`. Kur të drejtat janë të pamjaftueshme, statusi Win32 mapohet në `TunError::PermissionDenied`.

Crate-i nuk i ngre vetë privilegjet dhe nuk çinstalon paketën e driver-it: driver-i Wintun është një burim i ndarë për të gjithë makinën dhe menaxhohet nga vendosësi.

## Ndërfaqet

### `itun_win::open`

Ngarkon Wintun sipas rendit parazgjedhur të kërkimit, hap ose krijon adapterin, nis sesionin dhe kthen `(WinTunCtl, Vec<WinTunQueue>)`. Kthen gabim nëse konfigurimi është i pavlefshëm, gjeometria nuk futet në blloqet e pool-it, ngarkimi i librarisë dështon ose dështon një thirrje Win32.

### `itun_win::open_with_dll`

E njëjta me `open`, por DLL-ja ngarkohet nga një shteg eksplicit; nëse shtegu nuk është i përdorshëm, kthehet `LibLoad`.

### `DLL_ENV`

Emri i variablit të mjedisit për mbishkrimin e shtegut të DLL-së; vlera është `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementon `TunQueue<Batch = PktBatch>` dhe `queue_idx` është gjithmonë 0. Në marrje, paketat kopjohen në paketa të pool-it; në dërgim, segmentohen dhe shkruhen në unazën e ndarë.

### `WinTunCtl`

Implementon `TunCtl`, duke ofruar `name`, `if_idx`, `mtu`, `set_mtu`, shtimin dhe fshirjen e adresave e rutave, si dhe rileximin e tyre. MTU-ja nuk mund të jetë më e lartë se vlera e hapjes; fshirja e një adrese ose rute që nuk ekziston më konsiderohet sukses.

## Varësitë

- [itun_trait](https://crates.io/crates/itun_trait): radhët, plani i kontrollit dhe llojet e adresave.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool-i, analiza e IPv6 dhe segmentimi me `wire_ready`.
- [hio](https://atomgit.com/net3/hio): ura e paketave të pritjes IOCP e ofruar nga veçoria `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): ngarkimi i Wintun dhe thirrjet IP Helper.

## Detajet e vlerësimit të performancës

${ ./bench/detail.md }

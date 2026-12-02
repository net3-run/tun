# itun_mock

ያለ ሀይማኔት የሁለት አቅጣጫ የቪርችዋል ነገድ ነገድ ሞከራያሽ።

በሚሜሪ ውስጥ ሁለት የቪርችዋል ሻንቆችን በማገናኘት፣ የአስተዳዳሪ መብት፣ የክርክሪ ማሻገሪያ ወይም እውነተኛ መሣሪያ ሳያስፈልግ፣ ሙሉ የጥቅስ ማግኛ፣ ማጣሪያ፣ ማከፋፊያ፣ በክንፈት ግፊት እና የኮንትሮል ፕገን ሂደቶችን ማረካት ይቻላል።

ለአንድነት ፈተና፣ ለምሳሌ እና ለመለኪያ ስብስብ ይጠቅማል፤ በ Miri ውስጥም ሊሠራ ይችላል።

## መሠረታዊ አቅሞች

### ጥቅል ጫፎች

`MockTunPair::new` በ `TunCfg` መሠረት ሁለት ጫፎችን ይፈጥራል። እያንዳንዱ ጫፍ የራሱ ኮንትሮል ፕገን እና `queue_cnt` ቅጽሮች አሉት፤ ስም ባልሆነ ጊዜ ሁለቱ ጫፎች `mock0` እና `mock1` በየርቀቱ ይታቀዩ፣ ስም ቢተኩም ሁለቱም አንድ ስም ይጋራሉ፣ ምክንያቱም የሚያብራራው አንድ የቪርችዋል ሻንቅ ስለሆነ ነው።

ቅጽሮቹ በ `Rc<RefCell<..>>` ላይ የተመሠረቱ ነው፣ ሙሉው ውሽ `!Send` ሲሆን፣ እንደ ለራሱ የገደፈው አንድ-ጠርጎ ሠሪያ ጋር ተመሳሳይ ስለሆነ፣ ያፈጠረው ጠርጎ ላይ መኖር አለበት።

### ዴታ ፕገን

ወደ አንድ ጫፍ የሚላኩ ጥቅሶች በመጀመሪያ በዚያ ጫፍ ራሱ የጋሻ እና MTU ማጣሪያ ይያዙ፣ ከዚያም በ IPv6 ሃሪ ፌቲ ዋንድ ጥቅሶችን ወደ ተቀራኩ ጫፍ አንድ ቅጽር ይላካሉ፣ እውነተኛ የብዙ-ቅጽር ነገድ ነገድ RSS ባህሪን እንደሚያመሩ።

የፖል ቁሶች በተቀራኩ ጫፎች መካከል በቀጥታ ይሰጣሉ፣ መዞር አንድ ፖይንተርን ብቻ ይንቀሳቀሳል፣ የጭነት ባይቶችን አይቀዳድርም፤ ቁሱን ያለፈው ማህደሪያ ሲለቀቅ ወደ መጀመሪያው ፖል ይመለሳል።

እያንዳንዱ ቅጽር ከፍተኛው `QUEUE_CAP` (64) ጥቅሶችን ይይዛል፦

- `send_batch` ቢጣቢ የሚገቡና በተደረጃ የተመሩ ግድግዳዎችን ብቻ ይቀበላል፤ የመጀመሪያው ጥቅስ ሳይገባ ከሆነ 0 ይመልሳል፣ የቀሩት በባቡ ይቆዩ።
- `recv_batch` በባዶ ቅጽር ላይ ይቆመናል፣ ተቀራኩ ጫፍ እስኪጽፍና እስኪተነብስ ድረት፤ በክንፈት ግፊት እና ማቋቋሚያ ጥበቃን ለማረጋገጥ ይጠቅማል።

መላኪያ እና ተቀባይ ጫፎች ሁለቱም የጋሻ እና ከ MTU በላይ ማጣሪያ ያካሄዳሉ፤ እውነተኛው ኋላ ክፍል በተቀባይ ጫፍ ብቻ ያጣራል፣ ተከላካዩ ይጠንቁቃል።

ጥቅስ ማግኛ የላኪያውን `PktMeta` ቀጥተኛ በመጠቀም፣ `net_id` እና GSO መግለጫ ጨምሮ፣ እውነተኛ መሣሪያ መግለጫን እንደሚመልሳት አያመራም። በከባድ መሣሪያ ውሽ ላይ የተመሠረቱ ፈተናዎች በተከላካዩ ብቻ ይሰሩ።

እያንዳንዱ ጫፍ ቅጽር ቁጥር በትክክል `queue_cnt` ነው፣ ስለዚህ የብዙ-ቅጽር ማከፋፈያ ምሳሌዎች Linuxን ብቻ ይወክላሉ፤ macOS እና Windows እውነተኛ ኋላ ክፍሎች አንድ ቅጽር ብቻ ይክፈታሉ።

### ኮንትሮል ፕገን

`MockTunCtl` በሚሜሪ ውስጥ MTU፣ የቪርችዋል IPv6 አድራሻዎች እና ሮቹንግ ሰንጠረዛን ያስገድዳል፣ በቀጥታ ተመለስ-ማነባት የሚያረጋግጥ የሞቅ ቁልፍ ሜካኒዝም ይሸልማል። ማለት ከእውነተኛ ኋላ ክፍል ጋር ይስማማል፦

- አንድ አድራሻ አንድ ፊት፣ አንድ መክሀ ፊት አንድ ሮቹ፣ ማግገጥ በአወቃቀር ይሰራል።
- የግንኙነት ባህላዊ፣ የጉሮፒ ታልቅ፣ የመገለል እና ያልተገለጸ አድራሻዎች `NotSupported` ይመልሳሉ።
- አድራሻን ማግገጥ የተቆጫ ሮቹን ቅድሚያ ያለውን ምንጭ ያጽዳል።
- `add_route` metric ሲለይ በቀጥታ ያሻውራል፣ ከ Linux እና Windows ጋር ይስማማል፤ macOS ጥሩ ረቂቅ ይጠብቃል፣ metric መቀየር `sync_route_li` አንድ ማግገጥ እና አንድ ማከል ያስፈልጋል።
- `del_route` በመክሀ ፊት ላይ ያገግታል፣ ከ macOS እና Windows ጋር ይስማማል፤ Linux በመክሀ ፈንዝዋ metric ሲሞላ ውብስት ረቂቆችን ብቻ ያገግታል።
- ፊትን መቀየር ቅድሚያ ያለውን ምንጭ አይቆጥብም፣ ከ macOS እና Windows ጋር ይስማማል፤ Linux ይቆጥባል።
- `norm_route` እንደ Linux metric `0`ን ወደ `1024` ያሽፍታል።

ተከላካዩ የ Linux metric ማሸፋፊያ ህግን ይጠቀማል፣ አንድ ወገን ምልክታ በሦስት ኋላ ክፍሎች ላይ እንዲመሳሰል ያደርጋል፤ `del_addr` የተቆጫ ሮቹን ቅድሚያ ያለውን ምንጭ ያጽዳል፣ ከ Linux እና macOS ጋር ይስማማል። ጠባቃ የ Linux ሮቹ ማግገጥ ማለት ሲያስፈልግ፣ በ mux ፈተና ውስጥ ያለውን የመሣሪያ ተከላካይ ይጠቀሙ።

ሲከፈት `vnet_hdr` 10 ባይት ርእስ ዘይግ እና ቅጽር ቁጥር ከፍተኛ 256ን ያረጋግጣል፣ ከ Linux ጋር ይስማማል። `set_mtu` ከ IPv6 ዝቅተኛው ከቀነሰ ወይም ከክፈት ጊዜ MTU ከፍ ከሆነ ይከላከላል፦ የጥቅስ ማግኛ መስኮት ሲከፈት ቀድሞ ታወቅ ሲሆን፣ እንደ እውነተኛ መሣሪያ እንደሆነ እንደ አዲስ መክፈቱን ብቻ መስፋት ይቻላል።

## መጠቀም

በታች ያለው ቅድመ-ጥቅስ ከ `examples/pair_echo.rs` ጋር ይስማማል፦ ለአንድ ጫፍ አድራሻ መጨመር፣ ከሌላው ጫፍ አንድ IPv6/UDP ጥቅስ መላክ፣ ከዚያም በተቀራኩ ጫፍ ማግኘት እና ኮንትሮል ፕገንን ማንበስ።

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// አንድ IPv6/UDP ጥቅስ ማስቀመጥ፤ ሞከራ መሣሪያ በ IPv6 ርእስ ብቻ ያጣራል እና ይከፋፈላል።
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

    // ተቀራኩ ጫፍ በ IPv6 ሃሪ ፌቲ ዋንድ ጥቅሶችን ይገላበጣል፣ አንድ ቅጽር ከሆነ በእገድ ይወድቃል።
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "የላኩ {sent} ጥቅሶች፣ የተቀበሉ {got} ጥቅሶች፣ የመጀመሪያ ጭነት {} ባይት",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}፣ አድራሻ={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## መተላለፊያ

### `MockTunPair::new`

በመገናኛ መሠረት ሁለት ጫፎችን ይገነባል። መገናኛ ክፉ ከሆነ፣ የጥቅስ ማግኛ ቅርጽ በፖል ቁስ ውስጥ አይገባም፣ `vnet_hdr` ርእስ ዘይግ ከ 10 ባይት ትንሽ ከሆነ፣ ቅጽር ቁጥር 0 ወይም ከ 256 ከፍ ከሆነ ስህተት ይመልሳል፣ ነጥብ-ተገነባ ውሽ አይቆይም።

### `MockSide`

አንድ ጫፍ ሁለት አሶት ቅጽሮች፦ `ctl` ኮንትሮል ፕገን ነው፣ `queue_li` በ `queue_idx` መሠረት የተደረደረ ቅጽር ስብስብ ነው።

### `MockTunQueue::rx_len`

በዚህ ቅጽር ውስጥ በአሁኑ የሚጠባበጉ ጥቅሶችን ቁጥር ይመልሳል። ፈተናዎች ከ `recv_batch` መቆየት በፊት ቅጽሩ ባዶ መሆኑን ማረጋገጥ ይችላሉ።

### `QUEUE_CAP`

አንድ ቅጽር ማግኛ አቅም፣ ቋሚ 64 ነው።

### `MockTunCtl`

`TunCtl` ያሳድጋል፣ `name`፣ `if_idx`፣ `mtu`፣ `set_mtu`፣ አድራሻዎች እና ሮቹዎችን ማከል፣ ማግገጥ እና ማንባት፣ እንዲሁም `norm_route` ያሳድጋል። ማከል እና ማግገጥ ሁሉም የተደጋጋሚ አወጣጥ ናቸው፣ `sync_addr_li` እና `sync_route_li` ልዩ ሁኔታ ሳያስፈልግ ይገናኛሉ።

## መጠየቂያዎች

- [itun_trait](https://crates.io/crates/itun_trait)፦ መሣሪያ፣ ቅጽሮች፣ ኮንትሮል ፕገን እና የቪርችዋል አቀጣጠር ስምምነት።
- [itun_pkt](https://crates.io/crates/itun_pkt)፦ የፖል ቁሶች፣ IPv6 መተንተን እና የጋሻ ማጣሪያ።
- [hio](https://atomgit.com/net3/hio)፦ በ `sync` ባህሪ የሚቀርብ የአንድ-ጠርጎ መነባብሪያ መሠረታዊ ሞተር።

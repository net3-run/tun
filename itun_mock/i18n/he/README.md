# itun_mock

מדוֹמֶה דו־כיווני של כרטיס רשת וירטואלי ללא זכויות מנהל.

מחבר שתי קישורים וירטואליים בזיכרון; אפשר להפעיל את זרימת קליטה, סינון, הפניה, לחץ גב ומישור שלימה מלאים ללא זכויות מנהל, מנהלי ליבה או ציוד אמיתי.

מתאים למבחני יחיד, לדוגמאות ולעיטורי בסיס; רץ גם תחת Miri.

## יכולות עיקריות

### נקודות קצה מזווגות

`MockTunPair::new` בונה שני קצוות לפי `TunCfg`. לכל קצה יש מישור שלימה עצמאי ו־`queue_cnt` תורים; כשהשם ריק, שני הקצוות מכונים `mock0` ו־`mock1` בהתאמה; כשמוגדר שם, שני הקצוות משתמשים באותו השם כי הם מתארים את אותו קישור וירטואלי.

התורים מבוססי `Rc<RefCell<..>>`; כל האובייקט הוא `!Send`, עקבתי עם סביבת הרצה החד־שרייתית שהוא תחליף לה, והוא חייב להישאר על השריטה שצברה אותו.

### מישור נתונים

חבילה שנשלחת לקצה אחד עוברת קודם דרך סינון הרעש וה־MTU של קצה זה, ואז נשלחת על־ידי hash של חמישית IPv6 לתור מסוים בקצה המולך, ומדמת את התנהגות RSS של כרטיס רשת רב־תור אמיתי.

בלוקי בריגה נמסרים ישירות בין הקצוות; בנסיעה וחזרה נזז מצביץ אחד בלבד, בלי העתקת בתים של תוכן; כשנשמר האחרון של בלוק משוחרר, הוא חוזר לבריגה המקורית.

כל תור מכיל עד `QUEUE_CAP` (64) חבילות:

- `send_batch` מקבל רק מקדמה המתאימה וחסומה לפי מסלול; אם החבילה הראשונה אינה מתאימה, מוחזר 0 ושאר החבילות נשארות בצמיד.
- `recv_batch` נהיה על תור ריק עד שהקצה המולך כותב ומעורר; משרת לוודאת לחץ גב ובטוחות ביטול.

בצד השליחה ובצד הקליטה מבוצע סינון רעש ועוד־MTU; ממשקים אמיתיים מסננים רק בצד הקליטה — הדמה חמור יותר.

הקליטה שומשת ישירות את `PktMeta` של השולח, כולל `net_id` ו־GSO, בלי לדמות בנייה מחדש של משאבי תיאור על־ידי ציוד אמיתי. מבחנים התלוים במטא־נתונים בין־ציודים תקפים רק לדמה.

מספר התורים בכל צד שווה בדיוק ל־`queue_cnt`, ולכן מקרי הפניה רב־תוריים מייצגים רק את Linux; בממשקי macOS ו־Windows האמיתיים נפתח תור אחד בלבד.

### מישור שליטה

`MockTunCtl` מנהל MTU, כתובות IPv6 וירטואליות ושולחן דרכים בזיכרון, עם קריאה מחדש בזמן אמת לאימות אפקטי שליטה דינמיים. השמניקה מקבילה לממשקים אמיתיים:

- כתובת אחת לקדם אחד, דרך אחת לקדם יעד אחד; מחיקה יעילה לפי זהות.
- כתובות מקומיות־קישור, רב־שידור, שפופרת ולא־מוגדרות מוחזרות `NotSupported`.
- מחיקת כתובת מחקה את המקור המועדף של דרכים נעוצות.
- `add_route` מחליף שורה רק כשה־metric שונה, עקבתי עם Linux ו־Windows; macOS שומר על השורה הישנה — שינוי metric דורש מחיקה אחת והוספה אחת דרך `sync_route_li`.
- `del_route` מחקה לפי קדם יעד, עקבתי עם macOS ו־Windows; Linux מחק לפי יעד ו־metric וממחק רק שורות תמונה־מצב.
- שינוי קדם אינו מוחק את המקור המועדף, עקבתי עם macOS ו־Windows; Linux מחק.
- `norm_route` מקפול metric `0` ל־`1024` לפי Linux.

הדמה שומרת על חוקת הקיפול של metric מ־Linux, כך שההצהרה אותה עקבית על שלושת הממשקים; `del_addr` מחקה את המקור המועדף של דרכים נעוצות, עקבתי עם Linux ו־macOS. כאשר נדרשות סמנטיקות מחיקת דרכים של Linux מלואות, משתמשים בדמת הציוד שבמבחני mux.

בפתיחה מוודא את שמירת ראש 10 בתים של `vnet_hdr` ואת הגבול העליון 256 למספר התורים, עקבתי עם Linux. `set_mtu` דוחה ערכים מתחת למינימום של IPv6 או מעל ה־MTU בזמן הפתיחה: חלון הקליטה נקבע בפתיחה, וכמו ציוד אמיתי, רוחב נוסף אפשרי רק בפתיחה מחדש.

## שימוש

הזרימה למטה עולה עם `examples/pair_echo.rs`: הוספת כתובת לקצה אחד, שליחת חבילת IPv6/UDP מהקצה השני, ואז קליטה בקצה המולך וקריאה מחדש של מישור השליטה.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// בונה חבילת IPv6/UDP; הדמת הציוד מסננת ומפנה לפי ראש ה־IPv6 בלבד.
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

    // הקצה המולך מסירה לפי hash של חמישית IPv6; עם תור אחד היא תחול עליו בהכרח.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "נשלחו {sent} חבילות, נקלטו {got} חבילות, התוכן הראשון {} בתים",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}，כתובת={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## ממשק

### `MockTunPair::new`

בונה שני קצוות לפי ההגדרה. מחזיר שגיאה אם ההגדרה בלתי־חוקית, גיאומטריית הקליטה אינה מתאימה לבלוק בריגה, שמירת הראש של `vnet_hdr` פחות מ־10 בתים, או מספר התורים 0 או מעל 256 — אינו משאיר אובייקט חצוץ.

### `MockSide`

שני שדות גלויים לכל קצה: `ctl` הוא מישור השליטה, ו־`queue_li` הם התורים מסודרים לפי `queue_idx`.

### `MockTunQueue::rx_len`

מחזיר את מספר החבילות הממתינות כעת בתור זה. מבחנים יכולים לוודא שהתור אינו ריק לפני ההשהיה של `recv_batch`.

### `QUEUE_CAP`

התכולה של תור קליטה יחיד, קבועה ב־64.

### `MockTunCtl`

ממשל `TunCtl`, מספק `name`, `if_idx`, `mtu`, `set_mtu`, הוספה/מחיקה/קריאה מחדש של כתובות ודרכים, וכן `norm_route`. הוספה ומחיקה הן אידמפטיות; `sync_addr_li` ו־`sync_route_li` מתכנסים בלי מקרים חריגים.

## תלויות

- [itun_trait](https://crates.io/crates/itun_trait): חוזים של ציוד, תורים, מישור שליטה ורשת וירטואלית.
- [itun_pkt](https://crates.io/crates/itun_pkt): בלוקי בריגה, ניתוח IPv6 וסינון רעש.
- [hio](https://atomgit.com/net3/hio): קריאת מתעורר חד־שרייתי המסופקת עִ"י תכונת `sync`.

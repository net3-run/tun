# itun

ספריית פאסאדה לכרטיס רשת וירטואלי IPv6 רב־פלטפורמית, המבוססת על [hio](https://atomgit.com/net3/hio).

מסתירה מקוד העסקי את הפרשים בממשקי הלבה בין Linux, macOS ו־Windows; מספקת לולאת שליחה/קליטה מוקדשת לינוק, ברכת חבילות לינוק יחיד, שליטה דינמית בכתובות ובמסלולים, ויכולת הבראת רשתות וירטואליות מרובות על כרטיס רשת וירטואלי יחיד.

מימוש פרוטוקולי רשת, מנהרת ותעבורה חייב לתלות רק ב־crate זה, בלי צורך בבחירה ישירה של אפסיק פלטפורמה.

## בדיקת ביצועים

${ ./bench.md }

## מבנה המודולים

- [itun_trait](https://crates.io/crates/itun_trait): שליטה בהתקן IPv6, שינויים דינמיים בכתובות/מסלולים, חוזים אסינכרוניים של `TunQueue` ו־`Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` לינוק יחיד ללא איפוס (ברירת מחדל: שמירת 128 בתים בראש ו־32 בתים בסוף), סינון פיענוח IPv6, סכמי בדיקה לפי RFC 1071 ומנוע GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): תורים עצמאיים לכל לינוק לפי `IFF_MULTI_QUEUE`, הנחת GSO/GRO ל־TCP/UDP לפי `IFF_VNET_HDR`, שליטה דרך `AF_NETLINK` ו־`IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` בשילוב `recvmsg_x` / `sendmsg_x` לשליחה/קליטה בתיקונים וקטוריים, יחד עם `ioctl` / `PF_ROUTE` של BSD.
- [itun_win](https://crates.io/crates/itun_win): טבעת זיכרון משותף של Wintun המחוברת ל־IOCP להמתנה לחבילות, הגדרת IP Helper עם `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): כרטיס רשת מדומה דו־כיווני ודאי, ללא זכויות יתר.
- [itun_mux](https://crates.io/crates/itun_mux): טבלת אימות שכתובים חופפים, שינויי שליטה מינימליים ומפייט תזרים במטמון לינוק יחיד (פעיל כברירת מחדל עם תכונת `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): הרחבת זכויות ושירותי מערכת רב־פלטפורמיים, ניטור עדכוני חום של ספריות דינמיות וכיוצאות, ואספקה אסינכרונית של גרסאות ישנות (פעיל עם תכונת `hot`).

אפסיקי הפלטפורמה נבחרים בזמן תריגה דרך הכינויים `PlatCtl`, `PlatQueue`, `open_plat`; גם מסלולי החבילות וגם מסלולי השליטה אינם משתמשים בהתפצלות `dyn`.

## הקשר ל־hio

זמן־ריצה, ערוצים ומעקב אותות איחדו ב־[hio](https://atomgit.com/net3/hio), והצבת חסימי חבילות איחדו ב־[hio_buf](https://crates.io/crates/hio_buf).

crate זה פותח את תכונות `chan` ו־`signal` של hio:

- `CtlHandle` משתמש בערוץ MPMC ללא נעילות של `hio::chan` ובאח־יחיד של מענה, כדי להעביר פקודות שליטה מכל לינוק ללינוק ההתקן.
- `stop::ctrl_c` משתמש בהערה חד־פעמית של עצירה מ־`hio::signal`, ושוקף את אותו הצמיד עם אפסיק אותות התהליך.

כל אפסיק פלטפורמה פותח את תכונת `watch`, ומשתמש ב־`hio::watch::wait_raw_fd` להמתנה לכוננות של מחוון TUN, שקת שליטה או אירוע Wintun, בלי סיבוב ריק.

קוד העסקי תלוי רק ב־`itun`, בלי צורך לבחור או להגדיר ישירות את דרייבר הפלטפורמה של hio.

## דרכי הרצה

`run_pinned` מקבלת `&TunCfg` ו־קלוזר ליצירת רשת וירטואלית לפי אינדקס; `serve_local` מקבלת תור פתוח, ממשק שליטה, ברכת חבילות ורשת וירטואלית אחת.

### `serve_local`

השליל הנוכחי מחזיק תור אחד בבלעדיות; שליחה וקליטה מתערבבים באותו סיבוב, מתאים להטעינה לינוק יחיד, בדיקות, או תרחישים שבהם השולח מנהל את השלים בעצמו.

ערוץ השליטה נגרר במקביל באותו לינוק, ולכן פקודות שליטה שמוגשות מקומית או בין־לינוקים מעירות את לינוק השליטה, בלי לסמוך על סיבוב תקופתי.

### `run_pinned`

פועל כבול לינוקים לפי `queue_cnt`. הרשת הווירטואלית של כל לינוק נוצרת על ידי הקלוזר לפי אינדקס; הקלוזר נקרא פעמיים: לפני פתיחת ההתקן נקרא רק `Vnet::spec` כדי לדחות גיאומטריה שאינה מתאימה, ואז נוצר מופע אמיתי הפועל על אותו לינוק. פונקציית הבנייה לא תופסת משאבים בלעדיים, שכן מופע הבדיקה נזרק מיד.

יחס בין מספר התורים למספר הלינוקים:

- כאשר מספר התורים שהאפסיק מחזיר שווה למספר הלינוקים, כל לינוק מחזיק תור בלעדי ומפעיל את ההתקן ישירות.
- כאשר האפסיק חושף תור יחיד (`utun`, Wintun), לינוק 0 מחזיק את ההתקן ומפזר חבילות לשאר הלינוקים לפי גיליון התזרים.
- אם מספר התורים אינו שווה למספר הלינוקים וגם אינו 1 (0, או יותר מתור אחד אך לא שווה למספר הלינוקים), זה נחסב כתמיכה חסרה באפסיק ומחזיר שגיאה ישירות, במקום לחלק בחסד את התורים הנותרים על מספר לינוקים.

מפתח הרינג לפיזורה הוא גיליון חמשת־רשומות חד־כיווני; שני הכיוונים של חיבור זהה נופלים ללינוקים שונים, ולכן מצב כל תזרים חייב להיות מופרד לפי כיוון.

כשערוץ הפיזור מלא, החבילות נזרקות כנפילת כרטיס רשת, בלי לחסום את לינוק השליטה. תגובות צד־מטה מקסימום של כ־`64 - 64/(מספר_לינוקים+1)` לכל תיקון, משאיר מקום לציד המייצא של הלינוק עצמו.

ציד המייצא של חיבור־ישיר, בעל הפיזור וללינוקי העבודה נבדקים במקביל לקליטת חבילות/ירידתיים: כאשר `poll_tun_tx` נשאר `Pending` ממושך, עדיין ניתן לקבל חבילות ולענות לעצירה; חייב להיות cancellable. לאחר החזרת `Ok(0)`, ממתינים לאירוע קליטה, תגובה או ירידתי הבא לפני סיום הסיבוב.

### אימות גיאומטריה

גיאומטריית זיכרון־הקליטה נקבעת על ידי `TunCfg`; `Vnet::spec` יכולה להדרוש רק פחות. כשמבוא, סוף או MTU עולים על הערך המוגדר, `run_pinned` דוחה את הרשת לפני פתיחת ההתקן, ולא נותן לה חסימה צרה ממה שנתחייב.

`serve_local` אינו יכול לגשת ל־`TunCfg`; השוואה זו נמצאת באחריות השולח.

### עצירה ושגיאות

סיום של לינוק כלשהו (שגיאה או stop) מפיץ עצירה ללינוקים הנותרים; התנהגות חיבור־ישיר ופיזור זהה.

לאחר סיום כולם, מוחזרת שגיאת לינוק־הכשל בעל האינדקס הקטן ביותר, לא זה הקדום ביותר בזמן; `Closed` משמש רק כרשת־בטחון, וכשקיימת שגיאה אמיתית — מוחזרת השגיאה האמיתית.

`run_pinned` בעצמה אינה נושאת פרמטר עצירה; מקור ה־stop לעולם לא מסתיים, ולכן היא יכולה להסתיים רק בשגיאה. לעצירה נקייה משתמשים ב־`run_pinned_with_stop`; בסיום, כל לינוק עובר `on_detach` רגיל ומחזיר `Ok(())`.

## עצירה הדרגתית

`run_pinned_with_stop` מקבלת יצרן עצירה. היצרן נקרא פעם אחת לכל לינוק, אך ברגע ש־**כל** future מסתיים, ה־runner מפיץ אירוע עצירה ללינוקים הנותרים; הרישיון השמור של `Notify::notify_one` מספיק לכסות את חלון "עוד לא נבדק", בעוד `notify_waiters` יפסיד את האירוע כשאין ממתינים.

`itun::stop::ctrl_c` מסתיים ב־Ctrl+C הראשון; ב־Unix הוא מגיב גם ל־`SIGTERM`. עליה להיות נבדק בפעם הראשונה בתוך הרצה hio כדי להופעל; אפסיק שלא יכול להפעיל אותות יותיר את ה־future תלוי לצמיתות, כך שההתקן נשאר פעיל, ולא הופך חסר תשתיות אותות לעצירה שתיקה.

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
  // היצרן נקרא פעם אחת לכל לינוק; סיום של future כלשהו מעציר את כל הלינוקים.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

ממשק השליטה קיים רק בלינוק החופש בידית השליטה. לינוק זה ממשיך לפרסס פקודות עד ש־`on_detach` של שאר הלינוקים מסתיים; להמתנה לסגירת פורט יש גבול של 5 שניות, כך שכל לינוק יכול לנקות כתובות ומסלולים ב־detach. אך החזרת הקריאה עדיין תלויה האם future של כל לינוק הסתיים; רשת שניכנסת לעולם לא תבוטל בכוח.

`serve_local` מקבלת גם future של `stop`. דוגמה מלאה לעצירה מקומית־מדומה ב־`examples/ctrl_c.rs`.

כשצריך לסמן בסיבוב תצוגה בלי להמתין ל־future, משתמשים בצמיד `CtrlC` של [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // הפעלת Ctrl+C ו־SIGTERM של Unix בתוך הרצה hio.
  if !sig.watch_shutdown() {
    // השליל הנוכחי אינו בתוך הרצה hio, האותות לא הופעלו.
    return;
  }
  loop {
    // תצוגת מסגרת; בכל מסגרת קריאה אטומית אחת בלבד, ללא יצירת future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ו־`hio_ctrl_c` שוקפים את אותו אפסיק אותות. כל עוד לא קוראים ל־`watch` / `watch_shutdown`, החזקת הצמיד עצמו לא מציב ידלדל תהליך, ולא יוצר אפקטי־צד גלובליים.

## שליטה דינמית

כל נקודת כניסה מסירה לרשת הווירטואלית `CtlHandle` מרבה. משימות מטה יכולות להוסיף/למחוק כתובות IPv6 וירטואליות ומסלולים, או לכוון MTU, בזמן שההתקן פעיל.

הידית מגישה פקודה וממתינה שהלינוק השולט יייש: ללא נעילות לאורך כל הדרך, הפקודה עצמה מועברת ולא מועתקת, והתור מוקצה רק בעת התרחבות.

- ידית שנוצרה להרצה שכבר הסתיימה מחזירה `Closed` מיד.
- ידית שנוצרה כשאין runner שחופש בשירות השליטה תמתין להרצה הבאה, שכן זה הרגע שהלינוק השולט קיים ומפרסס פקודות.
- שירות השליטה סוגר את הדור הנוכחי בסיום הרצה ופותח דור חדש ריק, כך שהגשות מתאחרות במרוץ תחרות יקבלו גם כן `Closed`, ולא יישארו ללא מענה לעולם.

## הדגמת שימוש

### רשת וירטואלית מותאמת ושליטה דינמית

מימוש `Vnet` לעיבוד חבילות IPv6 מהלבה, ושימוש ב־`CtlSink` להוספה/הסרה של כתובות, מסלולים או כיוון MTU בזמן־ריצה:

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
    // כתיבת כתובת IPv6 וירטואלית ראשונית בעת החיבור.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // הוספת סימון עטיפה בשמורה הסופית במקום, ללא צורך בהזזת נתוני תכולה.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // בחבילה הראשונה: הוספת כתובת, מסלול וכיוון MTU בפעולה חד־פעמית; תיקונים מאוחרים אינם מחזירים על קריאות מערכת.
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

דוגמה מלאה וריצתית ב־`examples/echo_mock.rs`.

### הרצה מקומית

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

`MockTunPair` נמצא ב־`itun::mock`, ולא מוחזר מחדש בשורש ה־crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` נייצאים ישירות משורש `itun`.

### פיזור רשתות וירטואליות מרובות על כרטיס רשת יחיד

מודול `mux` הפעיל כברירת מחדל משתמש ב־`ClaimTable` לאימות שכתובים חופפים ולהעברת שינויי שליטה מינימליים, ומפיץ לפי מטמון תזרים לרשת הווירטואלית המתאימה דרך `MuxRouter`:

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
  // הפרמטר השלישי הוא MTU של ההתקן עצמו: משמש לשיקום כשרשת האחרונה שמגדירה MTU עוזבת.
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

דוגמה מלאה ב־`examples/mux_demo.rs`.

## ממשק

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

מפעיל תור אחד ורשת וירטואלית אחת בלינוק הנוכחי. קודם מאמת ש־`Vnet::spec` מתאים לחסימי הבריכה, ואז מחבר את הרשת, מערבב שליחה/קליטה, ומריץ `on_detach` לאחר עצירה או שגיאה. כשל בלולאה מדווח תחילה; אחרת, כשל בפריקה מדווח.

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

פועל כבול לינוקים לפי `queue_cnt`, רשת וירטואלית אחת לכל לינוק. `Placement` בוחר CPUs, כברירת מחדל מעדיף לינוקי ביצוע פיזיים. ללא מקור עצירה, ההחזרה רק באפשרות בשגיאת התקן או בסיום לינוק עבודה של פיזור.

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

זהה ל־`run_pinned`, אך כל לינוק מקבל future עצירה; סיום של כל future מפיץ עצירה ומסתיים ב־`Ok(())`. מספר לינוקים, טופולוגיה וגיאומטריה נבדקים לפני פתיחת ההתקן.

### `CtlServer::new`

מאריז ידית שליטה סינכרונית של התקן שכבר פתוח. לכל לינוק התקן אמור להיות מופע שירות יחיד.

### `CtlServer::handle`

יוצרת `CtlHandle` הפונה לדור השליטה הנוכחי. לאחר סיום הרצה, פקודות שהידית מגישה מחזירות `Closed`; ידית שנוצרה לפני תחילת הרצה תמתין להרצה הבאה.

### `CtlServer::ctl`

משאילה את ידית ההתקן הסינכרונית שמחזיק השירות; שימושית להגדרה לפני הרצה או לקריאה חוזרת אחרי הרצה.

### `CtlHandle`

מיישם `CtlSink`, `'static + Send + Sync + Clone`. `submit` שולח `CtlCmd` לתור ללא נעילות ומסתיים לאחר שהלינוק השולט יישם; שיטות קיצור לכתובת, מסלול ו־MTU מסופקות על ידי `CtlSink`.

### `stop::ctrl_c`

ממתין ל־Ctrl+C הראשון; ב־Unix גם ל־`SIGTERM`. משמש כיוצר של `run_pinned_with_stop` או כ־future עצירה של `serve_local`. כשאין אפסיק אותות זמין — תלוי לצמיתות.

### `open_plat`

פותח את ההתקן לפי הפלטפורמה היעד ומחזיר `(PlatCtl, Vec<PlatQueue>)`. Linux מכביר את הממשק; macOS פותח קודם את התור ואז בונה את ממשק השליטה לפי השם; Windows פותח או יוצר מחוון Wintun ו־מועד.

### `PlatCtl` / `PlatQueue`

סוגי ידית שליטה ותור של פלטפורמה שנבחרו בזמן תריגה: Linux — `LinuxTunCtl` / `LinuxTunQueue`, macOS — `MacTunCtl` / `MacTunQueue`, Windows — `WinTunCtl` / `WinTunQueue`. אלה מיישמים `TunCtl` ו־`TunQueue<Batch = PktBatch>` בהתאמה.

### `Error`

שגיאות של רמת הפאסאדה: `Tun(TunError)` מעביר כשלי חוזה, `Io(std::io::Error)` מעביר כשלי מערכת־הפעלה של הרצה או ההתקן.

### `Result`

`Result<T>` הוא כינוי ל־`std::result::Result<T, Error>`, משוخدم על ידי `serve_local`, `run_pinned` ו־`run_pinned_with_stop`.

## תכונות אופציונליות

- `mux` (ברירת מחדל): מוציא מחדש את `itun_mux` כ־`itun::mux`, נושא רשתות וירטואליות מרובות על כרטיס רשת יחיד.
- `mock`: מוציא מחדש את `itun_mock` כ־`itun::mock`, מספק התקן בדיקה ללא זכויות יתר. `MockTunPair` נייצא רק מכאן.
- `hot`: מוציא מחדש את `elev` כפי שהוא; מוציא מחדש את `hotup` כ־`itun::hot`, ואת `hotup::abi` כ־`itun::abi`, להרחבת זכויות, שירותי מערכת, ועדכוני חום של ספריות דינמיות וכיוצאות.
- `full`: מפעיל בו־זמן את `mux`, `hot` ו־`mock`.

## פרטי בדיקת ביצועים

${ ./bench/detail.md }

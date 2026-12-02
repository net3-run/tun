# itun_mock

محاكي ثنائي الاتجاه لبطاقة شبكة افتراضية دون امتيازات.

يربط بين مسارين افتراضيين في الذاكرة، وينفّذ سير الاستقبال والتصفية وتوزيع الأعباء وضغط الخلفية ومستوى التحكم بالكامل دون حاجة إلى صلاحيات المسؤول أو برامج تشغيل النواة أو أجهزة فعلية.

يناسب الاختبارات الوحيدة والأمثلة وطقم الاختبارات المرجعية، ويمكن تشغيله تحت Miri.

## القدرات الأساسية

### نقاط نهاية مقابلة

ينشئ `MockTunPair::new` الطرفين وفق `TunCfg`. لكل طرف مستوى تحكم مستقل مع `queue_cnt` من الطوابير؛ إذا كان الاسم فارغًا يُسَمَّى الطرفان `mock0` و`mock1` على التوالي، وإذا عيِّن اسم يشارك الطرفان الاسم نفسه لأنهما يصفان المسار الافتراضي الواحد.

الطوابير مبنية على `Rc<RefCell<..>>`، والكائن بأكمله `!Send`، متسقًا مع وقت التشغيل أحادي الخيط الذي يحل محله؛ يجب أن يبقى على الخيط الذي أنشأه.

### مستوى البيانات

الحزمة المُرسَلة إلى طرف تمرّ أولًا عبر مرشح الضوضاء وMTU الخاص بذلك الطرف، ثم تُوجَّه عبر تجزئة خماسي IPv6 إلى إحدى طوابير الطرف المقابل، محاكيةً سلوك RSS في بطاقات الشبكة متعددة الطوابير الفعلية.

تُنقل كتل المسبح مباشرة بين الطرفين، والرحلة ذهابًا وإيابًا تُحرّك مؤشرًا واحدًا فقط دون نسخ بايتات الحمولة؛ عند تحرير آخر حامل للكتلة تعود إلى المسبح الأصلي.

كل طابور يتسع لحد أقصى `QUEUE_CAP` (64) حزمة:

- `send_batch` لا يقبل إلا المقطع الأولي الذي يتسع وقد رُوجِّز بالترتيب؛ إذا لم تتسع حتى الحزمة الأولى يُرجَع 0 والبقية تبقى في الدفعة.
- `recv_batch` يعلَّق على الطابور الفارغ حتى يكتب الطرف المقابل ويُوقظه، ويمكن استخدامه للتحقق من ضغط الخلفية وأمان الإلغاء.

تُجرى تصفية الضوضاء وتجاوز MTU في جانبي الإرسال والاستقبال؛ الخلفية الفعلية لا تُصفّي إلا في جانب الاستقبال، بينما المحاكي أكثر صرامة.

الاستقبال يعيد استخدام `PktMeta` المرسل مباشرةً، بما في ذلك `net_id` ومُعرِّف GSO، دون محاكاة إعادة بناء المُعرِّفات في الجهاز الفعلي. الاختبارات المعتمدة على بيانات وصف بين الأجهزة لا تنطبق إلا على المحاكي.

عدد الطوابير في كل طرف يساوي بدقة `queue_cnt`، لذا حالات توزيع الأعباء متعددة الطوابير تمثل Linux فقط؛ الخلفيات الفعلية في macOS وWindows تفتح طابورًا واحدًا فقط.

### مستوى التحكم

`MockTunCtl` يحافظ في الذاكرة على MTU وعنوان IPv6 الافتراضي وجدول التوجيه، ويمكن القراءة العكسية في الوقت الحقيقي للتحقق من تأثيرات التحكم الديناميكي. الدلالة متوافقة مع الخلفية الفعلية:

- عنوان واحد لكل بادئة، وبادئة وجهة واحدة لكل مسار، والحذف ينفَّذ حسب الهوية.
- عناوين الشبكة المحلية والإعلام الجماعي والتلوي والتعيين غير المُعيَّن تُرجع `NotSupported`.
- حذف العنوان يُمسح المصدر المفضّل للمسار المثبَّت.
- `add_route` يستبدل السطر فقط عند اختلاف metric، متوافقًا مع Linux وWindows؛ macOS يحتفظ بالسطر القديم، وتغيير metric يتطلب `sync_route_li` حذفًا واحدًا وإضافة واحدة.
- `del_route` يحذف حسب بادئة الوجهة، متوافقًا مع macOS وWindows؛ Linux يحذف حسب الوجهة وmetric معًا ويحذف سطور اللقطة فقط.
- تغيير البادئة لا يُسقط المصدر المفضّل، متوافقًا مع macOS وWindows؛ Linux يُسقطه.
- `norm_route` يحوّل metric من `0` إلى `1024` وفق Linux.

المحاكي يتّبع قاعدة طي metric في Linux، مما يجعل نفس التصريح متطابقًا نسبيًا في الخلفيات الثلاث؛ `del_addr` يُمسح المصدر المفضّل للمسار المثبَّت، متوافقًا مع Linux وmacOS. عند الحاجة إلى دلالة حذف المسارات الصارمة في Linux، استخدم محاكي الجهاز في اختبار mux.

عند الفتح يتم التحقق من حجز 10 بايت في رأس `vnet_hdr` وحد أقصى 256 طابورًا، متوافقًا مع Linux. `set_mtu` ترفض القيم أقل من حد IPv6 الأدنى أو أعلى من MTU وقت الفتح: نافذة الاستقبال محددة عند الفتح، وكما في الجهاز الفعلي لا يمكن توسيعها إلا بإعادة الفتح.

## الاستخدام

السيل التالي متطابق مع `examples/pair_echo.rs`: أضف عنوانًا لطرف، أرسل حزمة IPv6/UDP من الطرف الآخر، ثم استقبل في الطرف المقابل وأعد قراءة مستوى التحكم.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// يبني حزمة IPv6/UDP؛ الجهاز المحاكى يُصفّي ويُوزّع حسب رأس IPv6 فقط.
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

    // الطرف المقابل يُوجّه عبر تجزئة خماسي IPv6، ومع طابور واحد ستقع حتمًا على هذا الطابور.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "أُرسلت {sent} حزمة، وُقبلت {got} حزمة، أول حمولة {} بايت",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}، العنوان={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## الواجهة

### `MockTunPair::new`

ينشئ الطرفين وفق الإعداد. يُرجع خطأ عند كون الإعداد غير صالح، أو هندسة الاستقبال لا تتسع لكتلة المسبح، أو حجز رأس `vnet_hdr` أقل من 10 بايت، أو عدد الطوابير 0 أو يتجاوز 256، دون ترك كائن غير مكتمل.

### `MockSide`

حقلان عامان للطرف: `ctl` هو مستوى التحكم، و`queue_li` هي الطوابير مرتبة حسب `queue_idx`.

### `MockTunQueue::rx_len`

يُرجع عدد الحزم المنتظرة حاليًا في هذا الطابور. يمكن للاختبار التأكد من أن الطابور غير فارغ قبل تعليق `recv_batch`.

### `QUEUE_CAP`

سعة طابور الاستقبال الواحد، ثابتة عند 64.

### `MockTunCtl`

ينفّذ `TunCtl`، ويوفّر `name` و`if_idx` و`mtu` و`set_mtu` وإضافة وحذف العناوين والمسارات والقراءة العكسية، بالإضافة إلى `norm_route`. الإضافة والحذف لا تتأثر بالتكرار، و`sync_addr_li` و`sync_route_li` يصبّان دون حالات خاصة.

## الاعتمادات

- [itun_trait](https://crates.io/crates/itun_trait): عقد الجهاز والطوابير ومستوى التحكم والشبكة الافتراضية.
- [itun_pkt](https://crates.io/crates/itun_pkt): كتل المسبح وتحليل IPv6 وتصفية الضوضاء.
- [hio](https://atomgit.com/net3/hio): بريميتيف استيقاظ أحادي الخيط الموفَّر بواسطة سمة `sync`.

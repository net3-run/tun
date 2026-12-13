# itun_bench

ក្រុមវិភាគកម្រិតប្រតិបត្តិភាពសម្រាប់ការដំណើរការប៉ាគេត និងពីចុងទៅចុងសម្រាប់ `itun`។

ប្រមូលទិន្នន័យសរុប កម្រិតហូរ ពេលកាល P50/P99 ក្នុងមួយឯកតា RSS ចំនួនប្តូរកុងតិចស្តិក និង fingerprint ទិន្នន័យចុងក្រោយ អាចដំណើរការលើឧបករណ៍ in-memory ដែលមិនត្រូវការសិទ្ធិប្រព័ន្ធនិងវិភាគប្រៀបធៀបនឹងការអនុវត្តផ្សេងទៀតលើឧបករណ៍ TUN ពិត។

ឧបករណ៍សម្រាប់ប្រើក្នុង workspace មិនប្រកាសចេញក្រៅ ច្រកចូលគឺ `examples/bench.rs` និង `[[bench]]` ចំនួនពីរដែល `harness = false`។

## វិភាគកម្រិតប្រតិបត្តិភាព

${ ./bench.md }

## ការប្រើប្រាស់មូលដ្ឋាន

```sh
# ដំណើរការស៊ីតពីរ និងបញ្ចេញជាទម្រង់ JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# វាស់ត្រឹមការដំណើរការប៉ាគេត
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# បន្ថែម loopback TUN ពិត; ត្រូវការសិទ្ធិបើក /dev/net/tun, utun ឬ Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

ក៏អាច exec harness មួយដោយផ្ទាល់៖

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## ក្រុមវិភាគ

### ក្រុមវិភាគការដំណើរការប៉ាគេត

មិនបើកឧបករណ៍ វាស់ផ្ទាល់ hot path របស់ `itun_pkt` និង `itun_mux`។

| ស្ថានភាព | មាតិកា | ឯកតា |
| --- | --- | --- |
| `ipv6_parse` | វិភាគ header IPv6 កំណត់ប្រវែង និងចម្អាតតាមអាត់សន្ទសាន លាយប៉ាគេតដែលអាចចែងផ្លូវ លីនធឆលកាប និង multicast | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | គណនាឡើងវិញ checksum TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | ប្រមូលផ្គុំ reception បាគេតពីរមួយស្ត្រីម | `batch` |
| `gso_tcp` / `gso_udp` | បំបែក super-packet មួយដើម្បីផ្ញើ | `split` |
| `mux_cache_hit` | បំបែកលោតនាពេល flow cache ត្រូវ | `batch` |
| `mux_lpm_miss` | ដើរ longest prefix match បន្ទាប់ពីសម្អាត cache | `batch` |

### ក្រុមវិភាគពីចុងទៅចុង

បរិបទលដ្បិត `serve_local` ដំណើរការវិលវិញពេញលេញលើ `MockTunPair`៖ ខាងម្លេះបញ្ចូលសំណើ បណ្តាញនិម្មិតប្តូរអាសយដ្ឋាន និងច្រក រួចផ្ញើត្រឡប់ ខាងម្លេះទទួលយកចម្លើយ។ ដំណើរវិលវិញម្តងគ្របដណ្តប់លើការទទួលវគ្គសាររបស់ឧបករណ៍ ការចម្រាញ់ ការចែកចាយពីហ្វូង ការចែកចាយតាមបណ្តាញ និងការផ្ញើរបស់ឧបករណ៍។

`--real-tun` បន្ថែមបរិបទ `real_tun` ដំណើរការវិលវិញដូចគ្នាលើឧបករណ៍ពិត៖

- Linux៖ ការរៀបចំពីរ គឺ `itun+vnet_hdr` និង `itun`។
- macOS៖ `itun` លើ `utun`។
- Windows៖ `itun` លើ Wintun។

ពេលបើក feature `cmp` ស្ថានភាពពិតក៏ exec ជួរ `tun-rs` សម្រាប់ប្រៀបធៀបផងដែរ។

### វិធីសាស្ត្រវាស់វែង

ស្ថានភាពនីមួយៗ calibrate កញ្ចប់ការងារមួយដំបូង ឱ្យ sample មួយជិត target window មុននឹងប្រមូល sample ចំនួន 31។

ក្រុមទាំងពីររាប់តាម byte ពាហ្មនុពិតដែលឧបករណ៍បានដឹកនាំ ដូច្នេះជួរផ្សេងៗគ្នាពី platform ផ្សេងៗអាចប្រៀបធៀបផ្ទាល់បាន។

ជួរនីមួយៗរាយការណ៍៖

- `p50_ns` / `p99_ns`៖ ពេលកាល median និង 99th percentile ក្នុងមួយឯកតាការងារ។
- `mpps` / `throughput_gbps`៖ គណនាពីចំនួនប៉ាគេត និង byte នៃ sample median។
- `rss_kib`៖ ចំនួន RSS ខ្ពស់បំផុតរបស់ process។
- `sys_cnt` / `ctx_sw`៖ ចំនួនប្តូរកុងតិចស្តិកដោយសុបិន និងមិនសុបិន; Windows មិនមាន counter ទម្ងេញ ជួរទាំងពីរស្អិតសូន្យ។
- `parity`៖ fingerprint ទិន្នន័យចុងក្រោយរបស់ស្ថានភាពនេះ។

fingerprint របស់ស្ថានភាពពីចុងទៅចុងទាំងពីរយកពី byte ដែលឧបករណ៍ចម្អង់ពិត ដូច្នេះចម្អង់ប៉ាគេតខុសនឹងប្តូរ fingerprint ចម្អង់មិនវិញធ្វើឱ្យជួរនោះក្លាយជា skip។

ជួរដែលមិនដល់ target វដ្ត បើកឧបករណ៍មិនបាន ឬមាន error ពេលវាស់វែង ត្រូវបានសម្គាល់ skip ពេញជួរ មិនចូលរួមក្នុងការប្រៀបធៀប fingerprint របស់រាយការណ៍។

## ពាក្យបញ្ជា command line

ប៉ារ៉ាម៉ែតរ runtime នៅក្រោយ `--`៖

- positional argument `pkt`, `tun`, `all`៖ ជ្រើសក្រុមវិភាគ ដោយ default គឺ `all`។
- `--json`៖ បោះពុម្ភរាយការណ៍ JSON មួយចេញ stdout សម្រាប់ script ប្រមូលទិន្នន័យពហុ host វិភាគ។
- `--real-tun`៖ បន្ថែមស្ថានភាពឧបករណ៍ពិតដែលត្រូវការសិទ្ធិពិសេស។
- `--sec <វិ`៕>៖ target window ក្នុង sample មួយ ចន្លោះ `0.001` ទៅ `1.0` default `0.05`។
- `--filter <substring>`៖ រក្សាតែជួរដែលឈ្មោះស្ថានភាពឬឈ្មោះការអនុវត្តមាន substring នោះ។
- `--bench`៖ flag ដែល Cargo pass ទៅ target `harness = false` កម្មវិធីមិនគិតរឿង។

`--features cmp` ជា feature ក្នុងការ compile របស់ Cargo មិនមែនជាប៉ារ៉ាម៉ែតរ runtime; វា compile ការអនុវត្តប្រៀបធៀប `tun-rs` ចូល binary។

ប៉ារ៉ាម៉ែតរមិនស្គាល់ បោះពុម្ភទៅ stderr រួចមិនគិត ឱ្យ wrapper script អាចបន្ថែមប៉ារ៉ាម៉ែតរផ្ទាល់ខ្លួលបានដោយមិន stop ការប្រមូលទិន្នន័យយូរ។

## រាយការណ៍ JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "ម៉ូឌែល CPU"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

ដែនសំណុំលេខគឺត្រឹមតែបង្ហាញទីតាំង មិនមែនជាលទ្ធផលវាស់វែងទេ។

ការពន្យល់ដែនសំណុំ៖

- `parity`៖ គ្របដណ្តប់តែជួរដែលមិន skip នៃ `ស្ថានភាព/ការអនុវត្ត:fingerprint ទិន្នន័យ` hash បន្ទាប់ពី sort មិនត្រូវគ្នាទេ ដូច្នេះ host ផ្សេង ការ build ផ្សេង ទៀតដោយទិន្នន័យដូចគ្នា ឃើញតម្លៃដូចគ្នា។
- `meta`៖ ប្រព័ន្ធប្រតិបត្តិការ architecture កម្រិត parallelism ដែលមាន និងម៉ូឌែល CPU ដែល probe ដោយល្អបំផុត។
- `unit`៖ ចំនួនដងដែល exec ក្នុង timing unit មួយ ដូចជា ប៉ាគេតមួយ កញ្ចប់មួយ ឬការបំបែកមួយ។
- `iter`៖ ចំនួនឯកតានៅក្នុង sample មួយ។
- `skip`៖ មិនទទេមានន័យជួរនោះមិនបានវាស់ ដែនសំណុំលេខផ្សេងទៀតស្អិតសូន្យ។

ជួរ skip មិនចូលរួម fingerprint របស់រាយការណ៍៖ កាត់សិទ្ធិម្តង ឬឧបករណ៍មិនទាន់ស្អាត មិនមានន័យទិន្នន័យមិនច្បាស់ script ប្រមូលទិន្នន័យនឹង compare ដោយឯករាជ្យថាស្ថានភាពណាត្រូវ skip និងមូលហេតុ។

## ប្រមូលទិន្នន័យពហុ host

`bench/bench.js` compile native និងប្រមូលទិន្នន័យលើ host នីមួយៗតាមបញ្ជីនៅ `~/.config/action/bench.js` រសារាយការណ៍ដើមទៅ `bench/data/<host>.json` ពិនិត្យ fingerprint រវាង host រួច upload រូបភាព ហើយ render ការរ៉េន និងលម្អិតក្នុង `i18n/zh/bench.md` និង `bench/detail.md` នៃ crate ដែលវាស់វែងនីមួយៗ៖ `itun`, `itun_pkt`, `itun_mux`, `itun_bench` និងជួរ NIC ពិតត្រូវគ្នា `itun_linux`, `itun_mac`, `itun_win`។

```sh
./itun_bench/bench/bench.js                 # host ទាំងអស់ក្នុងបញ្ជី
./itun_bench/bench/bench.js --local         # តែម៉ាស៊ីនឯង
./itun_bench/bench/bench.js --host n1,winyx # host ដែលបានកំណត់
./itun_bench/bench/bench.js --real-tun      # បន្ថែមជួរឧបករណ៍ពិត និងប្រើ --features cmp
./itun_bench/bench/bench.js --render        # មិនប្រមូល តែ re-render តាម cache
./itun_bench/bench/bench.js --offline       # រក្សា link SVG ដែលមានរួច មិន upload
./itun_bench/bench/bench.js --timeout 1800  # ពេល wall-clock អតិប្បកម្ព per host ដោយ default 1800 វិ`៕
```

ការប្រមូលទិន្នន័យរសាតាមរយៈ staging directory ដូច្នេះ host ខូច ឬ timeout នឹងរក្សាលទ្ធផលល្អរាល់ដងមុន មិនមើល half-written file ចូលក្នុងរត់នេះ។

- Host ខូចត្រូវបានបង់ចេញពីការរួបរួមរត់នេះ host ដែលនៅសល់បន្ត validate និង render; ពេលគ្មាន host ណាសល់ទើប stop រត់ទាំងអស់។
- ប្រៀបធៀបសំណុំ skip fingerprint របស់រាយការណ៍ fingerprint នៃជួរដែល family loopback និង family ឧបករណ៍ពិតចែករំវាយ និង fingerprint ក្នុងជួរឧបករណ៍ពិត។
- `--render --offline` តែ read cache ដើម្បី generate តារាង និងរូបភាពឡើងវិញ។

## ឧបករណ៍ពិត និងការប្រៀបធៀប

ស្ថានភាពពិតត្រូវការសិទ្ធិបើក `/dev/net/tun` (Linux), `utun` (macOS) ឬ Wintun (Windows) ហើយនឹងផ្លាស់ប្តូរអាត់សន្ទ និង routing table នៃ host។ ណែនាំឱ្យ exec នៅ host ពិសេស ឬ isolated namespace។

- Linux ជាទូទៅត្រូវការ `CAP_NET_ADMIN` macOS ត្រូវការ root Windows ត្រូវការសិទ្ធិ admin។
- Host ដែលមិនមានសិទ្ធិ នឹងសម្គាល់ជួរពិតជា skip មិន stop ការប្រមូលទិន្នន័យរត់ទាំងអស់ទេ។
- ការអនុវត្ត Windows ទាំងពីរ resolve `wintun.dll` ដោយខ្លួនឯង; ពេលត្រូវការទីតាំងមិន default ត្រូវ set `ITUN_WINTUN_DLL` script ប្រមូលទិន្នន័យនឹង pass វាទៅ remote runtime។

ការប្រៀបធៀប `tun-rs` មានតែពេលបើក feature `cmp` ប៉ុណ្ណោះ។ វាប្រើអាត់សន្ទ IPv6 ដូចគ្នា MTU និង traffic UDP loopback ដូចគ្នា វិធីវាស់វែងដូចជួរ `itun` ដូច្នេះជួរនៅ host ដូចគ្នាអាចប្រៀបធៀបផ្ទាល់បាន។

សង្គមក្រុមវិភាគនេះមើលនៅក្បែរដើមអត្ថបទ "វិភាគកម្រិតប្រតិបត្តិភាព" ស្ថានភាពទាំងអស់ និងលម្អិត NIC ពិតមើលនៅចុងអត្ថបទ "លម្អិតវិភាគកម្រិតប្រតិបត្តិភាព" បចេអត្ថបទរនៃ crate នីមួយៗ generate ពីទិន្នន័យរត់ដូចគ្នា។

## តេស្ត

ការគណនាដែលងាយខុសដោយស្ងាត់នៅក្នុងរាយការណ៍ ត្រូវបាន `tests/` គ្របដណ្តប់៖ P50/P99 interpolation, conversion ពេលកាល និងជួរ skip មិនចូលរួម fingerprint របស់រាយការណ៍។ បើក feature `test-util` រួច exec៖

```sh
cargo test -p itun_bench --features test-util
```

## លម្អិតវិភាគកម្រិតប្រតិបត្តិភាព

${ ./bench/detail.md }

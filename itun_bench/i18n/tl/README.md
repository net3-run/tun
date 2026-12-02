# itun_bench

Suite ng benchmark para sa pagproseso ng packet at end-to-end na performance ng `itun`.

Pinagsasamang kinokolekta nito ang throughput, P50/P99 latency bawat yunit, RSS, bilang ng context switch, at deterministic na fingerprint ng output; maaari itong tumakbo sa mga in-memory device nang walang pribilehiyo, at maihahambing din nito ang iba pang implementasyon sa mga aktuwal na TUN device.

Tool itong ginagamit sa workspace at hindi inilalabas sa publiko; ang entry point nito ay `examples/bench.rs` at dalawang `[[bench]]` na `harness = false`.

## Benchmarking

${ ./bench.md }

## Pangunahing Paggamit

```sh
# Patakbuhin ang dalawang suite at mag-output ng JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Sukatin lamang ang pagproseso ng packet
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Idagdag ang aktuwal na TUN loopback; kailangan ng pahintulot upang buksan ang /dev/net/tun, utun, o Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Maaari ring direktang patakbuhin ang isang harness:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Mga Suite

### Suite ng Pagproseso ng Packet

Hindi nagbubukas ng device; direktang sinusukat ang mga hot path ng `itun_pkt` at `itun_mux`.

| Senaryo | Nilalaman | Yunit |
| --- | --- | --- |
| `ipv6_parse` | Pag-parse ng IPv6 header na may fixed length at pag-filter ayon sa destination address, na may pinaghalong routable, link-local, at multicast na packet | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Pag-rewrite ng TCP/UDP checksum | `pkt` |
| `gro_tcp` / `gro_udp` | Pag-aggregate sa receive ng isang batch ng mga segment mula sa parehong flow | `batch` |
| `gso_tcp` / `gso_udp` | Pag-segment sa transmit ng isang superpacket | `split` |
| `mux_cache_hit` | Demultiplexing pagkatapos ng hit sa flow cache | `batch` |
| `mux_lpm_miss` | Longest prefix matching pagkatapos i-clear ang cache | `batch` |

### Suite ng End-to-End

Bilang default, pinapatakbo ng senaryong `serve_local` ang buong loopback sa `MockTunPair`: nag-i-inject ng request ang peer, ipinagpapalit ng virtual network ang mga address at port bago ipadala pabalik, at kinokonsumo ng peer ang reply. Sinasaklaw ng isang round trip ang pagtanggap ng packet ng device, filtering, pool allocation, network dispatch, at pagpapadala ng device.

Nagdaragdag ang `--real-tun` ng senaryong `real_tun`, na nagpapatakbo ng parehong loopback sa aktuwal na device:

- Linux: dalawang configuration na `itun+vnet_hdr` at `itun`.
- macOS: `itun` sa `utun`.
- Windows: `itun` sa Wintun.

Kapag pinagana ang feature na `cmp`, pinapatakbo rin sa mga aktuwal na senaryo ang mga comparison row ng `tun-rs`.

### Batayan ng Pagsukat

Sa bawat senaryo, kino-calibrate muna ang workload ng isang batch upang mapalapit ang isang sample sa target window, pagkatapos ay kumukuha ng 31 sample.

Parehong binibilang ng dalawang suite ang mga payload byte na aktuwal na inilipat ng device, kaya direktang maihahambing ang mga row sa iba't ibang platform.

Iniulat sa bawat row:

- `p50_ns` / `p99_ns`: median at 99th percentile na tagal bawat yunit ng trabaho.
- `mpps` / `throughput_gbps`: hinango mula sa bilang ng mga packet at byte ng median sample.
- `rss_kib`: pinakamataas na resident memory ng proseso.
- `sys_cnt` / `ctx_sw`: voluntary at involuntary context switch; walang katumbas na mga counter ang Windows, kaya palaging zero ang dalawang column.
- `parity`: deterministic na fingerprint ng output ng senaryong iyon.

Ang mga fingerprint ng dalawang end-to-end na senaryo ay nagmumula sa mga byte na aktuwal na ipinadala pabalik ng device, kaya nagbabago ang fingerprint kapag maling packet ang ibinalik, at nagiging skipped ang row kapag walang ibinalik.

Minamarkahan bilang skipped ang buong row kapag hindi naabot ang target na bilang ng round trip, nabigong buksan ang device, o nagkaroon ng error habang sumusukat, at hindi ito isinasama sa paghahambing ng fingerprint ng report.

## Mga Argumento ng Command Line

Nasa pagkatapos ng `--` ang mga runtime argument:

- Mga positional argument na `pkt`, `tun`, `all`: pumili ng suite; default ang `all`.
- `--json`: mag-print ng isang JSON report sa standard output, para i-parse ng mga script ng pangongolekta sa maraming host.
- `--real-tun`: magdagdag ng mga senaryo ng aktuwal na device na nangangailangan ng pribilehiyo.
- `--sec <segundo>`: target window ng isang sample, mula `0.001` hanggang `1.0`, default na `0.05`.
- `--filter <substring>`: mag-iwan lamang ng mga row na naglalaman ng substring na iyon sa pangalan ng senaryo o implementasyon.
- `--bench`: flag na ipinapasa ng Cargo sa mga target na `harness = false`; binabalewala ito ng programa.

Ang `--features cmp` ay compile-time feature ng Cargo, hindi runtime argument; isinasama nito sa binary ang implementasyong panhambing na `tun-rs`.

Ang mga hindi kilalang argumento ay ipinri-print sa standard error at pagkatapos ay binabalewala, kaya makakapagdagdag ang mga wrapper script ng sarili nilang argumento nang hindi pinatitigil ang mahabang pangongolekta.

## JSON Report

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "Modelo ng CPU"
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

Ang mga numerikong field ay nagpapakita lamang ng layout, hindi mga resulta ng pagsukat.

Paglalarawan ng mga field:

- `parity`: tanging `senaryo/implementasyon:fingerprint ng output` ng mga row na hindi na-skip ang saklaw nito; inuuri bago i-hash at hindi nakadepende sa tagal, kaya magkakaiba man ng host at build, makakakuha ng parehong value basta't magkapareho ang output.
- `meta`: operating system, architecture, parallelism na magagamit, at modelo ng CPU na natukoy sa abot ng kaya nitong matukoy.
- `unit`: dami ng trabahong isinasagawa sa isang yunit ng pagti-time, gaya ng isang packet, isang batch, o isang segmentation.
- `iter`: bilang ng unit sa isang sample.
- `skip`: kapag hindi walang laman, hindi nasukat ang row at zero ang iba pang numerikong field.

Hindi isinasama sa fingerprint ng report ang mga skipped row: ang isang permission failure o busy na device ay hindi nangangahulugang hindi deterministic ang output; hiwalay na inihahambing ng script ng pangongolekta kung aling mga senaryo ang na-skip at kung bakit.

## Pangongolekta sa Maraming Host

`bench/bench.js` ay ayon sa listahan ng host sa `~/.config/action/bench.js`, nang isa-isa i-compile nang native at i-collect ang bawat host, ang raw report ay isusulat sa `bench/data/<host>.json`, pagkatapos i-validate ang cross-host fingerprint at i-upload ang mga chart, at ang pagsusuri at detalye ay ma-render sa `i18n/zh/bench.md` at `bench/detail.md` ng bawat na-benchmark crate: `itun`, `itun_pkt`, `itun_mux`, `itun_bench`, at ang mga `itun_linux`, `itun_mac`, `itun_win` na korespond sa mga linya ng tunay na network card.

```sh
./itun_bench/bench/bench.js                 # Lahat ng host sa listahan
./itun_bench/bench/bench.js --local         # Ang local host lamang
./itun_bench/bench/bench.js --host n1,winyx # Tukuyin ang mga host
./itun_bench/bench/bench.js --real-tun      # Magdagdag ng mga row ng aktuwal na device, at gamitin ang --features cmp
./itun_bench/bench/bench.js --render        # Huwag mangolekta; muling mag-render batay sa cache
./itun_bench/bench/bench.js --offline       # Panatilihin ang mga umiiral na SVG link, huwag mag-upload
./itun_bench/bench/bench.js --timeout 1800  # Pinakamataas na wall-clock time bawat host, default na 1800 segundo
```

Ang pangongolekta ay nagsusulat sa pamamagitan ng staging directory, kaya kapag nabigo o nag-timeout ang isang host, nananatili ang huling magandang resulta at walang bahagyang nakasulat na file na nahahalo sa round na ito.

- Inaalis sa pagsasama ng round na ito ang mga host na nabigo, habang nagpapatuloy ang verification at rendering ng iba pang host; ititigil lamang ang buong round kapag wala nang natira.
- Inihahambing ang mga set ng skip, fingerprint ng report, mga fingerprint ng row na magkakatulad sa loopback family at real-device family, at mga fingerprint sa loob ng mga real-device row.
- Binabasa lamang ng `--render --offline` ang cache upang muling buuin ang mga table at chart.

## Mga Aktuwal na Device at Paghahambing

Kailangan ng mga aktuwal na senaryo ng pahintulot na buksan ang `/dev/net/tun` (Linux), `utun` (macOS), o Wintun (Windows), at mababago rin nito ang mga address at routing table ng host. Inirerekomendang patakbuhin ito sa dedikadong host o nakahiwalay na namespace.

- Karaniwang kailangan ng Linux ang `CAP_NET_ADMIN`, ng macOS ang root, at ng Windows ang mga pribilehiyo ng administrator.
- Sa mga host na walang pahintulot, minamarkahan bilang skipped ang mga row ng aktuwal na device sa halip na itigil ang buong round ng pangongolekta.
- Magkahiwalay na nire-resolve ng dalawang implementasyon sa Windows ang `wintun.dll`; kapag kailangan ng non-default na lokasyon, itakda ang `ITUN_WINTUN_DLL`, at ipapasa ito ng script ng pangongolekta sa remote runtime environment.

Magagamit lamang ang panhambing na `tun-rs` kapag pinagana ang feature na `cmp`. Gumagamit ito ng parehong IPv6 address, MTU, at UDP loopback traffic, at ginagamit din nito ang parehong batayan ng pagsukat gaya ng mga row ng `itun`, kaya direktang maihahambing ang mga row sa parehong host.

Ang pagsusuri ng buong suite na ito ay makikita sa 「Pagsusuri ng Performance」 sa simula ng dokumento; ang lahat ng scenario at detalye ng tunay na network card ay makikita sa 「Pagsusuri ng Performance: Detalye」 sa dulo ng dokumento; ang mga korespond na seksyon ng bawat crate ay nabubuo mula sa iisang round ng data.

## Pagsubok

Sinasaklaw ng `tests/` ang arithmetic na pinakamadaling magdulot ng silent error sa report: interpolation ng P50/P99, conversion ng rate, at ang hindi pagsasama ng skipped row sa fingerprint ng report. Patakbuhin pagkatapos paganahin ang feature na `test-util`:

```sh
cargo test -p itun_bench --features test-util
```

## Mga Detalye ng Benchmarking

${ ./bench/detail.md }

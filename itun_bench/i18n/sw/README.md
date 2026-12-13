# itun_bench

Seti ya viwango vya utendaji wa usindikaji wa paketi na kutoka mwani hadi mwani wa `itun`.

Inakusanya kwa usawa wa kupita, uongozo wa P50/P99 kwa kila kipimo, RSS, idadi ya mabadiliko ya muktadha, na alama ya chujio cha matokeo; inaweza kufungua vifaa vya kumbukumbu bila haki maalum, pia inaweza kulinganisha na mabadiliko mengine kwenye vifaa halisi vya TUN.

Hii ni zana inayotumika ndani ya eneo la kazi na haiwezi kutolewa nje; milango ni `examples/bench.rs` na `[[bench]]` mbili zenye `harness = false`.

## Tathmini ya Utendaji

${ ./bench.md }

## Matumizi ya Kimsingi

```sh
# Runisha seti mbili na toe kwa JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Pima usindikaji wa paketi tu
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Ongeza mzunguko halisi wa TUN; inahitaji haki ya kufungua /dev/net/tun, utun, au Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Pia unaweza kuchezeshia harness moja moja:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Seti

### Seti ya Usindikaji wa Paketi

Isi fungue kifaa, kipee njia kavili za `itun_pkt` na `itun_mux` moja kwa moja.

| Mazingira | Maudhui | Kipimo |
| --- | --- | --- |
| `ipv6_parse` | Chuambua vichwa vya IPv6 vya urefu thabiti na kufingia kwa kurasa; taji paketi za kubadilishana, za kufaa, na za kubadilishana mawasiliano | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Andika upya checksum ya TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Ukusanyiko wa kupokea sehemu za mtiririko mmoja kama kundi moja | `batch` |
| `gso_tcp` / `gso_udp` | Utengenezi wa sehemu za kutuma kwa paketi moja kubwa | `split` |
| `mux_cache_hit` | Kugawa baada ya kupata kumbukumbu ya mtiririko | `batch` |
| `mux_lpm_miss` | Baada ya kuondoa kumbukumbu, tumia ulinganifu wa kifungo kirefu zaidi | `batch` |

### Seti ya Kutoka Mwani Had Mwani

Mazingira chache `serve_local` hufanya mzunguko kamili kwenye `MockTunPair`: mmoja anaingiza ombi, mtandao wa kigezo hubadilisha kurasa na milango kisha kuwaandikilia, na mmoja anachukua jibu. Safu moja inawezesha ukutwa kwa paketi na kifaa, ufingia, mgawanyiko wa kumbukumbu, usambazaji wa mtandao, na kutuma na kifaa.

`--real-tun` inaongeza mazingira `real_tun`, ikifanya mzunguko huo huo kwenye kifaa halisi:

- Linux: `itun+vnet_hdr` na `itun`, mifumo mbili.
- macOS: `itun` juu ya `utun`.
- Windows: `itun` juu ya Wintun.

Baada ya kuwasha tabia `cmp`, mazingira halisi pia hufungua safu za kulinganisha za `tun-rs`.

### Misingi ya Vipimo

Kila mazingira kwanza hugawanya kiasi cha kazi mmoja, ili sampuli moja ikuwe karibu na muda wa lengo, kisha kukusanya sampuli 31.

Seti zote mbili zinaweza kuhesabika kwa baibiti za mizigo ambazo kifaa kinabeba halisi, kwa hivyo mistari ya mifumo tofauti inaweza kutembelewa moja kwa moja.

Kila mstari unarahisisha:

- `p50_ns` / `p99_ns`: muda wa wastani na kipindi cha 99 kwa kila kipimo cha kazi.
- `mpps` / `throughput_gbps`: inayopatikana kwa idadi ya paketi na baibiti ya sampuli ya wastani.
- `rss_kib`: kiwango cha juu cha kumbukumbu ya kimya ya mchakato.
- `sys_cnt` / `ctx_sw`: mabadiliko ya muktadha ya hiari na ya isivyo hiari; Windows haina vipimo vinavyolingana, hivyo safu zote mbili zina ukingo wa sifuri.
- `parity`: alama ya chujio cha matokeo ya mazingira hayo.

alama zote mbili za mazingira ya mwani hadi mwani zinapatikana kutoka baibiti ambazo kifaa kimeandikilia halisi, kwa hivyo kuandikilia paketi batile itabadilisha alama, na kuandikilia paketi itasababisha mstari huo kuwa wa kupuuza.

Mistari ambayo haitumii idadi ya safari lengo, kushindwa kwa kufungua kifaa, au hitilafu katika kipimo, huandikwa kama ya kupuuza kote, na haitumii kulinganisha alama ya ripoti.

## Vigeu vya Mstari wa Amri

Vigeu vya muda wa uendeshaji vinapatikana baada ya `--`:

- Vigeu vya nafasi `pkt`, `tun`, `all`: kuchagua seti, chache ni `all`.
- `--json`: kuandika ripoti ya JSON kwenye matokeo ya kawaida, ili skripti ya kukusanya vifaa vingi kuitengeneza.
- `--real-tun`: kuongeza mazingira ya kifaa halisi yanayohitaji haki maalum.
- `--sec <sekunde>`: muda wa lengo wa sampuli moja, kutoka `0.001` hadi `1.0`, chache ni `0.05`.
- `--filter <mfuatano wa herufi>`：Hifadhi tu mistari ambayo jina la tukio au la utekelezaji linajumuisha mfuatano huo wa herufi.
- `--bench`: alama ambayo Cargo inatoa kwa lengo la `harness = false`, programu haina.

`--features cmp` ni tabia ya wakati wa uchakataji wa Cargo, si kigeu cha uendeshaji; inajenga `tun-rs` utekelezaji wa kulinganisha ndani ya faili la binary.

Vigeu visivyotajwa huandikwa kwenye makosa ya kawaida kisha huondolewa, skripti ya nje inaweza kuongeza vigeu vya yenyewe bila kusitisha kukusanya kwa muda mrefu.

## Ripoti ya JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "aina ya CPU"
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

Vyanzo vya namba vinataja nafasi tu, si matokeo ya vipimo.

Maelezo ya vyanzo:

- `parity`: inawasilisha mistari isiyopuuzwa kama `mazingira/utekelezaji:alama ya matokeo`, inapanga na kuhesha, haihusiani na muda, kwa hivyo vifaa tofauti, ujenzi tofauti kama matokeo yanafanana yanapata thamani moja.
- `meta`: mfumo wa uendeshaji, muundo, idadi ya mawasiliano inayopatikana na aina ya CPU iliyochunguzwa kwa jitihada.
- `unit`: idadi ya mara ambazo kipimo kimoja cha muda kinachezeshwa, mfano paketi moja, kundi moja, au utengenezi mmoja.
- `iter`: idadi ya vipimo ambazo sampuli moja inajumuisha.
- `skip`: ikiwepo, inamaanisha mstari huo hukupimwa, vyanzo vingine vya namba ni sifuri.

Mistari iliyopuuzwa haiingii kwenye alama ya ripoti: kushindwa kwa haki au kifaa kibana si sawa na matokeo yenye ushaka, skripti ya kukusanya italinganisha tofauti mazingira yaliyopuuzwa na sababu.

## Kukusanya Kwenye Vifaa Vingi

`bench/bench.js` hukompaili kwenye mazingira asilia na kukusanya data kwa kila mwenyeji kulingana na orodha ya wenyeji iliyo kwenye `~/.config/action/bench.js`, huandika ripoti ghafi kwenye `bench/data/<mwenyeji>.json`, huhakiki alama za kidigitali kati ya wenyeji kisha hupakia chati, na kuonyesha muhtasari na maelezo katika `i18n/zh/bench.md` na `bench/detail.md` vya kila crate inayopimwa：`itun`、`itun_pkt`、`itun_mux`、`itun_bench` pamoja na `itun_linux`、`itun_mac`、`itun_win` zinazolingana na safu za kadi halisi za mtandao。

```sh
./itun_bench/bench/bench.js                 # vifaa vyote orodhani
./itun_bench/bench/bench.js --local         # kifaa hiki tu
./itun_bench/bench/bench.js --host n1,winyx # vifaa vilivyopangiwa
./itun_bench/bench/bench.js --real-tun      # kuongeza mistari ya vifaa halisi, na kutumia --features cmp
./itun_bench/bench/bench.js --render        # usikusanye, andika upya kwa kutumia kumbukumbu
./itun_bench/bench/bench.js --offline       # shikilia viungo vya SVG vilivyopo, usipakie
./itun_bench/bench/bench.js --timeout 1800  # hadi ya wakati wa siki kwa kifaa kimoja, chache ni sekunde 1800
```

Kukusanya kunaitwa kwa kutumia hifadhi ya wakati, kwa hivyo kifaa kisha au muda kisha husimama matokeo mema ya zamani, haitumii faili nusu-kuandikwa kwenye mzunguko huu.

- Vifaa vilivishindwa vinahamishwa nje ya mchanganyiko wa mzunguko huu, vifaa vingine vinaendelea kuthibitisha na kuandika; mzunguko mzima unasimama tu ikiwa hakuna kifaa kilichobaki.
- Kulinganisha seti ya vilivyopuuzwa, alama ya ripoti, alama ya mistari iliyojulikana na familia ya mzunguko na familia ya vifaa halisi, na alama ya ndani ya mistari ya vifaa halisi.
- `--render --offline` inasoma kumbukumbu tu ili kuandika upya orodha na grafu.

## Vifaa Halisi na Ulinganifu

Mazingira halisi yanahitaji haki ya kufungua `/dev/net/tun` (Linux), `utun` (macOS), au Wintun (Windows), na yanabadilisha kurasa na jedwali la njia za mzunguko. Inaoshauriwa kufungua kwenye kifaa maalum au nafasi ya kwanza.

- Linux kwa kawaida inahitaji `CAP_NET_ADMIN`, macOS inahitaji root, Windows inahitaji haki za msimamizi.
- Kifaa kilichopuuzwa huanzisha mistari ya halisi kama ya kupuuza, si kusitisha mzunguko wote wa kukusanya.
- Utekelezaji wa pande zote mbili za Windows huchambua `wintun.dll` kuzi; inapohitaji nafasi isiyokawaida, weka `ITUN_WINTUN_DLL`, skripti ya kukusanya itapita kwa mazingira ya uendeshaji mbali.

Ulinganifu wa `tun-rs` upo tu wakati tabia `cmp` inakuwasha. Inatumia kurasa za IPv6 sawa, MTU, na mtiririko wa UDP mzunguko, misingi ya vipimo ni sawa na mistari ya `itun`, kwa hivyo mistari kwenye kifaa kimoja inaweza kutembelewa moja kwa moja.

Muhtasari wa suti hii ya vipimo upo katika 「Tathmini ya Utendaji」 mwanzoni mwa hati, hali zote na maelezo ya kadi halisi za mtandao yapo katika 「Maelezo ya Tathmini ya Utendaji」 mwishoni mwa hati；sehemu zinazolingana za kila crate hutengenezwa kwa kutumia data ya mzunguko uo huo。

## Majaribio

Hesabu ambazo zinarudi kosa ya kimya zaidi kwenye ripoti zinafichwa na `tests/`: uandishiwa kati ya P50/P99, kubadilisha kasi, na mistari iliyopuuzwa haiingii kwenye alama ya ripoti. Fungua tabia `test-util` kisha uandike:

```sh
cargo test -p itun_bench --features test-util
```

## Maelezo ya Tathmini ya Utendaji

${ ./bench/detail.md }

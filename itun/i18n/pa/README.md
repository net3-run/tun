# itun

[hio](https://atomgit.com/net3/hio) 'ਤੇ ਆਧਾਰਿਤ ਕ੍ਰੋਸ-ਪਲੇਟਫਾਰਮ IPv6 ਧੁਰਾ ਨਿੱਕੇ ਦਾ facade ਲਾਇਬਰੇਰੀ।

ਬਿਜ਼ਨਸ ਕੋਡ ਤੋਂ Linux, macOS ਅਤੇ Windows ਦੇ ਕਰਨਲ ਇੰਟਰਫੇਸ ਵਿੱਚ ਅੰਤਰਾਂ ਨੂੰ ਲੁਕਾਉਂਦੀ ਹੈ, ਕੋਅਰ-ਬਾਈਂਡ ਭੇਜਣ/ਸਵੀਕਾਰ ਲੂਪ, ਸਿੰਗਲ-ਕੋਅਰ ਪੈਕਟ ਪੂਲ, ਰਨਟਾਈਮ ਐਡਰੈਸ ਅਤੇ ਰੂਟਿੰਗ ਨਿਯੰਤਰਣ, ਅਤੇ ਇੱਕ ਧੁਰਾ ਨਿੱਕੇ 'ਤੇ ਕਈ ਧੁਰਾ ਨੈੱਟਵਰਕ ਸੰਭਾਲਣ ਦੀ ਯੋਗਤਾ ਪ੍ਰਦਾਨ ਕਰਦੀ ਹੈ।

ਨੈੱਟਵਰਕ, ਟਿਊਨਲ ਅਤੇ ਟ੍ਰਾਂਸਪੋਰਟ ਪ੍ਰੋਟੋਕੋਲ ਉਪਕਰਣਾਂ ਲਈ ਸਿਰਫ਼ ਇਹੀ crate ਚਾਹੀਦਾ ਹੈ, ਪਲੇਟਫਾਰਮ ਬੈਕਊਂਡ ਦਾ ਸਿੱਧਾ ਚੋਣ ਨਹੀਂ ਕਰਨਾ ਪਵੇਗਾ।

## ਪ੍ਰਗਤੀ ਅਨੁਮਾਨ

${ ./bench.md }

## ਮੌਡਿਊਲ ਬਣਤਰ

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 ਡਿਵਾਈਸ ਨਿਯੰਤਰਣ, ਗਤੀਸ਼ੀਲ ਐਡਰੈਸ/ਰੂਟਿੰਗ ਬਦਲਾਅ, `TunQueue` ਅਤੇ `Vnet` async ਚੁਣੌਤੀ।
- [itun_pkt](https://crates.io/crates/itun_pkt): ਜ਼ੀਰੋ-ਕਲੀਅਰ ਸਿੰਗਲ-ਕੋਅਰ `PktPool` (ਮੂਲ ਢੰਗ ਨਾਲ 128 ਬਾਈਟ ਹੈਡਰ ਰਿਜ਼ਰਵ ਅਤੇ 32 ਬਾਈਟ ਟੇਲ ਰਿਜ਼ਰਵ), IPv6 ਪਾਰਸਿੰਗ ਫ਼ਿਲਟਰ, RFC 1071 checksum ਅਤੇ GRO/GSO ਇੰਜਣ।
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` ਪ੍ਰਤੀ-ਕੋਅਰ ਸੁਤੰਤਰ ਕਤਾਰ, `IFF_VNET_HDR` TCP/UDP GSO/GRO ਊਨਲੋਡ, `AF_NETLINK` ਨਿਯੰਤਰਣ ਅਤੇ `IFA_F_NODAD`।
- [itun_mac](https://crates.io/crates/itun_mac): `utun` ਸਹਿਤ `recvmsg_x` / `sendmsg_x` ਬੈਚ ਵੈਕਟੋਰਿਜ਼ਡ ਭੇਜਣ/ਸਵੀਕਾਰ ਅਤੇ BSD `ioctl` / `PF_ROUTE`।
- [itun_win](https://crates.io/crates/itun_win): Wintun ਸ਼ੇਅਰਡ ਮੈਮੋਰੀ ਰਿੰਗ ਰਾਹੀਂ IOCP ਉੱਡੇਗ ਪੈਕਟ ਚੁਣੌਤੀ, IP Helper ਕਾਨਫਿਗ `DadTransmits = 0`।
- [itun_mock](https://crates.io/crates/itun_mock): ਬਿਨਾਂ ਪ੍ਰਾਈਵੀਲੇਜ਼ ਨਿਰਧਾਰਤ ਦੋ-ਦਿਸ਼ਾਵੀਂ ਮੂਲਕ ਧੁਰਾ ਨਿੱਕੇ।
- [itun_mux](https://crates.io/crates/itun_mux): ਪ੍ਰਿਫਿਕਸ ਓਵਰਲੈਪ ਪ੍ਰਮਾਣਿਤ ਕ੍ਰਿਤੀ, ਨਿਮਨ ਨਿਯੰਤਰਣ ਵਾਧਾ ਅਤੇ ਸਿੰਗਲ-ਕੋਅਰ ਫਲੋ ਕੈਸ਼ ਡਿਵਾਈਡਰ (ਮੂਲ ਢੰਗ ਨਾਲ `mux` ਖਾਸੀਅਤ ਨਾਲ ਸਰਗਰਮ)।
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): ਕ੍ਰੋਸ-ਪਲੇਟਫਾਰਮ ਉੱਚ ਪ੍ਰਾਪਿਰਤਾ ਅਤੇ ਸਿਸਟਮ ਸੇਵਾ, ਡਾਇਨਾਮਿਕ ਲਾਇਬਰੇਰੀ ਅਤੇ ਇਕਸੇਕਯੁਲਫਾਈਲ ਹੌਟ-ਅੱਪਡੇਟ ਨਿਗਰਾਨੀ ਅਤੇ ਪੁਰਾਣੇ ਵਰਜਨ ਦੀ ਅਸਿੰਖ ਕੁਪਾਵਾਪਸੀ (`hot` ਖਾਸੀਅਤ ਨਾਲ ਸਰਗਰਮ)।

ਪਲੇਟਫਾਰਮ ਬੈਕਊਂਡ ਸੰਕਲਨ-ਸਮੇਂ ਬੇਨਾਮ `PlatCtl`, `PlatQueue`, `open_plat` ਨਾਲ ਚੁਣੇ ਜਾਂਦੇ ਹਨ, ਪੈਕਟ ਪਾਥ ਅਤੇ ਨਿਯੰਤਰਣ ਪਾਥ ਦੋਵੇਂ ਵਿੱਚ `dyn` ਫੈਨਸ਼ਨ ਨਹੀਂ ਹੈ।

## hio ਨਾਲ ਸੰਬੰਧ

ਰਨਟਾਈਮ, ਚੈਨਲ ਅਤੇ ਸਿਗਨਲ ਪ੍ਰੋਸੈਸਿੰਗ ਹੁਣ [hio](https://atomgit.com/net3/hio) ਵਿੱਚ ਇਕੱਠੇ ਹੋ ਚੁੱਕੇ ਹਨ, ਪੈਕਟ ਬਲਾਕ ਵੰਡ [hio_buf](https://crates.io/crates/hio_buf) ਵਿੱਚ ਇਕੱਠੀ ਹੈ।

ਇਹ crate hio ਦੇ `chan` ਅਤੇ `signal` ਖਾਸੀਅਤ ਖੋਲ੍ਹਦੀ ਹੈ:

- `CtlHandle` `hio::chan` ਦੀ ਲਾਕਮੁਕਤ MPMC ਚੈਨਲ ਅਤੇ ਇੱਕ-ਵਾਰ ਜਵਾਬ ਇਕਾਈ ਵਰਤਦੀ ਹੈ, ਨਿਯੰਤਰਣ ਹਦਾਇਤਾਂ ਨੂੰ ਕਿਸੇ ਵੀ ਕੋਅਰ ਤੋਂ ਡਿਵਾਈਸ ਕੋਅਰ ਤੱਕ ਪਹੁੰਚਾਉਂਦੀ ਹੈ।
- `stop::ctrl_c` `hio::signal` ਦੀ ਇੱਕ-ਵਾਰ ਰੁਕਾਵਟ ਨਿਰੀਖਣ ਵਰਤਦੀ ਹੈ, ਪ੍ਰਕਿਰਿਆ ਸਿਗਨਲ ਬੈਕਊਂਡ ਨਾਲ ਉਹੀ ਲੈਚ ਸਾਂਝਾ ਕਰਦੀ ਹੈ।

ਪਲੇਟਫਾਰਮ ਬੈਕਊਂਡ ਆਪਣੇ-ਆਪਣੇ ਤੌਰ 'ਤੇ `watch` ਖਾਸੀਅਤ ਖੋਲ੍ਹਦੇ ਹਨ, `hio::watch::wait_raw_fd` ਨਾਲ TUN ਵਰਣਕ, ਨਿਯੰਤਰਣ ਸੌਕਟ ਜਾਂ Wintun ਘਟਨਾ ਸੰਜੋਗ ਦੀ ਰਾਹ ਦੇਖਦੇ ਹਨ, ਖਾਲੀ ਚੱਕਰ ਪੋਲਿੰਗ ਨਹੀਂ।

ਬਿਜ਼ਨਸ ਕੋਡ ਸਿਰਫ਼ `itun` 'ਤੇ ਨਿਰਭਰ ਕਰਦਾ ਹੈ, hio ਦੇ ਪਲੇਟਫਾਰਮ ਡ੍ਰਾਈਵਰ ਦਾ ਸਿੱਧਾ ਚੋਣ ਜਾਂ ਕਾਨਫਿਗ ਨਹੀਂ ਕਰਨਾ ਪਵੇਗਾ।

## ਚੱਲਣ ਤਰੀਕਾ

`run_pinned` `&TunCfg` ਅਤੇ ਇੱਕ "ਇੰਡੈਕਸ ਅਨੁਸਾਰ ਧੁਰਾ ਨੈੱਟਵਰਕ ਬਣਾਉਣ" ਵਾਲਾ ਕਲੋਜ਼ ਲੈਂਦੀ ਹੈ; `serve_local` ਖੋਲ੍ਹੇ ਹੋਏ ਕਤਾਰ, ਨਿਯੰਤਰਣ ਮੁੱਖ, ਪੈਕਟ ਪੂਲ ਅਤੇ ਇੱਕ ਧੁਰਾ ਨੈੱਟਵਰਕ ਲੈਂਦੀ ਹੈ।

### `serve_local`

ਮੌਜੂਦਾ ਥ੍ਰੈਡ ਇੱਕ ਕਤਾਰ ਨੂੰ ਸੰਪੂਰਨ ਰੱਖਦਾ ਹੈ, ਭੇਜਣ/ਸਵੀਕਾਰ ਇੱਕੋ ਚੱਕਰ ਵਿੱਚ ਬਦਲ-ਬਦਲ ਕੇ ਹੁੰਦੇ ਹਨ, ਸਿੰਗਲ-ਕੋਅਰ ਫਾਰਡਿੰਗ, ਟੈਸਟ ਜਾਂ ਕਾਲਰ ਆਪ ਥ੍ਰੈਡ ਚਲਾਉਣ ਵਾਲੇ ਸਥਿਤੀਆਂ ਲਈ ਉਚਿਤ।

ਨਿਯੰਤਰਣ ਚੈਨਲ ਉਹੀ ਕੋਅਰ 'ਤੇ ਸਮਾਂਹ ਕਰਵਾਇਆ ਜਾਂਦਾ ਹੈ, ਇਸ ਕਰਕੇ ਸਥਾਨਕ ਜਾਂ ਕ੍ਰੋਸ-ਕੋਅਰ ਸੁਮਿੱਤ ਨਿਯੰਤਰਣ ਹਦਾਇਤਾਂ ਨਿਯੰਤਰਣ ਕੋਅਰ ਨੂੰ ਜਗਾ ਸਕਦੀਆਂ ਹਨ, ਨਿਰਧਾਰਿਤ ਸਮਾਂ ਪੋਲਿੰਗ 'ਤੇ ਨਿਰਭਰ ਨਹੀਂ।

### `run_pinned`

`queue_cnt` ਅਨੁਸਾਰ ਕੋਅਰ-ਬਾਈਂਡ ਚੱਲਾਇਆ ਜਾਂਦਾ ਹੈ। ਹਰ ਕੋਅਰ ਦਾ ਧੁਰਾ ਨੈੱਟਵਰਕ ਕਲੋਜ਼ ਦੁਆਰਾ ਇੰਡੈਕਸ ਅਨੁਸਾਰ ਬਣਾਇਆ ਜਾਂਦਾ ਹੈ; ਕਲੋਜ਼ ਦੋ ਵਾਰ ਕਾਲੇਗਾ ਜਾਂਦਾ ਹੈ: ਡਿਵਾਈਸ ਖੋਲ੍ਹਣ ਤੋਂ ਪਹਿਲਾਂ ਸਿਰਫ਼ `Vnet::spec` ਪੜ੍ਹਦਾ ਹੈ ਤਾਂ ਜੋ ਭਾਰ ਨਾ ਸਕਣ ਵਾਲੀ ਜਿਓਮੈਟਰੀ ਨੂੰ ਮਨ੍ਹਾਂ ਕੀਤਾ ਜਾ ਸਕੇ, ਫਿਰ ਉਸ ਕੋਅਰ 'ਤੇ ਅਸਲ ਚੱਲਣ ਵਾਲਾ ਉਦਾਹਰਨ ਬਣਾਉਂਦਾ ਹੈ। ਬਣਤਰਕਾਰ ਅਜਿਹੇ ਸੰਪੂਰਨ ਸੰਸਾਧਨ ਨਹੀਂ ਰੱਖ ਸਕਦਾ ਕਿਉਂਕਿ ਪ੍ਰਵੇਗ ਉਦਾਹਰਨ ਤੁਰੰਤ ਫੈਲਾ ਦਿੱਤਾ ਜਾਂਦਾ ਹੈ।

ਕਤਾਰਾਂ ਦੀ ਗਿਣਤੀ ਅਤੇ ਕੋਅਰਾਂ ਦੀ ਗਿਣਤੀ ਦਾ ਮੇਲ:

- ਜਦੋਂ ਬੈਕਊਂਡ ਵਾਪਸ ਕਤਾਰਾਂ ਦੀ ਗਿਣਤੀ ਕੋਅਰਾਂ ਦੀ ਗਿਣਤੀ ਦੇ ਬਰਾਬਰ ਹੋਵੇ, ਤਾਂ ਹਰ ਕੋਅਰ ਇੱਕ ਕਤਾਰ ਨੂੰ ਸੰਪੂਰਨ ਰੱਖਦਾ ਹੈ ਅਤੇ ਡਿਵਾਈਸ ਨੂੰ ਸਿੱਧਾ ਚਲਾਉਂਦਾ ਹੈ।
- ਜਦੋਂ ਬੈਕਊਂਡ ਸਿਰਫ਼ ਇੱਕ ਕਤਾਰ ਪੇਸ਼ ਕਰਦਾ ਹੈ (`utun`, Wintun), ਤਾਂ 0 ਨੰਬਰ ਕੋਅਰ ਡਿਵਾਈਸ ਰੱਖਦਾ ਹੈ ਅਤੇ ਫਲੋ ਦੇ ਹੈਸ਼ ਅਨੁਸਾਰ ਪੈਕਟਾਂ ਨੂੰ ਬਾਕੀ ਕੋਅਰਾਂ 'ਤੇ ਫੈਨ-ਆਉਟ ਕਰਦਾ ਹੈ।
- ਜਦੋਂ ਕਤਾਰਾਂ ਦੀ ਗਿਣਤੀ ਨਾ ਤਾਂ ਕੋਅਰਾਂ ਦੀ ਗਿਣਤੀ ਦੇ ਬਰਾਬਰ ਹੋਵੇ ਨਾ ਤਾਂ 1 (0, ਜਾਂ ਇੱਕ ਤੋਂ ਵੱਧ ਪਰ ਕੋਅਰਾਂ ਦੇ ਬਰਾਬਰ ਨਹੀਂ), ਤਾਂ ਇਸ ਨੂੰ ਬੈਕਊਂਡ ਅਸਮਰਥ ਮੰਨਿਆ ਜਾਂਦਾ ਹੈ, ਸਿੱਧਾ ਗਲਤੀ ਦਿਖਾਈ ਜਾਂਦੀ ਹੈ, ਬਾਕੀ ਕਤਾਰਾਂ ਨੂੰ ਕਈ ਕੋਅਰਾਂ 'ਤੇ ਮਜਬੂਰਾ ਵੰਡਣ ਦੀ ਥਾਂ।

ਫੈਨ-ਆਉਟ ਦੀ ਰੂਟਿੰਗ ਕੀ ਸਿੰਗਲ-ਦਿਸ਼ਾ ਪੈਂਟੀ-ਟਿਊਪਲ ਹੈਸ਼ ਹੈ, ਉਸੇ ਕਨੈਕਸ਼ਨ ਦੇ ਦੋੋਂ ਦਿਸ਼ਾਵਾਂ ਵੱਖ-ਵੱਖ ਕੋਅਰਾਂ 'ਤੇ ਜਾਵੇਗੀ, ਇਸ ਕਰਕੇ ਪ੍ਰਤੀ-ਫਲੋ ਅਵਸਥਾ ਦਿਸ਼ਾ ਅਨੁਸਾਰ ਵੱਖ ਰੱਖਣੀ ਹੈ।

ਫੈਨ-ਆਉਟ ਲਿੰਕ ਦੀ ਚੈਨਲ ਭਰਨ ਵੇਲੇ ਨਿੱਕੇ-ਅਨੁਸਾਰ ਪੈਕਟ-ਡਰਾਪ ਮਾਨਤਾ ਦਿੱਤੀ ਜਾਂਦੀ ਹੈ, ਨਿਯੰਤਰਣ ਕੋਅਰ ਨੂੰ ਰੋਕਿਆ ਨਹੀਂ ਜਾਂਦਾ। ਅਪਸਟਰੀਮ ਜਵਾਬ ਪ੍ਰਤੀ-ਬੈਚ ਵੱਧ ਤੋਂ ਵੱਧ ਲਗਭਗ `64 - 64/(ਕੋਅਰ ਗਿਣਤੀ+1)` ਖੋਹਦੇ ਹਨ, ਆਪਣੇ ਕੋਅਰ ਦੇ ਨਿਕਾਸ ਲਈ ਜਗ੍ਹਾ ਛੱਡ ਕੇ।

ਸਿੱਧਾ ਕਨੈਕਸ਼ਨ, ਫੈਨ-ਆਉਟ ਮਾਲਕ ਅਤੇ ਕੰਮ ਕੋਅਰ ਦਾ ਨਿਕਾਸ ਸਾਰੇ ਪੈਕਟ-ਸਵੀਕਾਰ/ਡਾਊਨਸਟ੍ਰੀਮ ਸਮਾਂਹ ਪੋਲਿੰਗ ਨਾਲ ਮੇਲਦੇ ਹਨ: `poll_tun_tx` ਲੰਬੇ ਸਮੇਂ `Pending` ਰਹੇ ਹੋਵੇ ਤਾਂ ਵੀ ਪੈਕਟ ਸਵੀਕਾਰ ਕਰ ਸਕਦਾ ਹੈ ਅਤੇ ਰੁਕਾਵਟ ਦਾ ਜਵਾਬ ਦੇ ਸਕਦਾ ਹੈ; ਇਹ ਕਾਲਸੈਂਥ ਯੋਗ ਹੋਣਾ ਜ਼ਰੂਰੀ ਹੈ। `Ok(0)` ਵਾਪਸ ਹੋਣ ਤੋਂ ਬਾਅਦ, ਅਗਲੇ ਪੈਕਟ-ਸਵੀਕਾਰ, ਪੈਕਟ-ਵਾਪਸੀ ਜਾਂ ਡਾਊਨਸਟ੍ਰੀਮ ਘਟਨਾ ਤੱਕ ਦੁਬਾਰਾ ਪੋਲਿੰਗ ਨਹੀਂ ਹੁੰਦੀ।

### ਜਿਓਮੈਟਰੀ ਪ੍ਰਮਾਣਿਕ

ਸਵੀਕਾਰ ਬੁਫ਼ਰ ਦੀ ਜਿਓਮੈਟਰੀ `TunCfg` ਤੋਂ ਨਿਰਧਾਰਤ ਹੁੰਦੀ ਹੈ, `Vnet::spec` ਸਿਰਫ਼ ਘੱਟ ਮੰਗ ਕਰ ਸਕਦਾ ਹੈ। ਹੈਡਰ ਰਿਜ਼ਰਵ, ਟੇਲ ਰਿਜ਼ਰਵ ਜਾਂ MTU ਕਾਨਫਿਗ ਵਾਲੋਂ ਵੱਧ ਹੋਵੇ ਤਾਂ, `run_pinned` ਡਿਵਾਈਸ ਖੋਲ੍ਹਣ ਤੋਂ ਪਹਿਲਾਂ ਹੀ ਉਸ ਨੈੱਟਵਰਕ ਨੂੰ ਮਨ੍ਹਾਂ ਕਰ ਦਿੰਦੀ ਹੈ, ਵਾਅਦੇ ਤੋਂ ਛੋਟਾ ਬਲਾਕ ਨਹੀਂ ਮੋਹ ਲਾਉਂਦੀ।

`serve_local` ਨੂੰ `TunCfg` ਨਹੀਂ ਮਿਲਦਾ, ਇਹ ਮੁਕਾਬਲਾ ਕਾਲਰ 'ਤੇ ਹੀ ਹੈ।

### ਰੁਕਾਵਟ ਅਤੇ ਗਲਤੀਆਂ

ਕਿਸੇ ਵੀ ਕੋਅਰ ਦਾ ਸਮਾਪਤ ਹੋਣਾ (ਗਲਤੀ ਜਾਂ stop) ਬਾਕੀ ਕੋਅਰਾਂ ਨੂੰ ਰੁਕਾਵਟ ਫੈਲਾਉਂਦਾ ਹੈ, ਸਿੱਧਾ ਕਨੈਕਸ਼ਨ ਅਤੇ ਫੈਨ-ਆਉਟ ਵਿਵਹਾਰ ਇੱਕੋ ਜਿਹੇ ਹਨ।

ਸਾਰੇ ਸਮਾਪਤ ਹੋਣ ਤੋਂ ਬਾਅਦ, ਛੋਟਾ ਆਇਤਨ ਵਾਲੇ ਫੇਲ੍ਹ ਕੋਅਰ ਦੀ ਗਲਤੀ ਵਾਪਸ ਹੁੰਦੀ ਹੈ, ਸਮਾਂ-ਅਨੁਸਾਰ ਪਹਿਲੀ ਵਾਲੀ ਦੀ ਥਾਂ; `Closed` ਸਿਰਫ਼ ਐਮਰਜੈਂਸੀ ਵਜੋਂ ਹੈ, ਅਸਲ ਗਲਤੀ ਹੋਵੇ ਤਾਂ ਅਸਲ ਗਲਤੀ ਵਾਪਸ ਹੁੰਦੀ ਹੈ।

`run_pinned` ਆਪਣੇ ਆਪ ਵਿੱਚ ਰੁਕਾਵਟ ਪੈਰਾਮੀਟਰ ਨਹੀਂ ਲੈਂਦੀ, stop ਸਰੋਤ ਕਦੇ ਨਹੀਂ ਸਮਾਪਤ ਹੁੰਦਾ, ਇਸ ਕਰਕੇ ਸਿਰਫ਼ ਗਲਤੀ ਨਾਲ ਸਮਾਪਤ ਹੋ ਸਕਦਾ ਹੈ। ਠੀਕ ਰੁਕਾਵਟ ਲੱਗਦੀ ਹੈ ਤਾਂ `run_pinned_with_stop` ਵਰਤੋ, ਸਮਾਪਤੀ ਤੋਂ ਬਾਅਦ ਹਰ ਕੋਅਰ ਸਧਾਰਣ `on_detach` ਰਾਹੀਂ ਵੱਲੀ ਜਾਂਦਾ ਹੈ ਅਤੇ `Ok(())` ਵਾਪਸ ਕਰਦਾ ਹੈ।

## ਸੁਭਾਵਿਤ ਰੁਕਾਵਟ

`run_pinned_with_stop` ਇੱਕ ਰੁਕਾਵਟ ਫੈਕਟਰੀ ਲੈਂਦੀ ਹੈ। ਫੈਕਟਰੀ ਪ੍ਰਤੀ-ਕੋਅਰ ਇੱਕ ਵਾਰ ਕਾਲਦੀ ਹੈ, ਪਰ ਜੇ**ਕਿਸੇ ਵੀ** future ਸਮਾਪਤ ਹੋਵੇ, runner ਰੁਕਾਵਟ ਘਟਨਾ ਨੂੰ ਬਾਕੀ ਕੋਅਰਾਂ 'ਤੇ ਫੈਲਾਉਂਦਾ ਹੈ; `Notify::notify_one` ਦੀ ਸਟੋਰੇਜ਼ ਪੇਰਮਿਟ "ਅਜੇ poll ਨਹੀਂ ਹੋਇਆ" ਵਿੰਡੋ ਨੂੰ ਢਕਣ ਲਈ ਕਾਫ਼ੀ ਹੈ, ਜਦੋਂ ਕਿ `notify_waiters` ਕੋਈ ਪ੍ਰਤੀਸੀਂਤਕਾਰ ਨਾ ਹੋਵੇ ਤਾਂ ਘਟਨਾ ਖੋਹ ਜਾਂਦੀ ਹੈ।

`itun::stop::ctrl_c` ਪਹਿਲੀ Ctrl+C 'ਤੇ ਸਮਾਪਤ ਹੁੰਦਾ ਹੈ, Unix 'ਤੇ ਇੱਕੋ ਸਮੇਂ `SIGTERM` ਦਾ ਜਵਾਬ ਦਿੰਦਾ ਹੈ। ਇਹ hio ਰਨਟਾਈਮ ਵਿੱਚ ਪਹਿਲਾ poll ਹੋਣ ਤੱਕ ਅਸਲ ਵਿੱਚ ਅਸ਼ਰਾਫ਼ ਨਹੀਂ ਹੁੰਦਾ; ਸਿਗਨਲ ਅਸ਼ਰਾਫ਼ ਨਹੀਂ ਕਰ ਸਕਣ ਵਾਲਾ ਬੈਕਊਂਡ future ਨੂੰ ਹਮੇਸ਼ਾ ਲਈ ਲਟਕਣਾ ਛੱਡਦਾ ਹੈ, ਜਿਸ ਨਾਲ ਡਿਵਾਈਸ ਚੱਲਦੀ ਰਹਿੰਦੀ ਹੈ, ਸਿਗਨਲ ਸੰਸਥਾ ਦੀ ਅਣਹੋਂਦ ਨੂੰ ਖਾਲੀ ਰੁਕਾਵਟ ਬਣਾਉਣ ਦੀ ਥਾਂ।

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
  // ਫੈਕਟਰੀ ਪ੍ਰਤੀ-ਕੋਅਰ ਇੱਕ ਵਾਰ ਕਾਲਦੀ ਹੈ; ਕਿਸੇ ਵੀ future ਦਾ ਸਮਾਪਤ ਹੋਣਾ ਸਾਰੇ ਕੋਅਰਾਂ ਨੂੰ ਰੋਕ ਦਿੰਦਾ ਹੈ।
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

ਨਿਯੰਤਰਣ ਮੁੱਖ ਸਿਰਫ਼ ਨਿਯੰਤਰਣ ਹੈਂਡਲ ਰੱਖਣ ਵਾਲੇ ਕੋਅਰ 'ਤੇ ਹੁੰਦਾ ਹੈ। ਉਹ ਕੋਅਰ ਹਦਾਇਤਾਂ ਸੰਭਾਲਦਾ ਰਹਿੰਦਾ ਹੈ ਤਦ ਤੱਕ ਜਦੋਂ ਬਾਕੀ ਕੋਅਰਾਂ ਦੇ `on_detach` ਸਮਾਪਤ ਨਹੀਂ ਹੁੰਦੇ; ਪੋਰਟ ਬੰਦ ਹੋਣ ਦੀ ਰਾਹ ਦੇਖਣ ਦਾ 5 ਸਕਿੰਟ ਦੀ ਹੱਦ ਹੈ, ਇਸ ਕਰਕੇ ਹਰ ਕੋਅਰ detach ਵਿੱਚ ਐਡਰੈਸ ਅਤੇ ਰੂਟਿੰਗ ਸਾਫ਼ ਕਰ ਸਕਦਾ ਹੈ। ਪਰ ਕਾਲ ਦੇ ਵਾਪਸ ਹੋਣੇ ਹੋਣ ਦੇ ਬਾਵਜੂਦ ਹਰ ਕੋਅਰ ਦੇ future ਦੇ ਸਮਾਪਤ ਹੋਣ 'ਤੇ ਨਿਰਭਰ ਹੈ, ਨੈੱਟਵਰਕ ਆਪਣੇ ਆਪ ਕਦੇ ਵਾਪਸ ਨਾ ਹੋਵੇ ਤਾਂ ਜ਼ਬਰਦਸਤੀ ਰੱਦ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ।

`serve_local` ਵੀ `stop` future ਲੈਂਦੀ ਹੈ। ਸੰਪੂਰਨ ਸਥਾਨਕ ਮੂਲਕ ਰੁਕਾਵਟ ਉਦਾਹਰਨ `examples/ctrl_c.rs` ਵਿੱਚ ਵੇਖੋ।

ਜਦੋਂ ਰੈਂਡਰਿੰਗ ਲੂਪ ਵਿੱਚ future ਦੀ ਰਾਹ ਦੇਖੇ ਬਿਨਾਂ ਪੋਲਿੰਗ ਕਰਨੀ ਪਵੇ, ਤਾਂ [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) ਦਾ `CtrlC` ਲੈਚ ਵਰਤੋ:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio ਰਨਟਾਈਮ ਦੇ ਅੰਦਰ Ctrl+C ਅਤੇ Unix SIGTERM ਅਸ਼ਰਾਫ਼ ਕਰੋ।
  if !sig.watch_shutdown() {
    // ਮੌਜੂਦਾ ਥ੍ਰੈਡ hio ਰਨਟਾਈਮ ਦੇ ਅੰਦਰ ਨਹੀਂ ਹੈ, ਸਿਗਨਲ ਅਸ਼ਰਾਫ਼ ਨਹੀਂ ਹੋਇਆ।
    return;
  }
  loop {
    // ਇੱਕ ਫ੍ਰੇਮ ਰੈਂਡਰ ਕਰੋ; ਪ੍ਰਤੀ-ਫ੍ਰੇਮ ਸਿਰਫ਼ ਇੱਕ ਐਟਮਿਕ ਪੜ੍ਹਾਈ, ਕੋਈ future ਨਹੀਂ ਬਣਾਇਆ ਜਾਂਦਾ।
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ਅਤੇ `hio_ctrl_c` ਉਹੀ ਸਿਗਨਲ ਬੈਕਊਂਡ ਸਾਂਝਾ ਕਰਦੇ ਹਨ। ਜਦੋਂ ਤੱਕ `watch` / `watch_shutdown` ਨਾ ਕਾਲੇ ਜਾਣ, ਲੈਚ ਰੱਖਣਾ ਆਪ ਪ੍ਰਕਿਰਿਆ ਹੈਂਡਲਰ ਨਹੀਂ ਲਾਉਂਦਾ, ਨਾ ਹੀ ਗਲੋਬਲ ਪੈਰ-ਪ੍ਰਭਾਵ ਪੈਂਦੇ ਹਨ।

## ਡਾਇਨਾਮਿਕ ਨਿਯੰਤਰਣ

ਹਰ ਐਂਟਰੀ ਪੁਆਇੰਟ ਧੁਰਾ ਨੈੱਟਵਰਕ ਨੂੰ ਕਲੋਨੇਬਲ `CtlHandle` ਸੌਂਪਦਾ ਹੈ। ਨੀਲੇ ਟਾਸਕ ਡਿਵਾਈਸ ਚੱਲਦੇ ਸਮੇਂ ਧੁਰਾ IPv6 ਐਡਰੈਸ ਅਤੇ ਰੂਟਿੰਗ ਜੋੜ/ਹਟਾ ਸਕਦੇ ਹਨ, ਜਾਂ MTU ਠੀਕ ਕਰ ਸਕਦੇ ਹਨ।

ਹੈਂਡਲ ਇੱਕ ਹਦਾਇਤ ਸੁਮਿੱਤ ਕਰਦਾ ਹੈ ਅਤੇ ਨਿਯੰਤਰਣ ਕੋਅਰ ਲਾਗੂ ਹੋਣ ਤੱਕ ਰਾਹ ਦੇਖਦਾ ਹੈ: ਸੰਪੂਰਨ ਲਾਕਮੁਕਤ, ਹਦਾਇਤ ਆਪ ਖਸ਼ੀ ਕੀਤੀ ਜਾਂਦੀ ਹੈ ਕਾਪੀ ਦੇ ਬਦਲੇ, ਕਤਾਰ ਸਿਰਫ਼ ਵਾਧੇ 'ਤੇ ਵੰਡੀ ਜਾਂਦੀ ਹੈ।

- ਪਹਿਲਾਂ ਹੀ ਸਮਾਪਤ ਰਨ ਲਈ ਬਣਾਇਆ ਹੈਂਡਲ ਤੁਰੰਤ `Closed` ਵਾਪਸ ਕਰਦਾ ਹੈ।
- ਜਦੋਂ ਕਿਸੇ runner ਦੁਆਰਾ ਨਿਯੰਤਰਣ ਸੇਵਾ ਨਹੀਂ ਰੱਖੀ ਗਈ ਤਾਂ ਬਣਾਇਆ ਹੈਂਡਲ ਅਗਲੇ ਰਨ ਦੀ ਰਾਹ ਦੇਖਦਾ ਹੈ, ਕਿਉਂਕਿ ਉਹੀ ਸਮਾਂ ਹੈ ਜਦੋਂ ਨਿਯੰਤਰਣ ਕੋਅਰ ਮੌਜੂਦ ਹੈ ਅਤੇ ਹਦਾਇਤਾਂ ਸੰਭਾਲਦਾ ਹੈ।
- ਨਿਯੰਤਰਣ ਸੇਵਾ ਰਨ ਦੇ ਅੰਤ ਵਿੱਚ ਮੌਜੂਦਾ ਜਨਰੇਸ਼ਨ ਬੰਦ ਕਰਕੇ ਖਾਲੀ ਨਵੀਂ ਜਨਰੇਸ਼ਨ ਖੋਲ੍ਹਦੀ ਹੈ, ਇਸ ਕਰਕੇ ਕੰਤੀ ਵਿੱਚ ਦੇਰੀ ਨਾਲ ਪਹੁੰਚੀ ਸੁਮਿੱਤੀ ਵੀ `Closed` ਮਿਲਦੀ ਹੈ, ਹਮੇਸ਼ਾ ਜਵਾਬ ਨਾ ਮਿਲਣ ਦੀ ਥਾਂ।

## ਵਰਤੋਂ ਦੇਖਾਵੇਂ

### ਆਪਣਾ ਧੁਰਾ ਨੈੱਟਵਰਕ ਅਤੇ ਡਾਇਨਾਮਿਕ ਨਿਯੰਤਰਣ

`Vnet` ਲਾਗੂ ਕਰਕੇ ਕਰਨਲ ਤੋਂ ਆਉਂਦੇ IPv6 ਡਾਟਾ ਪੈਕਟ ਸੰਭਾਲੋ, ਅਤੇ `CtlSink` ਰਾਹੀਂ ਰਨਟਾਈਮ ਵਿੱਚ ਐਡਰੈਸ, ਰੂਟਿੰਗ ਜੋੜ/ਹਟਾਓ ਜਾਂ MTU ਠੀਕ ਕਰੋ:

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
    // ਮਾਉਂਟ ਹੋਣ 'ਤੇ ਸ਼ੁਰੂਆਤੀ ਧੁਰਾ IPv6 ਐਡਰੈਸ ਲਿਖੋ।
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // ਰਿਜ਼ਰਵ ਟੇਲ ਵਿੱਚ ਜਗ੍ਹਾ 'ਤੇ ਇੰਕੈਪਸੁਲੇਸ਼ਨ ਚਿੰਨ੍ਹ ਜੋੜੋ, ਪੇਲਡ ਡਾਟਾ ਖਸ਼ਣ ਦੀ ਲੋੜ ਨਹੀਂ।
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // ਪਹਿਲੇ ਪੈਕਟ 'ਤੇ ਇੱਕ ਵਾਰ ਐਡਰੈਸ, ਰੂਟਿੰਗ ਜੋੜੀ ਕੇ ਐਮਟੀਯੂ ਠੀਕ ਕੀਤਾ, ਬਾਅਦ ਦੇ ਬੈਚਾਂ ਵਿੱਚ ਦੁਹਰਾਵੇਂ ਸਿਸਟਮ ਕਾਲ ਨਹੀਂ।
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

ਸੰਪੂਰਨ ਚੱਲਣਯੋਗ ਉਦਾਹਰਨ `examples/echo_mock.rs` ਵਿੱਚ ਵੇਖੋ।

### ਸਥਾਨਕ ਚਾਲ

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

`MockTunPair` `itun::mock` ਵਿੱਚ ਹੈ, crate ਮੂਲ ਵਿੱਚ ਦੁਬਾਰਾ-ਨਿਰਧਾਰਤ ਨਹੀਂ; `CtlServer`, `serve_local`, `run_pinned_with_stop` ਸਿੱਧੇ `itun` ਮੂਲ ਤੋਂ ਆਧਿਨ ਕਰੇ।

### ਕਈ ਧੁਰਾ ਨੈੱਟਵਰਕ ਇੱਕ ਨਿੱਕੇ ਸਾਂਝਾ ਡਿਵਾਈਡ

ਮੂਲ ਢੰਗ ਨਾਲ ਖੁੱਲ੍ਹੀ `mux` ਮੌਡਿਊਲ `ClaimTable` ਦੀ ਵਰਤੋਂ ਪ੍ਰਿਫਿਕਸ ਓਵਰਲੈਪ ਪ੍ਰਮਾਣਿਤ ਕਰਨ ਅਤੇ ਨਿਮਨ ਨਿਯੰਤਰਣ ਵਾਧਾ ਭੇਜਣ ਲਈ ਕਰਦੀ ਹੈ, `MuxRouter` ਰਾਹੀਂ ਫਲੋ ਕੈਸ਼ ਅਨੁਸਾਰ ਐਨੇ ਧੁਰਾ ਨੈੱਟਵਰਕ ਨੂੰ ਵੰਡਦਾ ਹੈ:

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
  // ਤੀਜਾ ਪੈਰਾਮੀਟਰ ਡਿਵਾਈਸ ਦਾ ਆਪਣਾ MTU ਹੈ: ਅੰਤਿਮ MTU ਵਾਲਾ ਨੈੱਟਵਰਕ ਚੁੱਕਦੇ ਵੇਲੇ ਇਸ ਨਾਲ ਬਹਾਲ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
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

ਸੰਪੂਰਨ ਉਦਾਹਰਨ `examples/mux_demo.rs` ਵਿੱਚ ਵੇਖੋ।

## ਇੰਟਰਫੇਸ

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

ਮੌਜੂਦਾ ਕੋਅਰ 'ਤੇ ਇੱਕ ਕਤਾਰ ਅਤੇ ਇੱਕ ਧੁਰਾ ਨੈੱਟਵਰਕ ਚਲਾਓ। ਪਹਿਲਾਂ `Vnet::spec` ਦੀ ਪਰਿਕਸ਼ਾ ਕਰੋ ਕਿ ਪੂਲ ਬਲਾਕ ਸੰਭਾਲ ਸਕਦਾ ਹੈ, ਫਿਰ ਨੈੱਟਵਰਕ ਮਾਉਂਟ ਕਰੋ, ਭੇਜਣ/ਸਵੀਕਾਰ ਬਦਲ-ਬਦਲ ਕਰੋ, ਰੁਕਣ ਜਾਂ ਗਲਤੀ 'ਤੇ `on_detach` ਚਲਾਓ। ਲੂਪ ਗਲਤੀ ਪਹਿਲਾਂ ਦੱਸੀ ਜਾਂਦੀ ਹੈ, ਨਹੀਂ ਤਾਂ ਊਨਲੋਡ ਗਲਤੀ ਦੱਸੀ ਜਾਂਦੀ ਹੈ।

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

`queue_cnt` ਅਨੁਸਾਰ ਕੋਅਰ-ਬਾਈਂਡ ਚੱਲਾਓ, ਪ੍ਰਤੀ-ਕੋਅਰ ਇੱਕ ਧੁਰਾ ਨੈੱਟਵਰਕ। `Placement` CPU ਚੁਣਦਾ ਹੈ, ਮੂਲ ਢੰਗ ਨਾਲ ਭੌਤਿਕ ਪ੍ਰਿਫਾਰਮੈਂਸ ਕੋਅਰ ਪਹਿਲਾਂ। ਰੁਕਾਵਟ ਸਰੋਤ ਨਾ ਹੋਵੇ ਤਾਂ ਸਿਰਫ਼ ਡਿਵਾਈਸ ਗਲਤੀ ਜਾਂ ਫੈਨ-ਆਉਟ ਕੰਮ ਕੋਅਰ ਦੇ ਸਮਾਪਤ ਹੋਣ 'ਤੇ ਵਾਪਸ ਹੁੰਦਾ ਹੈ।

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

`run_pinned` ਵਰਗਾ, ਪਰ ਹਰ ਕੋਅਰ ਨੂੰ ਇੱਕ ਰੁਕਾਵਟ future ਮਿਲਦਾ ਹੈ; ਕਿਸੇ ਵੀ ਦਾ ਸਮਾਪਤ ਹੋਣਾ ਰੁਕਾਵਟ ਫੈਲਾਉਂਦਾ ਹੈ ਅਤੇ `Ok(())` ਨਾਲ ਸਮਾਪਤ ਹੁੰਦਾ ਹੈ। ਕੋਅਰ ਗਿਣਤੀ, ਟੋਪਾਲਜੀ ਅਤੇ ਜਿਓਮੈਟਰੀ ਸਾਰੇ ਡਿਵਾਈਸ ਖੋਲ੍ਹਣ ਤੋਂ ਪਹਿਲਾਂ ਪਰਖੇ ਜਾਂਦੇ ਹਨ।

### `CtlServer::new`

ਖੋਲ੍ਹੇ ਹੋਏ ਸਿੰਕਰਨ ਡਿਵਾਈਸ ਨਿਯੰਤਰਣ ਹੈਂਡਲ ਨੂੰ ਵਰੈਪ ਕਰੋ। ਹਰ ਡਿਵਾਈਸ ਕੋਅਰ 'ਤੇ ਸਿਰਫ਼ ਇੱਕ ਸੇਵਾ ਉਦਾਹਰਨ ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ।

### `CtlServer::handle`

ਮੌਜੂਦਾ ਨਿਯੰਤਰਣ ਜਨਰੇਸ਼ਨ ਵਾਲਾ `CtlHandle` ਬਣਾਓ। ਰਨ ਸਮਾਪਤ ਹੋਣ ਤੋਂ ਬਾਅਦ ਹੈਂਡਲ ਹਦਾਇਤ ਸੁਮਿੱਤ ਕਰਦੇ ਹੀ `Closed` ਵਾਪਸ ਕਰਦਾ ਹੈ; ਰਨ ਸ਼ੁਰੂ ਹੋਣ ਤੋਂ ਪਹਿਲਾਂ ਬਣਾਇਆ ਹੈਂਡਲ ਅਗਲੇ ਰਨ ਦੀ ਰਾਹ ਦੇਖਦਾ ਹੈ।

### `CtlServer::ctl`

ਸੇਵਾ ਵਾਲੇ ਸਿੰਕਰਨ ਡਿਵਾਈਸ ਹੈਂਡਲ ਨੂੰ ਲਓ, ਰਨ ਤੋਂ ਪਹਿਲਾਂ ਕਾਨਫਿਗ ਜਾਂ ਰਨ ਤੋਂ ਬਾਅਦ ਵਾਪਸ ਪੜ੍ਹਨ ਲਈ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ।

### `CtlHandle`

`CtlSink` ਲਾਗੂ ਕਰੋ, `'static + Send + Sync + Clone`। `submit` `CtlCmd` ਨੂੰ ਲਾਕਮੁਕਤ ਕਤਾਰ ਵਿੱਚ ਭੇਜਦਾ ਹੈ ਅਤੇ ਨਿਯੰਤਰਣ ਕੋਅਰ ਲਾਗੂ ਕਰਨ ਤੋਂ ਬਾਅਦ ਸਮਾਪਤ ਹੁੰਦਾ ਹੈ; ਐਡਰੈਸ, ਰੂਟਿੰਗ ਅਤੇ MTU ਦੇ ਸ਼ਾਰਟਕਟ ਮੈਥੌਡ `CtlSink` ਦੁਆਰਾ ਪ੍ਰਦਾਨ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

### `stop::ctrl_c`

ਪਹਿਲੀ Ctrl+C ਦੀ ਰਾਹ ਦੇਖੋ, Unix 'ਤੇ ਇੱਕੋ ਸਮੇਂ `SIGTERM` ਦੀ ਵੀ ਰਾਹ ਦੇਖੋ। `run_pinned_with_stop` ਦਾ ਫੈਕਟਰੀ ਜਾਂ `serve_local` ਦਾ stop future ਵਜੋਂ ਵਰਤੋ। ਉਪਲਬਧ ਸਿਗਨਲ ਬੈਕਊਂਡ ਨਾ ਹੋਵੇ ਤਾਂ ਹਮੇਸ਼ਾ ਲਈ ਲਟਕਾ।

### `open_plat`

ਟਾਰਗੇਟ ਪਲੇਟਫਾਰਮ ਅਨੁਸਾਰ ਡਿਵਾਈਸ ਖੋਲ੍ਹੋ ਅਤੇ `(PlatCtl, Vec<PlatQueue>)` ਵਾਪਸ ਕਰੋ। Linux ਇੰਟਰਫੇਸ ਉੱਠਾ ਕਰਦਾ ਹੈ; macOS ਪਹਿਲਾਂ ਕਤਾਰ ਖੋਲ੍ਹਦਾ ਹੈ ਫਿਰ ਉਸਦੇ ਨਾਮ ਨਾਲ ਨਿਯੰਤਰਣ ਮੁੱਖ ਬਣਾਉਂਦਾ ਹੈ; Windows Wintun ਏਡਾਪਟਰ ਅਤੇ ਸੈਸ਼ਨ ਖੋਲ੍ਹਦਾ ਜਾਂ ਬਣਾਉਂਦਾ ਹੈ।

### `PlatCtl` / `PlatQueue`

ਸੰਕਲਨ-ਸਮੇਂ ਚੁਣੇ ਪਲੇਟਫਾਰਮ ਨਿਯੰਤਰਣ ਹੈਂਡਲ ਅਤੇ ਕਤਾਰ ਆਕਾਰ: Linux ਲਈ `LinuxTunCtl` / `LinuxTunQueue`, macOS ਲਈ `MacTunCtl` / `MacTunQueue`, Windows ਲਈ `WinTunCtl` / `WinTunQueue`। ਦੋਵੇਂ ਕ੍ਰਮਵਾਰ `TunCtl` ਅਤੇ `TunQueue<Batch = PktBatch>` ਲਾਗੂ ਕਰਦੇ ਹਨ।

### `Error`

ਫ਼ਾਸ਼ੇਦ ਟਿਊਨ ਗਲਤੀਆਂ: `Tun(TunError)` ਟਰਾਂਸਫ਼ਰ ਚੁਣੌਤੀ ਅਸਫ਼ਲ, `Io(std::io::Error)` ਰਨਟਾਈਮ ਜਾਂ ਡਿਵਾਈਸ ਦਾ ਓ.ਐਸ.ਜ਼ੀ. ਗਲਤੀ ਟਰਾਂਸਫ਼ਰ।

### `Result`

`Result<T>` `std::result::Result<T, Error>` ਦਾ ਆਲੀਅਸ ਹੈ, `serve_local`, `run_pinned` ਅਤੇ `run_pinned_with_stop` ਇਸ ਦੀ ਵਰਤੋਂ ਕਰਦੇ ਹਨ।

## ਚੁਣਯੋਗ ਖਾਸੀਅਤਾਂ

- `mux` (ਮੂਲ ਢੰਗ): `itun_mux` ਨੂੰ `itun::mux` ਵਜੋਂ ਦੁਬਾਰਾ-ਨਿਰਧਾਰਤ ਕਰਦਾ ਹੈ, ਇੱਕ ਨਿੱਕੇ 'ਤੇ ਕਈ ਧੁਰਾ ਨੈੱਟਵਰਕ ਸੰਭਾਲਦਾ ਹੈ।
- `mock`: `itun_mock` ਨੂੰ `itun::mock` ਵਜੋਂ ਦੁਬਾਰਾ-ਨਿਰਧਾਰਤ ਕਰਦਾ ਹੈ, ਬਿਨਾਂ ਪ੍ਰਾਈਵੀਲੇਜ਼ ਟੈਸਟ ਡਿਵਾਈਸ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। `MockTunPair` ਸਿਰਫ਼ ਇੱਥੋਂ ਆਧਿਨ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ।
- `hot`: `elev` ਨੂੰ ਜਿਹਨਾਂ ਹਨ ਦੁਬਾਰਾ-ਨਿਰਧਾਰਤ ਕਰਦਾ ਹੈ; `hotup` ਨੂੰ `itun::hot` ਵਜੋਂ, `hotup::abi` ਨੂੰ `itun::abi` ਵਜੋਂ ਦੁਬਾਰਾ-ਨਿਰਧਾਰਤ ਕਰਦਾ ਹੈ, ਉੱਚ ਪ੍ਰਾਪਿਰਤਾ, ਸਿਸਟਮ ਸੇਵਾ, ਡਾਇਨਾਮਿਕ ਲਾਇਬਰੇਰੀ ਅਤੇ ਇਕਸੇਕਯੁਲਫਾਈਲ ਹੌਟ-ਅੱਪਡੇਟ ਲਈ।
- `full`: `mux`, `hot` ਅਤੇ `mock` ਇੱਕੋ ਸਮੇਂ ਖੋਲ੍ਹਦਾ ਹੈ।

## ਪ੍ਰਗਤੀ ਅਨੁਮਾਨ ਵੇਰਵਾ

${ ./bench/detail.md }

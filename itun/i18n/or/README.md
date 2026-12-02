# itun

[hio](https://atomgit.com/net3/hio) ଉପରେ ଆଧାରିତ ବହୁ-ପ୍ଲାଟଫର୍ମ IPv6 ଭାର୍ତ୍ତିକ ନେଟୱର୍କ କାର୍ଡ ଫାସାଡ୍ ଲାଇବ୍ରେରୀ।

ବ୍ୟବସାୟ ଧାରାବାହିକ କୋଡ୍‌କୁ Linux, macOS ଓ Windows ର କର୍ନେଲ୍ ଅନ୍ତରଫସ ପାର୍ଥକ୍ୟରୁ ଛଦ୍ତି ଦେଇଥାଏ; କୋର୍-ବନ୍ଧ ପ୍ରାପ୍ତି/ପ୍ରସ୍ତାବନ ଚକ୍ର, ଏକ-କୋର୍ ପ୍ୟାକେଟ ପୁଲ, ରାନ୍ଟାଇମ୍ ଠିକଣା ଓ ରୋଉଟ୍ ନିୟନ୍ତ୍ରଣ, ଏବଂ ଏକ ଭାର୍ତ୍ତିକ ନେଟୱର୍କ କାର୍ଡରେ ଅନେକ ଭାର୍ତ୍ତିକ ନେଟୱର୍କ ଧରିବାର କ୍ଷମତା ପ୍ରଦାନ କରେ।

ନେଟୱର୍କ, ଟ୍ୟୁନେଲ୍ ଓ ଟ୍ରାନ୍ସପୋର୍ଟ ପ୍ରୋଟୋକୋଲ୍ ଅବକଳନ ପାଇଁ କେବଳ ଏହି crate ଉପରେ ନିର୍ଭର କରାଯାଇପାରିବ; ପ୍ଲାଟଫର୍ମ ବ୍ୟାକେଣ୍ଡ୍ ସିଧାସଳଖ ଚୟନ କରିବାକୁ ପଡ଼େ ନାହିଁ।

## ପ୍ରଦର୍ଶନ ମୂଲ୍ୟାଙ୍କନ

${ ./bench.md }

## ମଡ୍ୟୁଲ୍ ଗଠନ

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 ଡିଭାଇସ୍ ନିୟନ୍ତ୍ରଣ, ଡାଇନାମିକ ଠିକଣା/ରୋଉଟ୍ ପରିବର୍ତ୍ତନ, `TunQueue` ଓ `Vnet` ଏସିଙ୍କ୍ରୋନସ୍ ସମ୍ପନ୍ଧିକତା।
- [itun_pkt](https://crates.io/crates/itun_pkt): ଶୂନ-ଶୂନ୍ୟ ଏକ-କୋର୍ `PktPool` (ମୂଳ ୧୨୮ ବାଇଟ୍ ମୁଣ୍ଡ ଅଭିନିର୍ଦ୍ଧାରଣ ଓ ୩୨ ବାଇଟ୍ ପଛ ଅଭିନିର୍ଦ୍ଧାରଣ), IPv6 ବିଶ୍ଳେଷଣ ଓ ଛାଣନ, RFC 1071 ଚେକସମ୍ ଓ GRO/GSO ଇଞ୍ଜିନ୍।
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` ପ୍ରତି-କୋର୍ ସ୍ୱାଧୀନ କୁ, `IFF_VNET_HDR` TCP/UDP GSO/GRO ଅଫ୍ଲୋଡ୍, `AF_NETLINK` ନିୟନ୍ତ୍ରଣ ଓ `IFA_F_NODAD`।
- [itun_mac](https://crates.io/crates/itun_mac): `utun` ସହିତ `recvmsg_x` / `sendmsg_x` ଦଳ-ଭେକ୍ଟରାଇଜ୍ଡ ପ୍ରାପ୍ତି/ପ୍ରସ୍ତାବନ ଓ BSD `ioctl` / `PF_ROUTE`।
- [itun_win](https://crates.io/crates/itun_win): Wintun ସାହାଯ୍ୟକାରୀ ମେମୋରୀ ରିଙ୍ଗ ମାଧ୍ୟମରେ IOCP ରେ ପ୍ୟାକେଟ ଅପେକ୍ଷା, IP Helper ରେ `DadTransmits = 0` ସଂକଳ୍ପନ।
- [itun_mock](https://crates.io/crates/itun_mock): ଅବିଶେଷ-ଅଧିକାର ନିର୍ଦ୍ଦିଷ୍ଟ ଦ୍ୱି-ଦିଗ ମକ୍ ନେଟୱର୍କ କାର୍ଡ।
- [itun_mux](https://crates.io/crates/itun_mux): ପ୍ରେଫିକ୍ସ ଅତିସାଧାରଣ ପ୍ରମାଣୀକରଣ ତାଲିକା, ନୂନତମ ନିୟନ୍ତ୍ରଣ ଅନ୍ତର ଓ ଏକ-କୋର୍ ଫ୍ଲୋ କାଶ୍ ଅଂଶୀବଡ଼ (ମୂଳ ଭାବରେ `mux` ବିଶେଷତା ସହିତ ସକ୍ରିୟ)।
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): ବହୁ-ପ୍ଲାଟଫର୍ମ ଅଧିକାର-ବୱଢ଼ା ଓ ପ୍ରଣାଳୀ ସେବା, ଡାଇନାମିକ ଲାଇବ୍ରେରୀ ଓ ଡ୍ୟାଗୁନୀୟ ଫାଇଲ୍ ହଟ-ଅପଗ୍ରେଡ୍ ନିର୍ଦ୍ଦେଶନ ଓ ପୁରୁଣା ସଂସ୍କରଣର ଏସିଙ୍କ୍ରୋନସ୍ ପୁନରବୃତ୍ତି (`hot` ବିଶେଷତା ସହିତ ସକ୍ରିୟ)।

ପ୍ଲାଟଫର୍ମ ବ୍ୟାକେଣ୍ଡ୍ ସଂକଳନ-କାଳୀନ ଅଳ୍ପବେଳ୍ `PlatCtl`, `PlatQueue`, `open_plat` ଦ୍ୱାରା ଚୟନ କରାଯାଏ; ପ୍ୟାକେଟ ପଥ ଓ ନିୟନ୍ତ୍ରଣ ପଥ—ଦୁଟିରେ `dyn` ବିତରଣ ନାହିଁ।

## hio ସହିତ ସମ୍ପର୍କ

ରାନ୍ଟାଇମ୍, ଚାନେଲ୍ ଓ ସିଗ୍ନାଲ୍ ପ୍ରସ୍ତାବନ [hio](https://atomgit.com/net3/hio) ରେ ଏକୀକୃତ; ପ୍ୟାକେଟ ବ୍ଲକ୍ ବଣ୍ଟନ [hio_buf](https://crates.io/crates/hio_buf) ରେ ଏକୀକୃତ।

ଏହି crate hio ର `chan` ଓ `signal` ବିଶେଷତା ସକ୍ରିୟ କରେ:

- `CtlHandle` `hio::chan` ର ଲକ୍-ମୁକ୍ତ MPMC ଚାନେଲ୍ ଓ ଏକ-ମାରା ଉତ୍ତର ଏକକ ବ୍ୟବହାର କରି କୌଣସି କୋର୍ଠାରୁ ଡିଭାଇସ୍ କୋର୍ ପର୍ଯ୍ୟନ୍ତ ନିୟନ୍ତ୍ରଣ ଅଦ୍ୱିତି ପହଞ୍ଚାଏ।
- `stop::ctrl_c` `hio::signal` ର ଏକ-ମାରା ବନ୍ଦ-ଅବଲୋକନ ବ୍ୟବହାର କରେ, ପ୍ରକ୍ରିୟା ସିଗ୍ନାଲ୍ ବ୍ୟାକେଣ୍ଡ୍ ସହିତ ଏକ même ଲ୍ୟାଚ୍ ଭାଗୀଦାର କରେ।

ପ୍ରତ୍ୟେକ ପ୍ଲାଟଫର୍ମ ବ୍ୟାକେଣ୍ଡ୍ ନିଜସ୍ୱ `watch` ବିଶେଷତା ସକ୍ରିୟ କରେ, `hio::watch::wait_raw_fd` ଦ୍ୱାରା TUN ବର୍ଣ୍ଣନାକାରୀ, ନିୟନ୍ତ୍ରଣ ସକେଟ୍ କିମ୍ବା Wintun ଘଟଣା ପ୍ରସ୍ତୁତ ହେବା ପର୍ଯ୍ୟନ୍ତ ଅପେକ୍ଷା କରେ, ଖାଲି ପୋଲିଂ ନାହିଁ।

ବ୍ୟବସାୟ ଧାରାବାହିକ କୋଡ୍ କେବଳ `itun` ଉପରେ ନିର୍ଭର କରେ; hio ର ପ୍ଲାଟଫର୍ମ ଡ୍ରାଇଭର ସିଧାସଳଖ ଚୟନ କିମ୍ବା ସଂକଳ୍ପନ କରିବାକୁ ପଡ଼େ ନାହିଁ।

## ଚାଲିବା ପ୍ରଣାଳୀ

`run_pinned` `&TunCfg` ଓ ଏକ "ଅଙ୍କ ସମ୍ପୃକ୍ଷେ ଭାର୍ତ୍ତିକ ନେଟୱର୍କ ତିଆରି" କ୍ଲୋଜର ଗ୍ରହଣ କରେ; `serve_local` ପୂର୍ବରୁ ଖୋଲିଥ ଥିବା କୁ, ନିୟନ୍ତ୍ରଣ ମୁଖ୍ୟତ୍ୱ, ପ୍ୟାକେଟ ପୁଲ ଓ ଏକ ଭାର୍ତ୍ତିକ ନେଟୱର୍କ ଗ୍ରହଣ କରେ।

### `serve_local`

ବର୍ତ୍ତମାନ ଥ୍ରେଡ୍ ଏକ କୁ ସ୍ୱାଧୀନ ଭାବରେ ଧରିଥାଏ; ପ୍ରାପ୍ତି ଓ ପ୍ରସ୍ତାବନ ସମାନ ଚକ୍ରରେ ମିଶ୍ରିତ, ଏକ-କୋର୍ ବର୍ତ୍ତନ, ପରୀକ୍ଷା କିମ୍ବା ଆହ୍ୱାନକାରୀ ନିଜେ ଥ୍ରେଡ୍ ପରିଚାଳନା କରୁଥିବା ପରିସ୍ଥିତି ପାଇଁ ଉପଯୋଗୀ।

ନିୟନ୍ତ୍ରଣ ଚାନେଲ୍ ସମାନ କୋର୍ରେ ସମସ୍ତତାରେ ଚାଳିତ, ତେଣୁ ସ୍ଥାନୀୟ କିମ୍ବା କ୍ରସ୍-କୋର୍ ଜମା କରାଯାଇଥିବା ନିୟନ୍ତ୍ରଣ ଅଦ୍ୱିତି ନିୟନ୍ତ୍ରଣ କୋର୍ ଉଠାଇପାରେ, ସମୟ-ଆଧାରିତ ପୋଲିଂ ଉପରେ ନିର୍ଭର ନାହିଁ।

### `run_pinned`

`queue_cnt` ଅନୁଯାୟୀ କୋର୍-ବନ୍ଧ ଚାଳନ। ପ୍ରତ୍ୟେକ କୋର୍ର ଭାର୍ତ୍ତିକ ନେଟୱର୍କ କ୍ଲୋଜର ଦ୍ୱାରା ଅଙ୍କ ସମ୍ପୃକ୍ଷେ ତିଆରି ହୁଏ; କ୍ଲୋଜର ଦୁଇଥର ଆହ୍ୱାନିତ: ଡିଭାଇସ୍ ଖୋଲିବା ପୂର୍ବରୁ କେବଳ `Vnet::spec` ପଢ଼ିଯାଏ ଯାହାକୁ ଧରିପାରିବ ନାହିଁ ଜ୍ୟାମିତି ଅସ୍ୱୀକାର୍ କରିବା ପାଇଁ, ତା'ପରେ ସେହି କୋର୍ରେ ପ୍ରକୃତ ଚାଳିତ ଉଦାହରଣ ତିଆରି ହୁଏ। ନିର୍ମାତା ଗ୍ରହଣାତ୍ମକ ସମ୍ପଦ ଦଖଲ କରିପାରିବ ନାହିଁ, କାରଣ ପ୍ରବେଶନ ଉଦାହରଣ ତୁରନ୍ତ ଛାଡ଼ିଦିଆଯାଏ.

କୁ ସଂଖ୍ୟା ଓ କୋର୍ ସଂଖ୍ୟାର ମेल:

- ବ୍ୟାକେଣ୍ଡ୍ ଦ୍ୱାରା ପ୍ରଦାନ କରାଯାଇଥିବା କୁ ସଂଖ୍ୟା କୋର୍ ସଂଖ୍ୟା ସହ ସମାନ ହେଲେ, ପ୍ରତ୍ୟେକ କୋର୍ ସ୍ୱତନ୍ତ୍ର ଭାବରେ ଏକ କୁ ଧରିଥାଏ ଓ ସିଧାସଳଖ ଡିଭାଇସ୍ ଚାଳନ କରେ।
- ବ୍ୟାକେଣ୍ଡ୍ କେବଳ ଏକ କୁ ପ୍ରଦର୍ଶନ କଲେ (`utun`, Wintun), ୦-ନମ୍ବର କୋର୍ ଡିଭାଇସ୍ ଧରିଥାଏ ଓ ଫ୍ଲୋ ହାଶ ଅନୁଯାୟୀ ବାକି କୋର୍‌କୁ ପ୍ୟାକେଟ ଫ୍ୟାନ-ଆଉଟ୍ କରେ।
- କୁ ସଂଖ୍ୟା କୋର୍ ସଂଖ୍ୟା ନୁହେଁ କି ୧ (ଅର୍ଥାତ୍ ୦, କିମ୍ବା ଅଧିକ କିନ୍ତୁ କୋର୍ ସଂଖ୍ୟା ସହ ସମାନ ନୁହେଁ) ହେଲେ ବ୍ୟାକେଣ୍ଡ୍ ଅସମର୍ଥିତ ବୋଲି ଧରିତ୍ ହୁଏ ଓ ସିଧାସଳଖ ତ୍ରୁଟି ଦିଆଯାଏ, ବାକି କୁ‌ଗୁଡ଼ିକୁ ଅନେକ କୋର୍ରେ ଅବଧି ଭାବରେ ବଣ୍ଟନ କରିବା ନୁହେଁ।

ଫ୍ୟାନ-ଆଉଟ୍ ରୋଉଟିଂ କୀ ଅକ୍ତକ୍ଷୀ ୫-ଟ୍ୟୁପଲ୍ ହାଶ; ସମାନ ସଂଯୋଗର ଦୁଇ ଦିଗ ଭିନ୍ନ କୋର୍ରେ ପଡ଼ିବ, ତେଣୁ ପ୍ରତ୍ୟେକ-ଫ୍ଲୋ ଅବସ୍ଥାକୁ ଦିଗ ଅନୁଯାୟୀ ଅଲଗା ରଖିବାକୁ ହେବ।

ଫ୍ୟାନ-ଆଉଟ୍ ଲିଙ୍କର ଚାନେଲ୍ ପୂର୍ଣ୍ଣ ହେଲେ ନେଟୱର୍କ କାର୍ଡ ପ୍ୟାକେଟ-ହରଣ ଭାବରେ ଚିହ୍ନଟ କରାଯାଏ, ନିୟନ୍ତ୍ରଣ କୋର୍ ଅବରୋଧିତ ହୁଏ ନାହିଁ। ଉପରମୁଖ୍ୟ ଉତ୍ତର ପ୍ରତି ଦଳରେ ସର୍ବାଧିକ ପ୍ରାୟ `64 - 64/(କୋର୍_ସଂଖ୍ୟା+1)` ଅବ୍ୟବହୃତ, ନିଜ କୋର୍ର ନିଜସ୍ୱ ନିର୍ଗମ ପାଇଁ ସ୍ଥାନ ରହେ.

ସିଧାସଳଖ, ଫ୍ୟାନ-ଆଉଟ୍ ମାଲିକ ଓ କାର୍ଯ୍ୟ କୋର୍ର ନିର୍ଗମ—ସବୁ ପ୍ୟାକେଟ-ପ୍ରାପ୍ତି/ନିମ୍ନମୁଖ୍ୟ ସହ ସମସ୍ତତାରେ ପୋଲ୍ ହୁଏ: `poll_tun_tx` ଦୀର୍ଘ ସମୟ `Pending` ଥିଲେ ମଧ୍ୟ ପ୍ୟାକେଟ ପାଇ ହୁଏ ଓ ବନ୍ଦ-ଅବହୋତ୍ତମା ପ୍ରତିକ୍ରିୟା କରେ; ଏହା କ୍ରେନସଲ୍-ସମର୍ଥ ହେବା ଆବଶ୍ୟକ। `Ok(0)` ପ୍ରଦାନ ପରେ, ପରବର୍ତ୍ତୀ ପ୍ରାପ୍ତି, ଉତ୍ତର କିମ୍ବା ନିମ୍ନମୁଖ୍ୟ ଘଟଣା ପର୍ଯ୍ୟନ୍ତ ପୁନର୍ବାର ପୋଲ୍ ହୁଏ ନାହିଁ।

### ଜ୍ୟାମିତିକ ପ୍ରମାଣୀକରଣ

ପ୍ରାପ୍ତି ବୁଫରର ଜ୍ୟାମିତି `TunCfg` ଦ୍ୱାରା ନିର୍ଦ୍ଧାରିତ; `Vnet::spec` କେବଳ କମ୍ ଚାହିଁପାରେ। ମୁଣ୍ଡ ଅଭିନିର୍ଦ୍ଧାରଣ, ପଛ ଅଭିନିର୍ଦ୍ଧାରଣ କିମ୍ବା MTU ସଂକଳ୍ପିତ ମୂଲ୍ୟ ଅତିକ୍ରମ କଲେ, `run_pinned` ଡିଭାଇସ୍ ଖୋଲିବା ପୂର୍ବରୁ ସେହି ନେଟୱର୍କ ଅସ୍ୱୀକାର୍ କରେ, ପ୍ରତିସ୍ଥାପନତାଠାରୁ ସଂକୀର୍ଣ୍ଣ ବ୍ଲକ୍ ଦିଏ ନାହିଁ।

`serve_local` `TunCfg` ପାଇପାରେ ନାହିଁ; ଏହି ତୁଳନା ଆହ୍ୱାନକାରୀର ଦାୟିତ୍ୱ।

### ବନ୍ଦ ହେବା ତଥା ତ୍ରୁଟି

କୌଣସି କୋର୍ ଶେଷ ହେଲେ (ତ୍ରୁଟି କିମ୍ବା stop) ବାକି କୋର୍‌ଗୁଡ଼ିକୁ ବନ୍ଦ ଘୋଷଣା କରାଯାଏ; ସିଧାସଳଖ ଓ ଫ୍ୟାନ-ଆଉଟ୍ ଆଚରଣ ସମାନ.

ସବୁ ଶେଷ ହେବା ପରେ ସର୍ବନୂନ ଅଙ୍କ ବିଶିଷ୍ଟ ବିଫଳ କୋର୍ର ତ୍ରୁଟି ପ୍ରଦାନ କରାଯାଏ, ସମୟରେ ପ୍ରଥମ ନୁହେଁ; `Closed` କେବଳ ପରସ୍ଥାପକ ଭାବରେ, ପ୍ରକୃତ ତ୍ରୁଟି ଥିଲେ ପ୍ରକୃତ ତ୍ରୁଟି ପ୍ରଦାନ କରାଯାଏ।

`run_pinned` ନିଜେ ବନ୍ଦ-ଅବହୋତ୍ତମା ପାରାମିଟର ନାହିଁ; stop ଉତ୍ସ କେବେବି ପୂର୍ଣ୍ଣ ହୁଏ ନାହିଁ, ତେଣୁ କେବଳ ତ୍ରୁଟିରେ ଶେଷ ହୁଏ। ଶୁଦ୍ଧ ବନ୍ଦ ଆବଶ୍ୟକ ହେଲେ `run_pinned_with_stop` ବ୍ୟବହାର କରନ୍ତୁ; ଶେଷ ହେବା ପରେ ପ୍ରତ୍ୟେକ କୋର୍ ସାଧାରଣ `on_detach` ଦେଇ ଯାଏ ଓ `Ok(())` ପ୍ରଦାନ କରେ।

## ସୁନ୍ଦର ବନ୍ଦ ହେବା

`run_pinned_with_stop` ଏକ ବନ୍ଦ-ଫ୍ୟାକ୍ଟରୀ ଗ୍ରହଣ କରେ। ଫ୍ୟାକ୍ଟରୀ ପ୍ରତି-କୋର୍ ଥିକିଆରି ଆହ୍ୱାନିତ; କିନ୍ତୁ **କୌଣସି ଗୋଟିଏ** future ପୂର୍ଣ୍ଣ ହେଲେ, ରନର୍ ବାକି କୋର୍‌ଗୁଡ଼ିକୁ ବନ୍ଦ ଘଟଣା ଘୋଷଣା କରେ; `Notify::notify_one` ର ସଂରକ୍ଷିତ ଅନୁମତି "ଆଗରୁ ପୋଲ୍ ହୁଏ ନାହିଁ" ଝିଙ୍କାକୁ ପୂର୍ଣ୍ଣ କରିଥାଏ, ଯେତେବେଳେ ଅପେକ୍ଷାକାରୀ ନାହିଁ `notify_waiters` ଘଟଣା ଛାଡ଼ିଦିଏ.

`itun::stop::ctrl_c` ପ୍ରଥମ Ctrl+C ରେ ପୂର୍ଣ୍ଣ ହୁଏ, Unix ରେ ସମସ୍ତତାରେ `SIGTERM` ପ୍ରତିକ୍ରିୟା କରେ। hio ରାନ୍ଟାଇମ୍ ଭିତରେ ପ୍ରଥମ ପୋଲ୍ ପର୍ଯ୍ୟନ୍ତ ସକ୍ରିୟ ହେବା ଆବଶ୍ୟକ; ସିଗ୍ନାଲ୍ ସକ୍ରିୟ କରିପାରିବ ନାହିଁ ବ୍ୟାକେଣ୍ଡ୍ future କୁ ସ୍ଥାୟୀ ଅବସ୍ଥାରେ ରଖିବ, ଡିଭାଇସ୍ ଚାଲୁ ରଖିବ, ଚିହ୍ନାଟନ ଶୂନ୍ୟ ଅବହୋତ୍ତମାକୁ ନିହଁ ବନ୍ଦ-ଅବହୋତ୍ତମାରେ ପରିଣତ ନକରି.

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
  // ଫ୍ୟାକ୍ଟରୀ ପ୍ରତି-କୋର୍ ଥିକିଆରି ଆହ୍ୱାନିତ; କୌଣସି future ପୂର୍ଣ୍ଣ ହେଲେ ସମସ୍ତ କୋର୍ ବନ୍ଦ.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

ନିୟନ୍ତ୍ରଣ ମୁଖ୍ୟତ୍ୱ କେବଳ ନିୟନ୍ତ୍ରଣ ହ୍ୟାଣ୍ଡଲ୍ ଧରିଥିବା କୋର୍ରେ ଥାଏ। ସେହି କୋର୍ ବାକି କୋର୍‌ଗୁଡ଼ିକର `on_detach` ଶେଷ ନ ହେବା ପର୍ଯ୍ୟନ୍ତ ଅଦ୍ୱିତି ପ୍ରସ୍ତାବନ କରେ; ପୋର୍ଟ-ବନ୍ଦ ଅପେକ୍ଷାରେ ୫ ସେକେଣ୍ଡ୍ ସୀମା ଅଛି, ତେଣୁ ପ୍ରତ୍ୟେକ କୋର୍ detach ରେ ଠିକଣା ଓ ରୋଉଟ୍ ସଫା କରିପାରେ। କିନ୍ତୁ ଆହ୍ୱାନ ପ୍ରଦାନ ପ୍ରତ୍ୟେକ କୋର୍ର future ଶେଷ ହେବାର ଉପରେ ନିର୍ଭର କରେ; ନେଟୱର୍କ ନିଜେ କେବେବି ପ୍ରଦାନ ନକଲେ ଜବରଦସ୍ତ କ୍ରେନସଲ୍ ହୁଏ ନାହିଁ.

`serve_local` ମଧ୍ୟ `stop` future ଗ୍ରହଣ କରେ। ସମ୍ପୂର୍ଣ୍ଣ ସ୍ଥାନୀୟ ମକ୍ ବନ୍ଦ ଉଦାହରଣ ପାଇଁ `examples/ctrl_c.rs` ଦେଖନ୍ତୁ.

ରେଣ୍ଡର ଚକ୍ରରେ future ଅପେକ୍ଷା ନକରି ପୋଲ୍ କରିବା ଆବଶ୍ୟକ ହେଲେ [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) ର `CtrlC` ଲ୍ୟାଚ୍ ବ୍ୟବହାର କରନ୍ତୁ:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio ରାନ୍ଟାଇମ୍ ଭିତରେ Ctrl+C ଓ Unix SIGTERM ସକ୍ରିୟ କରନ୍ତୁ.
  if !sig.watch_shutdown() {
    // ବର୍ତ୍ତମାନ ଥ୍ରେଡ୍ hio ରାନ୍ଟାଇମ୍ ଭିତରେ ନାହିଁ, ସିଗ୍ନାଲ୍ ସକ୍ରିୟ ନୁହେଁ।
    return;
  }
  loop {
    // ଏକ ଫ୍ରେମ୍ ରେଣ୍ଡର; ପ୍ରତି-ଫ୍ରେମ୍ ଥିକିଆରି ଆବେଗ ପଢ଼ା, future ତିଆରି ହୁଏ ନାହିଁ.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ଓ `hio_ctrl_c` ସମାନ ସିଗ୍ନାଲ୍ ବ୍ୟାକେଣ୍ଡ୍ ଭାଗୀଦାର କରନ୍ତି। `watch` / `watch_shutdown` ନ କଲେ ଲ୍ୟାଚ୍ ଧରିବା ନିଜେ ପ୍ରକ୍ରିୟା ପ୍ରକ୍ରିୟାକର୍ତ୍ତା ସ୍ଥାପନ କରେ ନାହିଁ, ଗ୍ଲୋବାଲ୍ ପାର୍ଶ୍ୱ-ପ୍ରଭାବ ସୃଷ୍ଟି କରେ ନାହିଁ.

## ଡାଇନାମିକ ନିୟନ୍ତ୍ରଣ

ପ୍ରତ୍ୟେକ ପ୍ରବେଶ-ସଂକ୍ରମଣକ ପୂର୍ବରୁ କ୍ଲୋନାବଲ୍ `CtlHandle` ଭାର୍ତ୍ତିକ ନେଟୱର୍କକୁ ଦିଏ। ନିମ୍ନସ୍ଥାପିତ କାର୍ଯ୍ୟ ଡିଭାଇସ୍ ଚାଳନାକାଳରେ ଭାର୍ତ୍ତିକ IPv6 ଠିକଣା ଓ ରୋଉଟ୍ ଯୋଡ଼ିବା/ମୁছুଡ଼ା, କିମ୍ବା MTU ସଂସ୍କରଣ କରିପାରେ.

ହ୍ୟାଣ୍ଡଲ୍ ଏକ ଅଦ୍ୱିତି ଜମା କରେ ଓ ନିୟନ୍ତ୍ରଣ କୋର୍ ପ୍ରୟୋଗ ପର୍ଯ୍ୟନ୍ତ ଅପେକ୍ଷା କରେ: ସମ୍ପୂର୍ଣ୍ଣ ପ୍ରକ୍ରିୟାରେ ଲକ୍ ନାହିଁ, ଅଦ୍ୱିତି ନିଜେ କୋଚ୍ ନକରି ମୋଭ୍ ହୁଏ, କୁ କେବଳ ବୃଦ୍ଧି ସମୟରେ ବଣ୍ଟିତ.

- ଶେଷ ହୋଇଯାଇଥିବା ଚାଳନା ପାଇଁ ତିଆରି ହ୍ୟାଣ୍ଡଲ୍ ତୁରନ୍ତ `Closed` ପ୍ରଦାନ କରେ.
- କୌଣସି ରନର୍ ନିୟନ୍ତ୍ରଣ ସେବା ଧରି ନଥିବା ସମୟରେ ତିଆରି ହ୍ୟାଣ୍ଡଲ୍ ପରବର୍ତ୍ତୀ ଚାଳନା ପର୍ଯ୍ୟନ୍ତ ଅପେକ୍ଷା କରେ, କାରଣ ସେତେବେଳେ ହିଁ ନିୟନ୍ତ୍ରଣ କୋର୍ ଥାଏ ଓ ଅଦ୍ୱିତି ପ୍ରସ୍ତାବନ କରେ.
- ନିୟନ୍ତ୍ରଣ ସେବା ଚାଳନା ଶେଷରେ ବର୍ତ୍ତମାନ ଯୁଗ ବନ୍ଦ କରି ନୂତନ ଖାଲି ଯୁଗ ଖୋଲିଦିଏ, ତେଣୁ ପ୍ରତିଯୋଗିତାରେ ବିଳମ୍ବିତ ଜମା ମଧ୍ୟ `Closed` ପାଏ, କେବେବି ଉତ୍ତର ନଦେବା ନୁହେଁ.

## ବ୍ୟବହାର ଦର୍ଶାଣ

### ସ୍ୱ-ନିର୍ଦ୍ଦିଷ୍ଟ ଭାର୍ତ୍ତିକ ନେଟୱର୍କ ଓ ଡାଇନାମିକ ନିୟନ୍ତ୍ରଣ

`Vnet` କିମ୍ୱାନୀକରଣ କରାଯାଇ କର୍ନେଲ୍ଠାରୁ ଆସାଉଥିବା IPv6 ପ୍ୟାକେଟ ପ୍ରସ୍ତାବନ କରନ୍ତୁ, ଓ `CtlSink` ମାଧ୍ୟମରେ ରାନ୍ଟାଇମ୍‌ରେ ଠିକଣା, ରୋଉଟ୍ ଯୋଡ଼ିବା/ମୁছুଡ଼ା କିମ୍ବା MTU ସଂସ୍କରଣ କରନ୍ତୁ:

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
    // ମାଉଣ୍ଟ୍ ସମୟରେ ପ୍ରାରମ୍ଭିକ ଭାର୍ତ୍ତିକ IPv6 ଠିକଣା ଲେଖନ୍ତୁ.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // ଅଭିନିର୍ଦ୍ଧିତ ପଛରେ ସ୍ଥାନରେ ଏନ୍କାପ୍ସୁଲେସନ୍ ଚିହ୍ନ ଯୋଡ଼ନ୍ତୁ, ପ୍ଲେଡ୍ ଡାଟା ସ୍ଥାନାନ୍ତର ଆବଶ୍ୟକ ନୁହେଁ.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // ପ୍ରଥମ ପ୍ୟାକେଟରେ ଥିକିଆରି ଠିକଣା, ରୋଉଟ୍ ଯୋଡ଼ନ୍ତୁ ଓ MTU ସଂସ୍କରଣ କରନ୍ତୁ, ପରବର୍ତ୍ତୀ ଦଳରେ ପ୍ରଣାଳୀ ଆହ୍ୱାନ ପୁନରାବୃତ୍ତି ହୁଏ ନାହିଁ.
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

ସମ୍ପୂର୍ଣ୍ଣ ଚାଲୁ ଉଦାହରଣ ପାଇଁ `examples/echo_mock.rs` ଦେଖନ୍ତୁ.

### ସ୍ଥାନୀୟ ଚାଳନା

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

`MockTunPair` `itun::mock` ରେ ଅଛି, crate ମୂଳରୁ ପୁନରାବୃତ୍ତି-ପ୍ରଦାନ ନୁହେଁ; `CtlServer`, `serve_local`, `run_pinned_with_stop` ସିଧାସଳଖ `itun` ମୂଳରୁ ଆମଦାନୀ.

### ଏକ ନେଟୱର୍କ କାର୍ଡରେ ଅନେକ ଭାର୍ତ୍ତିକ ନେଟୱର୍କ ଅଂଶୀବଡ଼

ମୂଳ-ସକ୍ରିୟ `mux` ମଡ୍ୟୁଲ୍ `ClaimTable` ବ୍ୟବହାର କରି ପ୍ରେଫିକ୍ସ ଅତିସାଧାରଣ ପ୍ରମାଣୀକରଣ କରେ ଓ ନୂନତମ ନିୟନ୍ତ୍ରଣ ଅନ୍ତର ପ୍ରଦାନ କରେ, `MuxRouter` ମାଧ୍ୟମରେ ଫ୍ଲୋ କାଶ୍ ଅନୁଯାୟୀ ଅନୁକୂଳ ଭାର୍ତ୍ତିକ ନେଟୱର୍କକୁ ବଣ୍ଟନ କରେ:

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
  // ତୃତୀୟ ପାରାମିଟର ଡିଭାଇସ୍ ନିଜର MTU: ସର୍ବଶେଷ MTU ଘୋଷଣାକାରୀ ନେଟୱର୍କ ଛାଡ଼ିବା ସମୟରେ ଏହା ଦ୍ୱାରା ପୂର୍ବ ଅବସ୍ଥାକୁ ଫେରାଯାଏ.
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

ସମ୍ପୂର୍ଣ୍ଣ ଉଦାହରଣ ପାଇଁ `examples/mux_demo.rs` ଦେଖନ୍ତୁ.

## ଅନ୍ତରଫସ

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

ବର୍ତ୍ତମାନ କୋର୍ରେ ଏକ କୁ ଓ ଏକ ଭାର୍ତ୍ତିକ ନେଟୱର୍କ ଚାଳନ। ପ୍ରଥମେ `Vnet::spec` ପୁଲ ବ୍ଲକ୍ ଧରିପାରିବ ନାହିଁ ତା ଦାଖଲ କରାଯାଏ, ତା'ପରେ ନେଟୱର୍କ ମାଉଣ୍ଟ୍, ପ୍ରାପ୍ତି/ପ୍ରସ୍ତାବନ ମିଶ୍ରଣ, ବନ୍ଦ କିମ୍ବା ତ୍ରୁଟି ପରେ `on_detach` ଚାଳନ। ଚକ୍ର-ବିଫଳନ ପ୍ରଥମେ ପ୍ରକାଶ; ନଚେତ ଅନ-ମାଉଣ୍ଟ ବିଫଳନ ପ୍ରକାଶ.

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

`queue_cnt` ଅନୁଯାୟୀ କୋର୍-ବନ୍ଧ ଚାଳନ, ପ୍ରତି-କୋର୍ ଏକ ଭାର୍ତ୍ତିକ ନେଟୱର୍କ। `Placement` CPU ଚୟନ କରେ, ମୂଳ ଭାବରେ ପଦାର୍ଥୀକ ପ୍ରଦର୍ଶନ କୋର୍ ପ୍ରାଧାନ୍ୟ। ବନ୍ଦ-ଉତ୍ସ ନଥିଲେ କେବଳ ଡିଭାଇସ୍ ତ୍ରୁଟି କିମ୍ବା ଫ୍ୟାନ-ଆଉଟ୍ କାର୍ଯ୍ୟ କୋର୍ ଶେଷ ହେଲେ ପ୍ରଦାନ ହୁଏ.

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

`run_pinned` ସହ ସମାନ, କିନ୍ତୁ ପ୍ରତି-କୋର୍ ଏକ ବନ୍ଦ-ଅବହୋତ୍ତମା future ପାଏ; କୌଣସି ପୂର୍ଣ୍ଣ ହେଲେ ବନ୍ଦ ଘୋଷଣା, ଓ `Ok(())` ଠାରୁ ଶେଷ। କୋର୍ ସଂଖ୍ୟା, ଟୋପୋଲୋଜି ଓ ଜ୍ୟାମିତି—ସବୁ ଡିଭାଇସ୍ ଖୋଲିବା ପୂର୍ବରୁ ଯାଞ୍ଚ.

### `CtlServer::new`

ପୂର୍ବରୁ ଖୋଲିଥ ଥିବା ସିଙ୍କ୍ରୋନସ୍ ଡିଭାଇସ୍ ନିୟନ୍ତ୍ରଣ ହ୍ୟାଣ୍ଡଲ୍ ପ୍ୟାକ୍। ପ୍ରତ୍ୟେକ ଡିଭାଇସ୍ କୋର୍ରେ କେବଳ ଏକ ସେବା ଉଦାହରଣ ରହିବା ଉଚିତ୍.

### `CtlServer::handle`

ବର୍ତ୍ତମାନ ନିୟନ୍ତ୍ରଣ ଯୁଗ ପ୍ରତି ଦିଆଯାଇଥିବା `CtlHandle` ତିଆରି। ଚାଳନା ଶେଷ ପରେ ହ୍ୟାଣ୍ଡଲ୍ ଅଦ୍ୱିତି ଜମା କଲେ `Closed` ପ୍ରଦାନ; ଚାଳନା ଆରମ୍ଭ ପୂର୍ବରୁ ତିଆରି ହ୍ୟାଣ୍ଡଲ୍ ପରବର୍ତ୍ତୀ ଚାଳନା ପର୍ଯ୍ୟନ୍ତ ଅପେକ୍ଷା କରେ.

### `CtlServer::ctl`

ସେବା ଧରିଥିବା ସିଙ୍କ୍ରୋନସ୍ ଡିଭାଇସ୍ ହ୍ୟାଣ୍ଡଲ୍ ଭୁକ୍ତ; ଚାଳନା ପୂର୍ବରୁ ସଂକଳ୍ପନ କିମ୍ବା ଚାଳନା ପରେ ପୁନଃ-ପଢ଼ା ପାଇଁ ବ୍ୟବହାରଯୋଗ୍ୟ.

### `CtlHandle`

`CtlSink` କିମ୍ୱାନୀକରଣ, `'static + Send + Sync + Clone`। `submit` `CtlCmd` ଲକ୍-ମୁକ୍ତ କୁରେ ପଠାଏ ଓ ନିୟନ୍ତ୍ରଣ କୋର୍ ପ୍ରୟୋଗ ପରେ ପୂର୍ଣ୍ଣ; ଠିକଣା, ରୋଉଟ୍ ଓ MTU ର ଶୀଘ୍ର-ପଦ୍ଧତି `CtlSink` ପ୍ରଦାନ କରେ.

### `stop::ctrl_c`

ପ୍ରଥମ Ctrl+C ର ଅପେକ୍ଷା, Unix ରେ ସମସ୍ତତାରେ `SIGTERM` ଅପେକ୍ଷା। `run_pinned_with_stop` ର ଫ୍ୟାକ୍ଟରୀ କିମ୍ବା `serve_local` ର stop future ଭାବରେ ବ୍ୟବହୃତ। ବ୍ୟବହାରଯୋଗ୍ୟ ସିଗ୍ନାଲ୍ ବ୍ୟାକେଣ୍ଡ୍ ନଥିଲେ ସ୍ଥାୟୀ ଅବସ୍ଥାରେ ରହେ.

### `open_plat`

ଲକ୍ଷ୍ୟ ପ୍ଲାଟଫର୍ମ ଅନୁଯାୟୀ ଡିଭାଇସ୍ ଖୋଲି `(PlatCtl, Vec<PlatQueue>)` ପ୍ରଦାନ କରେ। Linux ଅନ୍ତରଫସ ଉଠାଇବ; macOS ପ୍ରଥମେ କୁ ଖୋଲି ତା'ପରେ ନାମ ଦ୍ୱାରା ନିୟନ୍ତ୍ରଣ ମୁଖ୍ୟତ୍ୱ ସ୍ଥାପନ କରେ; Windows Wintun ଅଡାପ୍ଟର ଓ ସେସନ୍ ଖୋଲିବ କିମ୍ବା ତିଆରି କରିବ.

### `PlatCtl` / `PlatQueue`

ସଂକଳନ-କାଳୀନ ଚୟିତ ପ୍ଲାଟଫର୍ମ ନିୟନ୍ତ୍ରଣ ହ୍ୟାଣ୍ଡଲ୍ ଓ କୁ ପ୍ରକାର: Linux ପାଇଁ `LinuxTunCtl` / `LinuxTunQueue`, macOS ପାଇଁ `MacTunCtl` / `MacTunQueue`, Windows ପାଇଁ `WinTunCtl` / `WinTunQueue`। ଦୁଟି ସମ୍ବନ୍ଧିତ ଭାବରେ `TunCtl` ଓ `TunQueue<Batch = PktBatch>` କିମ୍ୱାନୀକରଣ କରେ.

### `Error`

ଫାସାଡ୍-ସ୍ତର ତ୍ରୁଟି: `Tun(TunError)` ସମ୍ପନ୍ଧିକତା-ବିଫଳନ ପ୍ରତିଦାନ, `Io(std::io::Error)` ରାନ୍ଟାଇମ୍ କିମ୍ବା ଡିଭାଇସ୍ ଅପରେଟିଂ-ସିଷ୍ଟମ୍ ବିଫଳନ ପ୍ରତିଦାନ.

### `Result`

`Result<T>` ହେଉଛି `std::result::Result<T, Error>` ର ଅଳ୍ପବେଳ୍, `serve_local`, `run_pinned` ଓ `run_pinned_with_stop` ଏହା ବ୍ୟବହାର କରେ.

## ବିକଳ୍ପ ବିଶେଷତା

- `mux` (ମୂଳ): `itun_mux` କୁ `itun::mux` ଭାବରେ ପୁନରାବୃତ୍ତି-ପ୍ରଦାନ, ଏକ ନେଟୱର୍କ କାର୍ଡରେ ଅନେକ ଭାର୍ତ୍ତିକ ନେଟୱର୍କ ଧରିବାର ସୁବିଧା.
- `mock`: `itun_mock` କୁ `itun::mock` ଭାବରେ ପୁନରାବୃତ୍ତି-ପ୍ରଦାନ, ଅବିଶେଷ-ଅଧିକାର ପରୀକ୍ଷା ଡିଭାଇସ୍ ପ୍ରଦାନ। `MockTunPair` କେବଳ ଏଠାରୁ ଆମଦାନୀ.
- `hot`: `elev` ଅସ୍ପର୍ଶିତ ଭାବରେ ପୁନରାବୃତ୍ତି-ପ୍ରଦାନ; `hotup` କୁ `itun::hot` ଭାବରେ, `hotup::abi` କୁ `itun::abi` ଭାବରେ ପୁନରାବୃତ୍ତି-ପ୍ରଦାନ, ଅଧିକାର-ବୱଢ଼ା, ପ୍ରଣାଳୀ ସେବା, ଡାଇନାମିକ ଲାଇବ୍ରେରୀ ଓ ଡ୍ୟାଗୁନୀୟ ଫାଇଲ୍ ହଟ-ଅପଗ୍ରେଡ୍ ପାଇଁ.
- `full`: `mux`, `hot` ଓ `mock` ଏକ ସମୟରେ ସକ୍ରିୟ.

## ପ୍ରଦର୍ଶନ ମୂଲ୍ୟାଙ୍କନ ବିବରଣୀ

${ ./bench/detail.md }

נתונים גולמיים: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), דוח JSON לכל מארח, כולל את כל הסצנות והחתימות הדטרמיסטיות.

### interface רשת פיזיים

איסוף בצמדים על אותו מארח באותו תדר; הערכים המוחלטים במארח משותף משתנים עם עומס חיצוני.

יחידות: P50/P99 ב-ns, throughput ב-Gbps.

#### macOS

| מארח | ממש | P50 | P99 | throughput |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |


// Renders per-crate bench overview and detail fragments from collected host
// reports. Every crate owns two fragments: `i18n/zh/bench.md` keeps the
// summary, chart and geometric-mean table, and `i18n/zh/bench/detail.md`
// keeps the platform-grouped tables that belong at the end of its README.

import { mkdir, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'

import {
  geomean,
  svgImgLi,
  svgUrlExtract,
  tableMd,
  textReadQuiet
} from '@i18n.site/rs.action/util/benchMd.js'

const MARGIN = 48,
  ROW_H = 34,
  SVG_W = 760,
  VALUE_W = 90,
  INK = '#111827',
  ITUN_COLOR = '#2563eb',
  RIVAL_COLOR = '#d97706',
  FONT = "font-family='ui-sans-serif,system-ui,sans-serif' font-size='12'",
  TITLE_FONT =
    "font-family='ui-sans-serif,system-ui,sans-serif' font-size='15' font-weight='600'",
  // Cells stay plain numbers, so no thousands separators anywhere.
  FMT1 = new Intl.NumberFormat('en', {
    maximumFractionDigits: 1,
    useGrouping: false
  }),
  FMT2 = new Intl.NumberFormat('en', {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
    useGrouping: false
  }),
  SCENE_REAL = 'real_tun',
  SCENE_SERVE = 'serve_local',
  SCENE_PARSE = 'ipv6_parse',
  SCENE_CSUM_TCP = 'l4_csum_tcp',
  SCENE_CSUM_UDP = 'l4_csum_udp',
  SCENE_GRO_TCP = 'gro_tcp',
  SCENE_GRO_UDP = 'gro_udp',
  SCENE_GSO_TCP = 'gso_tcp',
  SCENE_GSO_UDP = 'gso_udp',
  SCENE_MUX_HIT = 'mux_cache_hit',
  SCENE_MUX_MISS = 'mux_lpm_miss',
  // Scene names stay verbatim: caches and fingerprints key on them.
  PKT_SCENE_LI = [
    SCENE_PARSE,
    SCENE_CSUM_TCP,
    SCENE_CSUM_UDP,
    SCENE_GRO_TCP,
    SCENE_GRO_UDP,
    SCENE_GSO_TCP,
    SCENE_GSO_UDP
  ],
  MUX_SCENE_LI = [SCENE_MUX_HIT, SCENE_MUX_MISS],
  OS_ORDER = ['linux', 'macos', 'windows'],
  OS_LABEL = { linux: 'Linux', macos: 'macOS', windows: 'Windows' },
  // Column definitions shared by overview and detail. A column may cover
  // several scenes, in which case its value is their geometric mean.
  PARSE_COL = { head: '解析', scene_li: [SCENE_PARSE] },
  CSUM_COL = { head: '校验和', scene_li: [SCENE_CSUM_TCP, SCENE_CSUM_UDP] },
  GRO_COL = { head: '接收聚合', scene_li: [SCENE_GRO_TCP, SCENE_GRO_UDP] },
  GSO_COL = { head: '发送分段', scene_li: [SCENE_GSO_TCP, SCENE_GSO_UDP] },
  MUX_HIT_COL = { head: '缓存命中', scene_li: [SCENE_MUX_HIT] },
  MUX_MISS_COL = { head: '前缀未命中', scene_li: [SCENE_MUX_MISS] },
  CSUM_SPLIT_LI = [
    { head: 'TCP 校验', scene_li: [SCENE_CSUM_TCP] },
    { head: 'UDP 校验', scene_li: [SCENE_CSUM_UDP] }
  ],
  GRO_SPLIT_LI = [
    { head: 'GRO TCP', scene_li: [SCENE_GRO_TCP] },
    { head: 'GRO UDP', scene_li: [SCENE_GRO_UDP] }
  ],
  GSO_SPLIT_LI = [
    { head: 'GSO TCP', scene_li: [SCENE_GSO_TCP] },
    { head: 'GSO UDP', scene_li: [SCENE_GSO_UDP] }
  ],
  PKT_DETAIL_CAT_LI = [[PARSE_COL], CSUM_SPLIT_LI, GRO_SPLIT_LI, GSO_SPLIT_LI],
  MUX_DETAIL_CAT_LI = [[MUX_HIT_COL, MUX_MISS_COL]],
  PKT_CAT_NOTE = '表格依次为解析、校验和、接收聚合与发送分段。',
  DATA_LINK = 'https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data',
  ALT_SERVE = '各主机端到端回环吞吐对比',
  ALT_REAL = '各主机真实网卡吞吐对比（itun 与 tun-rs）',
  // The previous detail chart was uploaded under this alt; an offline render
  // reuses it until the grouped chart is uploaded again.
  ALT_REAL_LEGACY = '各主机真实网卡往返带宽对比',
  ALT_PKT = 'itun_pkt 各主机包处理吞吐对比',
  ALT_MUX = 'itun_mux 各主机流缓存分流吞吐对比',
  ALT_REAL_OS = {
    linux: 'Linux 真实网卡吞吐对比（itun 与 tun-rs）',
    macos: 'macOS 真实网卡吞吐对比（itun 与 tun-rs）',
    windows: 'Windows 真实网卡吞吐对比（itun 与 tun-rs）'
  }

const xmlEsc = (s) =>
    s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;'),
  cellNum = (val, fmt = FMT1) => (val > 0 ? fmt.format(val) : '-'),
  rowFind = (report, scene, imp = 'itun') =>
    report.row_li.find(
      (row) => row.scene === scene && row.imp === imp && !row.skip
    ),
  rowVal = (report, scene, imp = 'itun') =>
    rowFind(report, scene, imp)?.throughput_gbps,
  sceneGeo = (report, scene_li) => {
    const val_li = scene_li
      .map((scene) => rowVal(report, scene))
      .filter((val) => val > 0)
    return val_li.length ? geomean(val_li) : 0
  },
  colVal = (report, col) => sceneGeo(report, col.scene_li),
  hostPlatform = (report) => report.meta.os + '/' + report.meta.arch,
  platformGroup = (pair_li) =>
    new Map(
      OS_ORDER.map((os) => [
        os,
        pair_li
          .filter(([, report]) => report.meta.os === os)
          .sort(([a], [b]) => a.localeCompare(b))
      ])
    ),
  rightSpec = (from, cnt) =>
    Array.from({ length: cnt }, (_, idx) => idx + from),
  catTable = (pair_li, col_li, with_platform) => {
    const head_li = [
        '主机',
        ...(with_platform ? ['平台'] : []),
        ...col_li.map((col) => col.head)
      ],
      from = with_platform ? 2 : 1
    return tableMd(
      head_li,
      pair_li.map(([host, report]) => [
        host,
        ...(with_platform ? [hostPlatform(report)] : []),
        ...col_li.map((col) => cellNum(colVal(report, col)))
      ]),
      rightSpec(from, col_li.length)
    )
  },
  barChart = (title, unit, entry_li, color) => {
    const max = entry_li.reduce((acc, [, val]) => Math.max(acc, val), 0),
      // The value label sits right of the bar, so the plot leaves room for it.
      plot_w = SVG_W - MARGIN * 2 - VALUE_W,
      h = MARGIN + ROW_H * entry_li.length + 18,
      [body] = entry_li.reduce(
        ([acc, y], [label, val]) => {
          const w = max > 0 ? Math.max(2, (val / max) * plot_w) : 2
          return [
            acc +
              `<text x='${MARGIN}' y='${y - 6}' fill='${INK}' ${FONT}>${xmlEsc(label)}</text>` +
              `<rect x='${MARGIN}' y='${y}' width='${w}' height='16' rx='4' fill='${color}'/>` +
              `<text x='${MARGIN + w + 8}' y='${y + 13}' fill='${INK}' ${FONT}>${FMT2.format(val)}${unit}</text>`,
            y + ROW_H
          ]
        },
        ['', MARGIN + 8]
      )
    return (
      `<svg xmlns='http://www.w3.org/2000/svg' width='${SVG_W}' height='${h}' viewBox='0 0 ${SVG_W} ${h}'>` +
      `<rect width='100%' height='100%' fill='#ffffff'/>` +
      `<text x='${MARGIN}' y='26' fill='${INK}' ${TITLE_FONT}>${xmlEsc(title)}</text>` +
      body +
      '</svg>'
    )
  },
  groupChart = (title, unit, host_li, series_li) => {
    const max = series_li.reduce(
        (acc, { val_li }) =>
          val_li.reduce((sub, val) => Math.max(sub, val), acc),
        0
      ),
      plot_w = SVG_W - MARGIN * 2 - VALUE_W,
      block_h = 58,
      body_start = 74,
      h = body_start + block_h * host_li.length + 8,
      wOf = (val) => (max > 0 ? Math.max(2, (val / max) * plot_w) : 2),
      legend = series_li
        .map(
          ({ name, color }, idx) =>
            `<rect x='${MARGIN + idx * 110}' y='40' width='12' height='12' rx='2' fill='${color}'/>` +
            `<text x='${MARGIN + idx * 110 + 16}' y='50' fill='${INK}' ${FONT}>${xmlEsc(name)}</text>`
        )
        .join(''),
      body = host_li
        .map((host, host_idx) => {
          const y = body_start + host_idx * block_h,
            bar_li = series_li
              .map(({ color, val_li }, idx) => {
                const val = val_li[host_idx],
                  w = wOf(val)
                return (
                  `<rect x='${MARGIN}' y='${y + 8 + idx * 22}' width='${w}' height='16' rx='4' fill='${color}'/>` +
                  `<text x='${MARGIN + w + 8}' y='${y + 21 + idx * 22}' fill='${INK}' ${FONT}>${FMT2.format(val)}${unit}</text>`
                )
              })
              .join('')
          return (
            `<text x='${MARGIN}' y='${y}' fill='${INK}' ${FONT}>${xmlEsc(host)}</text>` +
            bar_li
          )
        })
        .join('')
    return (
      `<svg xmlns='http://www.w3.org/2000/svg' width='${SVG_W}' height='${h}' viewBox='0 0 ${SVG_W} ${h}'>` +
      `<rect width='100%' height='100%' fill='#ffffff'/>` +
      `<text x='${MARGIN}' y='26' fill='${INK}' ${TITLE_FONT}>${xmlEsc(title)}</text>` +
      legend +
      body +
      '</svg>'
    )
  },
  // A host is compared only when both rows were measured on it. Filling a
  // missing rival with zero would turn an absent measurement into a win.
  competitorLi = (real_li) =>
    real_li.flatMap(([host, report]) => {
      const itun_row = rowFind(report, SCENE_REAL, 'itun'),
        rival_row = rowFind(report, SCENE_REAL, 'tun-rs')
      return itun_row && rival_row ? [[host, report, itun_row, rival_row]] : []
    }),
  hostGeo = (pair_li, fn) => {
    const val_li = pair_li
      .map(([, report]) => fn(report))
      .filter((val) => val > 0)
    return val_li.length ? geomean(val_li) : 0
  },
  serveGeo = (pair_li) =>
    hostGeo(pair_li, (report) => rowVal(report, SCENE_SERVE)),
  pktGeo = (report) => sceneGeo(report, PKT_SCENE_LI),
  muxGeo = (report) => sceneGeo(report, MUX_SCENE_LI),
  geoTxt = (val) => (val > 0 ? FMT2.format(val) : '-')

const xmlServe = (pair_li) => {
  const entry_li = pair_li
    .map(([host, report]) => [host, rowVal(report, SCENE_SERVE)])
    .filter(([, val]) => val > 0)
    .sort((a, b) => b[1] - a[1])
  return entry_li.length
    ? barChart(
        'itun serve_local loopback throughput across hosts',
        ' Gbps',
        entry_li,
        ITUN_COLOR
      )
    : ''
}

const realChart = (comp_li, title) =>
  comp_li.length
    ? groupChart(
        title,
        ' Gbps',
        comp_li.map(([host]) => host),
        [
          {
            name: 'itun',
            color: ITUN_COLOR,
            val_li: comp_li.map(([, , itun_row]) => itun_row.throughput_gbps)
          },
          {
            name: 'tun-rs',
            color: RIVAL_COLOR,
            val_li: comp_li.map(
              ([, , , rival_row]) => rival_row.throughput_gbps
            )
          }
        ]
      )
    : ''

const xmlReal = (real_li) =>
  realChart(
    competitorLi(real_li),
    'real TUN throughput across hosts: itun vs tun-rs'
  )

const xmlRealOs = (real_li, os) =>
  realChart(
    competitorLi(real_li).filter(([, report]) => report.meta.os === os),
    OS_LABEL[os] + ' real TUN throughput: itun vs tun-rs'
  )

const xmlPkt = (pair_li) => {
  const entry_li = pair_li
    .map(([host, report]) => [host, pktGeo(report)])
    .filter(([, val]) => val > 0)
    .sort((a, b) => b[1] - a[1])
  return entry_li.length
    ? barChart(
        'itun_pkt packet processing throughput across hosts',
        ' Gbps',
        entry_li,
        ITUN_COLOR
      )
    : ''
}

const xmlMux = (pair_li) => {
  const entry_li = pair_li
    .map(([host, report]) => [host, rowVal(report, SCENE_MUX_HIT)])
    .filter(([, val]) => val > 0)
    .sort((a, b) => b[1] - a[1])
  return entry_li.length
    ? barChart(
        'itun_mux flow cache hit throughput across hosts',
        ' Gbps',
        entry_li,
        ITUN_COLOR
      )
    : ''
}

const compTable = (comp_li, comp_geo, with_platform = true) =>
  tableMd(
    ['主机', ...(with_platform ? ['平台'] : []), 'itun', 'tun-rs', '加速比'],
    [
      ...comp_li.map(([host, report, itun_row, rival_row]) => [
        host,
        ...(with_platform ? [hostPlatform(report)] : []),
        cellNum(itun_row.throughput_gbps, FMT2),
        cellNum(rival_row.throughput_gbps, FMT2),
        FMT2.format(itun_row.throughput_gbps / rival_row.throughput_gbps)
      ]),
      ['几何平均', ...(with_platform ? ['-'] : []), '-', '-', geoTxt(comp_geo)]
    ],
    with_platform ? [2, 3, 4] : [1, 2, 3]
  )

const realOsComp = (real_li, os) =>
  competitorLi(real_li).filter(([, report]) => report.meta.os === os)

const realOsOverviewMd = (real_li, os, url) => {
  const comp_li = realOsComp(real_li, os)
  if (!comp_li.length) {
    return '本平台暂无可用的真实网卡竞品数据。\n'
  }
  const comp_geo = geomean(
    comp_li.map(
      ([, , itun_row, rival_row]) =>
        itun_row.throughput_gbps / rival_row.throughput_gbps
    )
  )
  return (
    [
      `本平台 ${comp_li.length} 台主机与 tun-rs 同机配对，几何平均加速比为 ${geoTxt(comp_geo)} 倍。`,
      '',
      ...svgImgLi(ALT_REAL_OS[os], url),
      '单位：Gbps；加速比为 itun 与 tun-rs 吞吐的比值，大于 1 表示 itun 更快。',
      '',
      compTable(comp_li, comp_geo, false)
    ].join('\n') + '\n'
  )
}

const realOsDetailMd = (real_li, os) => {
  const os_li = real_li.filter(([, report]) => report.meta.os === os)
  if (!os_li.length) {
    return '本平台暂无可用的真实网卡数据。\n'
  }
  return (
    [
      `原始数据：[itun_bench/bench/data](${DATA_LINK})，每台主机一个 JSON 报告，含全部场景与确定性指纹。`,
      ''
    ]
      .concat(realSectionMd(os_li))
      .join('\n') + '\n'
  )
}

const itunOverviewMd = (pair_li, real_li, url_serve, url_real) => {
  const serve_geo = serveGeo(pair_li),
    comp_li = competitorLi(real_li),
    comp_geo = comp_li.length
      ? geomean(
          comp_li.map(
            ([, , itun_row, rival_row]) =>
              itun_row.throughput_gbps / rival_row.throughput_gbps
          )
        )
      : 0,
    part_li = [
      `覆盖 ${pair_li.length} 台主机；端到端回环管线的几何平均吞吐为 ${geoTxt(serve_geo)} Gbps。`,
      ''
    ]
  if (comp_li.length) {
    part_li.push(
      `真实网卡上与 tun-rs 同机配对，${comp_li.length} 台主机的几何平均加速比为 ${geoTxt(comp_geo)} 倍。`,
      ''
    )
  }
  part_li.push(
    ...svgImgLi(ALT_SERVE, url_serve),
    ...svgImgLi(ALT_REAL, url_real)
  )
  if (comp_li.length) {
    part_li.push(
      '单位：Gbps；加速比为 itun 与 tun-rs 吞吐的比值，大于 1 表示 itun 更快。',
      '',
      compTable(comp_li, comp_geo)
    )
  }
  return part_li.join('\n') + '\n'
}

const pktOverviewMd = (pair_li, url) => {
  const geo_val = hostGeo(pair_li, pktGeo)
  return (
    [
      `覆盖 ${pair_li.length} 台主机；包处理场景的几何平均吞吐为 ${geoTxt(geo_val)} Gbps。`,
      '',
      ...svgImgLi(ALT_PKT, url),
      '单位：Gbps；校验和、接收聚合与发送分段各取 TCP/UDP 两项的几何平均。',
      '',
      catTable(pair_li, [PARSE_COL, CSUM_COL], true),
      '',
      catTable(pair_li, [GRO_COL, GSO_COL], true)
    ].join('\n') + '\n'
  )
}

const muxOverviewMd = (pair_li, url) => {
  const geo_val = hostGeo(pair_li, muxGeo)
  return (
    [
      `覆盖 ${pair_li.length} 台主机；流缓存命中分流的几何平均吞吐为 ${geoTxt(geo_val)} Gbps。`,
      '',
      ...svgImgLi(ALT_MUX, url),
      '单位：Gbps。',
      '',
      catTable(pair_li, [MUX_HIT_COL, MUX_MISS_COL], true)
    ].join('\n') + '\n'
  )
}

const benchOverviewMd = (pair_li, real_li, url, url_real) => {
  const pkt_geo = hostGeo(pair_li, pktGeo),
    serve_geo = serveGeo(pair_li),
    comp_li = competitorLi(real_li),
    comp_geo = comp_li.length
      ? geomean(
          comp_li.map(
            ([, , itun_row, rival_row]) =>
              itun_row.throughput_gbps / rival_row.throughput_gbps
          )
        )
      : 0,
    row_li = pair_li.map(([host, report]) => [
      host,
      hostPlatform(report),
      geoTxt(pktGeo(report)),
      geoTxt(muxGeo(report)),
      geoTxt(rowVal(report, SCENE_SERVE))
    ])
  const part_li = [
    `覆盖 ${pair_li.length} 台主机；包处理几何平均吞吐为 ${geoTxt(pkt_geo)} Gbps，端到端回环几何平均吞吐为 ${geoTxt(serve_geo)} Gbps。`,
    '',
    ...svgImgLi(ALT_SERVE, url),
    '单位：Gbps；包处理取全部包处理场景的几何平均，分流取两项场景的几何平均。',
    '',
    tableMd(['主机', '平台', '包处理', '分流', '回环'], row_li, [2, 3, 4])
  ]
  if (comp_li.length) {
    part_li.push(
      '',
      `真实网卡上与 tun-rs 同机配对，${comp_li.length} 台主机的几何平均加速比为 ${geoTxt(comp_geo)} 倍。`,
      '',
      ...svgImgLi(ALT_REAL, url_real),
      '单位：Gbps；加速比为 itun 与 tun-rs 吞吐的比值，大于 1 表示 itun 更快。',
      '',
      compTable(comp_li, comp_geo)
    )
  }
  return part_li.join('\n') + '\n'
}

const realSectionMd = (real_li) => {
  const group = platformGroup(real_li),
    part_li = [
      '### 真实网卡',
      '',
      '同机同频成对采集；共享主机上的绝对值会随外部负载浮动。',
      '',
      '单位：P50/P99 为 ns，吞吐为 Gbps。',
      ''
    ]
  for (const os of OS_ORDER) {
    const pair_li = group.get(os)
    if (!pair_li.length) continue
    const row_li = pair_li.flatMap(([host, report]) =>
      report.row_li
        .filter((row) => row.scene === SCENE_REAL && !row.skip)
        .map((row) => [
          host,
          row.imp,
          cellNum(row.p50_ns),
          cellNum(row.p99_ns),
          cellNum(row.throughput_gbps, FMT2)
        ])
    )
    part_li.push(
      '#### ' + OS_LABEL[os],
      '',
      tableMd(['主机', '实现', 'P50', 'P99', '吞吐'], row_li, [2, 3, 4]),
      ''
    )
  }
  return part_li
}

const detailMd = (pair_li, real_li, cat_li, with_real, cat_note) => {
  const group = platformGroup(pair_li),
    part_li = [
      `原始数据：[itun_bench/bench/data](${DATA_LINK})，每台主机一个 JSON 报告，含全部场景与确定性指纹。`,
      ''
    ]
  for (const os of OS_ORDER) {
    const pair_li = group.get(os)
    if (!pair_li.length) continue
    part_li.push(
      '### ' + OS_LABEL[os],
      '',
      '单位：Gbps。',
      '',
      ...(cat_note ? [cat_note, ''] : [])
    )
    for (const col_li of cat_li) {
      part_li.push(catTable(pair_li, col_li, false), '')
    }
  }
  if (with_real && real_li.length) {
    part_li.push(...realSectionMd(real_li))
  }
  return part_li.join('\n') + '\n'
}

// Offline renders reuse whatever links the previous fragments carried. A
// chart that was never uploaded stays without an image instead of borrowing
// another chart's link.
const oldUrlFind = (text_li, alt_li) => {
  for (const alt of alt_li) {
    for (const text of text_li) {
      const url = svgUrlExtract(text, alt)
      if (url) return url
    }
  }
  return ''
}

const fragmentWrite = async (path, text) => {
  await mkdir(dirname(path), { recursive: true })
  await writeFile(path, text)
}

const mdGen = async (pair_li, real_li, url_map, ws_root) => {
  const itun_dir = join(ws_root, 'itun', 'i18n', 'zh'),
    pkt_dir = join(ws_root, 'itun_pkt', 'i18n', 'zh'),
    mux_dir = join(ws_root, 'itun_mux', 'i18n', 'zh'),
    bench_dir = join(ws_root, 'itun_bench', 'i18n', 'zh'),
    linux_dir = join(ws_root, 'itun_linux', 'i18n', 'zh'),
    mac_dir = join(ws_root, 'itun_mac', 'i18n', 'zh'),
    win_dir = join(ws_root, 'itun_win', 'i18n', 'zh'),
    // Current paths plus the detail file that held the old rival chart link.
    old_path_li = [
      join(itun_dir, 'bench.md'),
      join(itun_dir, 'bench', 'detail.md'),
      join(pkt_dir, 'bench.md'),
      join(pkt_dir, 'bench', 'detail.md'),
      join(mux_dir, 'bench.md'),
      join(mux_dir, 'bench', 'detail.md'),
      join(bench_dir, 'bench.md'),
      join(bench_dir, 'bench', 'detail.md'),
      join(linux_dir, 'bench.md'),
      join(linux_dir, 'bench', 'detail.md'),
      join(mac_dir, 'bench.md'),
      join(mac_dir, 'bench', 'detail.md'),
      join(win_dir, 'bench.md'),
      join(win_dir, 'bench', 'detail.md')
    ],
    old_text_li = await Promise.all(
      old_path_li.map((path) => textReadQuiet(path))
    ),
    urlPick = (key, alt_li) => url_map[key] || oldUrlFind(old_text_li, alt_li)
  await Promise.all([
    fragmentWrite(
      join(itun_dir, 'bench.md'),
      itunOverviewMd(
        pair_li,
        real_li,
        urlPick('serve', [ALT_SERVE]),
        urlPick('real', [ALT_REAL, ALT_REAL_LEGACY])
      )
    ),
    fragmentWrite(
      join(itun_dir, 'bench', 'detail.md'),
      detailMd(pair_li, real_li, PKT_DETAIL_CAT_LI, true, PKT_CAT_NOTE)
    ),
    fragmentWrite(
      join(pkt_dir, 'bench.md'),
      pktOverviewMd(pair_li, urlPick('pkt', [ALT_PKT]))
    ),
    fragmentWrite(
      join(pkt_dir, 'bench', 'detail.md'),
      detailMd(pair_li, real_li, PKT_DETAIL_CAT_LI, false, PKT_CAT_NOTE)
    ),
    fragmentWrite(
      join(mux_dir, 'bench.md'),
      muxOverviewMd(pair_li, urlPick('mux', [ALT_MUX]))
    ),
    fragmentWrite(
      join(mux_dir, 'bench', 'detail.md'),
      detailMd(pair_li, real_li, MUX_DETAIL_CAT_LI, false, '')
    ),
    fragmentWrite(
      join(bench_dir, 'bench.md'),
      benchOverviewMd(
        pair_li,
        real_li,
        urlPick('serve', [ALT_SERVE]),
        urlPick('real', [ALT_REAL, ALT_REAL_LEGACY])
      )
    ),
    fragmentWrite(
      join(bench_dir, 'bench', 'detail.md'),
      detailMd(
        pair_li,
        real_li,
        [...PKT_DETAIL_CAT_LI, ...MUX_DETAIL_CAT_LI],
        true,
        PKT_CAT_NOTE + '分流取缓存命中与前缀未命中两项。'
      )
    ),
    fragmentWrite(
      join(linux_dir, 'bench.md'),
      realOsOverviewMd(real_li, 'linux', urlPick('linux', [ALT_REAL_OS.linux]))
    ),
    fragmentWrite(
      join(linux_dir, 'bench', 'detail.md'),
      realOsDetailMd(real_li, 'linux')
    ),
    fragmentWrite(
      join(mac_dir, 'bench.md'),
      realOsOverviewMd(real_li, 'macos', urlPick('macos', [ALT_REAL_OS.macos]))
    ),
    fragmentWrite(
      join(mac_dir, 'bench', 'detail.md'),
      realOsDetailMd(real_li, 'macos')
    ),
    fragmentWrite(
      join(win_dir, 'bench.md'),
      realOsOverviewMd(
        real_li,
        'windows',
        urlPick('windows', [ALT_REAL_OS.windows])
      )
    ),
    fragmentWrite(
      join(win_dir, 'bench', 'detail.md'),
      realOsDetailMd(real_li, 'windows')
    )
  ])
}

export {
  detailMd,
  mdGen,
  realOsDetailMd,
  realOsOverviewMd,
  xmlMux,
  xmlPkt,
  xmlReal,
  xmlRealOs,
  xmlServe
}

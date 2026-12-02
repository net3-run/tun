#!/usr/bin/env -S bun
// Multi-host benchmark driver for itun_bench.
//
// Usage:
//   ./itun_bench/bench/bench.js                 # every BENCH host of ~/.config/action/bench.js
//   ./itun_bench/bench/bench.js --local         # only the local host
//   ./itun_bench/bench/bench.js --host n1,winyx # comma separated host list
//   ./itun_bench/bench/bench.js --real-tun      # collect privileged real_tun rows (--features cmp)
//   ./itun_bench/bench/bench.js --render        # re-render docs from cached data
//   ./itun_bench/bench/bench.js --offline       # keep existing SVG links, skip upload
//   ./itun_bench/bench/bench.js --timeout 1800  # per-host wall clock limit in seconds

import { mkdir, readdir } from 'node:fs/promises'
import { join } from 'node:path'

import { confLoad } from '@i18n.site/rs.action/conf/load.js'
import { errThrow } from '@i18n.site/rs.action/const.js'
import { benchRun } from '@i18n.site/rs.action/run/bench.js'
import { parityAssert } from '@i18n.site/rs.action/util/benchMd.js'

import { mdGen, xmlMux, xmlPkt, xmlReal, xmlRealOs, xmlServe } from './mdGen.js'

const BENCH_DIR = import.meta.dirname,
  PKG_ROOT = join(BENCH_DIR, '..'),
  WS_ROOT = join(PKG_ROOT, '..'),
  DATA_DIR = join(BENCH_DIR, 'data'),
  ERR_ARG = 1,
  ERR_PARITY = 2,
  ERR_HOST = 3,
  ERR_CACHE = 6,
  DEFAULT_TIMEOUT_SEC = 1800,
  MODE_ALL = 1,
  MODE_HOST = 2,
  MODE_RENDER = 3,
  cliParse = (arg_li) => {
    const with_offline = arg_li.includes('--offline'),
      real_tun = arg_li.includes('--real-tun')
    let rest_li = arg_li.filter(
        (arg) => arg !== '--offline' && arg !== '--real-tun'
      ),
      timeout_sec = DEFAULT_TIMEOUT_SEC
    const timeout_idx = rest_li.indexOf('--timeout')
    if (timeout_idx !== -1) {
      const raw = rest_li[timeout_idx + 1]
      timeout_sec = Number(raw)
      if (!Number.isInteger(timeout_sec) || timeout_sec <= 0) {
        errThrow(ERR_ARG, '--timeout expects positive seconds, got ' + raw)
      }
      rest_li = [
        ...rest_li.slice(0, timeout_idx),
        ...rest_li.slice(timeout_idx + 2)
      ]
    }
    const opt = (mode, route_li = []) => ({
      mode,
      route_li,
      offline: with_offline,
      real_tun,
      timeout_sec
    })
    if (!rest_li.length || (rest_li.length === 1 && rest_li[0] === '--all')) {
      return opt(MODE_ALL)
    }
    if (rest_li.length === 1 && rest_li[0] === '--local') {
      return opt(MODE_HOST, ['local'])
    }
    if (rest_li.length === 1 && rest_li[0] === '--render') {
      return opt(MODE_RENDER)
    }
    if (rest_li.length === 2 && rest_li[0] === '--host') {
      const host_li = rest_li[1].split(',').filter(Boolean)
      if (!host_li.length) {
        errThrow(ERR_ARG, '--host expects at least one host name')
      }
      return opt(MODE_HOST, host_li)
    }
    errThrow(ERR_ARG, 'unknown bench arguments: ' + rest_li.join(' '))
  },
  promiseTimeout = async (promise, timeout_sec, label) => {
    let timer
    const guard = new Promise((_, reject) => {
      timer = setTimeout(
        // A timeout is one way a host fails this round, so it shares the host
        // code instead of claiming an exit code no caller can receive: the
        // rejection is collected into the failure list below.
        () => reject([ERR_HOST, label + ' exceeded ' + timeout_sec + 's']),
        Math.min(timeout_sec * 1000, 2 ** 31 - 1)
      )
    })
    try {
      return await Promise.race([promise, guard])
    } finally {
      clearTimeout(timer)
    }
  },
  failText = ([route, reason]) =>
    hostName(route) + ': ' + (Array.isArray(reason) ? reason.at(-1) : reason),
  // A route is either a name or a `{ run, build, target }` spec; the JSON file
  // and the drop set both use the bare name. The run field may carry a
  // `run@build[:target]` route, so only the part before `@` and `:` names the
  // host.
  hostName = (route) => {
    const name = typeof route === 'object' && route ? (route.run ?? '') : route
    return String(name).split('@')[0].split(':')[0].trim()
  },
  hostOneRun = async (route, real_tun) => {
    const prefix = real_tun ? 'real_' : ''
    // The collector writes through a staging directory, so a host that fails
    // or times out keeps the last good result instead of losing it.
    const { result_li } = await benchRun({
      cwd: PKG_ROOT,
      host_li: [route],
      pkg_name: 'itun_bench',
      example_name: 'bench',
      cargo_arg_li: real_tun ? ['--features', 'cmp'] : [],
      out_dir: DATA_DIR,
      out_file_fn: (host) => prefix + host.name + '.json',
      capture_stdout: true,
      cmd_arg_li: real_tun
        ? ['tun', '--real-tun', '--json']
        : ['--json', 'all'],
      // Both sides resolve `wintun.dll` themselves, so injecting a path here
      // would only change what `itun` looks at and break the pairing on a host
      // that keeps the DLL elsewhere.
      env:
        real_tun && process.env.ITUN_WINTUN_DLL
          ? { ITUN_WINTUN_DLL: process.env.ITUN_WINTUN_DLL }
          : {},
      cache_clean: false
    })
    // A run that reports success without a result file would otherwise leave
    // the previous round's JSON in place, and the merge would mix revisions.
    if (!result_li.length) {
      throw [ERR_HOST, hostName(route) + ': no result file collected']
    }
    for (const [host, out_path] of result_li) {
      console.log('collected ' + host.name + ' -> ' + out_path)
    }
  },
  hostRun = async (route_li, timeout_sec, real_tun) => {
    const settled_li = await Promise.allSettled(
      route_li.map((route) =>
        promiseTimeout(
          hostOneRun(route, real_tun),
          timeout_sec,
          hostName(route)
        )
      )
    )
    return settled_li.flatMap((settled, idx) =>
      settled.status === 'rejected' ? [[route_li[idx], settled.reason]] : []
    )
  },
  // Skip map of one report, keyed by case.
  skipMap = (report) =>
    new Map(
      (report.row_li ?? [])
        .filter((row) => row.skip)
        .map((row) => [row.scene + '/' + row.imp, row.skip])
    ),
  // Every host must agree on which rows were skipped and why. A skip means
  // the case could not run there, so a host that measured what another host
  // skipped is a comparison gap in either direction, not a determinism
  // failure; the first host is the reference and both maps are compared
  // against it.
  // Cases a report actually contains, measured or skipped. The real-device
  // family differs by platform, so a case missing here is not a comparison gap.
  rowKeySet = (report) =>
    new Set((report.row_li ?? []).map((row) => row.scene + '/' + row.imp)),
  skipAssert = (pair_li) => {
    const ref = pair_li[0]
    if (!ref) {
      return
    }
    const [ref_host, ref_report] = ref,
      ref_key = rowKeySet(ref_report),
      want = skipMap(ref_report)
    for (const [host, report] of pair_li.slice(1)) {
      const got = skipMap(report),
        key_set = rowKeySet(report)
      for (const [key, reason] of want) {
        // A case this host does not have at all is a platform difference, not a
        // host that measured what the reference skipped.
        if (!key_set.has(key)) continue
        // The set of skipped cases has to agree; the reason does not, because it
        // carries per-run numbers and per-OS error text.
        if (!got.has(key)) {
          errThrow(
            ERR_PARITY,
            'skip mismatch on ' +
              host +
              ' for ' +
              key +
              ': measured here, skipped on ' +
              ref_host +
              ' (' +
              reason +
              ')'
          )
        }
        if (got.get(key) !== reason) {
          console.error(
            'skip reason differs on ' +
              host +
              ' for ' +
              key +
              ': ' +
              got.get(key) +
              ' vs ' +
              reason
          )
        }
      }
      for (const [key, reason] of got) {
        if (!ref_key.has(key)) continue
        if (!want.has(key)) {
          errThrow(
            ERR_PARITY,
            'skip mismatch on ' +
              host +
              ' for ' +
              key +
              ': skipped (' +
              reason +
              ') but measured on ' +
              ref_host
          )
        }
      }
    }
  },
  // Whether a report measured at least one row on a real device. A host
  // without device access skips every real row and its fingerprint covers a
  // different row set, so it must leave the real-device group.
  hasRealRow = (report) =>
    (report.row_li ?? []).some((row) => row.scene === 'real_tun' && !row.skip),
  realParityAssert = (real_li) => {
    const row_parity = new Map()
    let real_pkt_parity = ''
    for (const [host, report] of real_li) {
      for (const row of report.row_li) {
        if (row.skip) continue
        if (row.scene === 'real_tun') {
          if (!real_pkt_parity) real_pkt_parity = row.parity
          if (row.parity !== real_pkt_parity) {
            errThrow(
              ERR_PARITY,
              'real_tun packet parity mismatch [' +
                host +
                '/' +
                row.imp +
                ']: ' +
                row.parity +
                ' != ' +
                real_pkt_parity
            )
          }
        }
        const key = row.scene + '/' + row.imp,
          prev = row_parity.get(key)
        if (!prev) {
          row_parity.set(key, row.parity)
        } else if (prev !== row.parity) {
          errThrow(
            ERR_PARITY,
            'row parity mismatch [' +
              host +
              ' ' +
              key +
              ']: ' +
              row.parity +
              ' != ' +
              prev
          )
        }
      }
    }
  },
  // The loopback report and the real-device report share their `serve_local`
  // row, so a mismatch means the two were collected from different binaries.
  crossFamilyAssert = (pair_li, real_li) => {
    const real_map = new Map(real_li)
    for (const [host, report] of pair_li) {
      const real = real_map.get(host)
      if (!real) continue
      const real_row = new Map(
        (real.row_li ?? [])
          .filter((row) => !row.skip)
          .map((row) => [row.scene + '/' + row.imp, row.parity])
      )
      for (const row of report.row_li ?? []) {
        if (row.skip) continue
        const key = row.scene + '/' + row.imp,
          other = real_row.get(key)
        if (other !== undefined && other !== row.parity) {
          errThrow(
            ERR_PARITY,
            'report families disagree on ' +
              host +
              ' ' +
              key +
              ': ' +
              row.parity +
              ' != ' +
              other
          )
        }
      }
    }
  },
  cacheLoad = async (drop_set = new Set()) => {
    let name_li
    try {
      name_li = await readdir(DATA_DIR)
    } catch (err) {
      // A missing data directory is a cache problem, not an uncaught stack.
      errThrow(ERR_CACHE, 'no cached result under ' + DATA_DIR + ': ' + err)
    }
    name_li = name_li.filter((name) => name.endsWith('.json')).sort()
    const main_li = [],
      real_li = []
    for (const name of name_li) {
      const stem_name = name.slice(0, -5),
        bare = stem_name.startsWith('real_') ? stem_name.slice(5) : stem_name
      // A host that failed this round keeps its previous file on disk; it must
      // not rejoin the merge, or the report would mix two code revisions.
      if (drop_set.has(bare)) continue
      let data
      try {
        data = await Bun.file(join(DATA_DIR, name)).json()
      } catch (err) {
        // A half-written file from a crashed run must cost that file its place,
        // not abort the merge. The other family of the same host stays: the
        // families are independent, and seeding the drop set here would remove
        // a good cache whose name happens to sort after this one.
        console.error('unreadable cache ' + name + ', dropped: ' + err)
        continue
      }
      // A file from another layout, or a truncated one that still parses, would
      // fail later where the report shape is assumed; dropping the host is what
      // an unreadable file already costs.
      if (
        !Array.isArray(data?.row_li) ||
        typeof data.meta?.os !== 'string' ||
        typeof data.meta.arch !== 'string' ||
        !Number.isInteger(data.meta.cpu) ||
        data.meta.cpu <= 0
      ) {
        console.error('cache ' + name + ' has no report shape, dropped')
        continue
      }
      if (stem_name.startsWith('real_')) {
        real_li.push([stem_name.slice(5), data])
      } else {
        main_li.push([stem_name, data])
      }
    }
    if (!main_li.length) {
      errThrow(
        ERR_CACHE,
        'no cached result under ' +
          DATA_DIR +
          '; run --all once to collect the loopback family'
      )
    }
    return [main_li, real_li]
  },
  svgUpload = async (chart_map) => {
    const { default: svg } = await import('@i18n.site/s3up/svg.js'),
      key_li = Object.keys(chart_map),
      // A chart with no measured entry yields an empty string; keeping the
      // slot empty lets the renderer reuse the previous link instead of
      // shifting another image into the wrong chapter.
      url_li = await Promise.all(
        key_li.map((key) => (chart_map[key] ? svg(chart_map[key]) : ''))
      )
    return Object.fromEntries(key_li.map((key, idx) => [key, url_li[idx]]))
  },
  main = async () => {
    const { mode, route_li, offline, real_tun, timeout_sec } = cliParse(
      process.argv.slice(2)
    )
    const drop_set = new Set()
    let fail_li = []
    if (mode !== MODE_RENDER) {
      await mkdir(DATA_DIR, { recursive: true })
      const run_li = mode === MODE_ALL ? (await confLoad()).bench_li : route_li
      if (!run_li.length) {
        errThrow(ERR_HOST, 'no bench route in ~/.config/action/bench.js')
      }
      fail_li = await hostRun(run_li, timeout_sec, real_tun)
      if (fail_li.length) {
        // A stuck host must not drag the whole pipeline down: report it and
        // render from the hosts that finished. Only an empty remainder aborts.
        const fail_name_li = fail_li.map(([route]) => hostName(route))
        for (const name of fail_name_li) {
          drop_set.add(name)
        }
        console.error(
          'failed host(s), continuing with the rest: ' +
            fail_li.map(failText).join('; ')
        )
        if (fail_name_li.length >= run_li.length) {
          errThrow(ERR_HOST, fail_li.map(failText).join('\n\n'))
        }
      }
    }
    const [pair_li, real_li] = await cacheLoad(drop_set)
    // The merge keeps every cached host, but only one that measured a real row
    // belongs in the real-device comparison or the detail table.
    const real_ok_li = real_li.filter(([, report]) => hasRealRow(report))
    // The skip set is compared first: a host that skipped a case changes both
    // its skip map and its report fingerprint, so the skip mismatch is the
    // actionable message while a parity mismatch would only restate it.
    skipAssert(pair_li)
    parityAssert(
      pair_li,
      (p) => p,
      (h) => h,
      ERR_PARITY
    )
    crossFamilyAssert(pair_li, real_ok_li)
    if (real_ok_li.length) {
      skipAssert(real_ok_li)
      realParityAssert(real_ok_li)
    }
    const url_map = offline
      ? {}
      : await svgUpload({
          serve: xmlServe(pair_li),
          real: xmlReal(real_ok_li),
          pkt: xmlPkt(pair_li),
          mux: xmlMux(pair_li),
          linux: xmlRealOs(real_ok_li, 'linux'),
          macos: xmlRealOs(real_ok_li, 'macos'),
          windows: xmlRealOs(real_ok_li, 'windows')
        })
    await mdGen(pair_li, real_ok_li, url_map, WS_ROOT)
    console.log(
      'rendered bench fragments under itun, itun_pkt, itun_mux, itun_bench, itun_linux, itun_mac and itun_win'
    )
  }

try {
  await main()
} catch (err) {
  // `errThrow` carries `[code, message]`, and a step that fails this way must
  // keep its own exit code so the caller can tell the failure classes apart.
  if (Array.isArray(err) && typeof err[0] === 'number') {
    console.error(err[1])
    process.exit(err[0])
  }
  throw err
}

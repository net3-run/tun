// Workspace test and bench configuration for @i18n.site/rs.action.
export const test = {
  build_arg_li: ['--all-features'],
  cache_clean: false
}

export const bench = {
  package: 'itun_bench',
  example_name: 'bench',
  profile: 'bench',
  cargo_arg_li: ['--all-features'],
  cmd_arg_li: ['--json', 'all'],
  capture_stdout: true,
  sleep_sec: 1,
  cache_clean: false
}

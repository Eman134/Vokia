import { actionButton, group, note, panel, row, section } from './catalogItems'
import { SECTION_IDS } from './settingsCatalogTypes'

const EXECUTION = 'settings.sections.execution'
const PERMISSIONS = 'settings.sections.permissions'
const MEMORY = 'settings.sections.memorySkills'
const USAGE = 'settings.sections.usageLimits'
const WORKTREES_FOLDER = '.vokia/worktrees/'
const BRANCH_PREFIX = 'vokia/'
const MEMORY_STORAGE = ['.vokia/memory/', '.vokia/artifacts/links.json'] as const

export const EXECUTION_SECTION = section(SECTION_IDS.execution, `${EXECUTION}.description`, [
  row(`${EXECUTION}.autoPauseOnLimit`, { kind: 'auto-pause-on-limit' }, `${EXECUTION}.autoPauseOnLimitHint`),
  row(`${EXECUTION}.continuation`, { kind: 'continuation-enabled' }, `${EXECUTION}.continuationHint`),
  row(`${EXECUTION}.continuationMax`, { kind: 'continuation-max-count' }, `${EXECUTION}.continuationMaxHint`),
  group(`${EXECUTION}.worktreesGroup`),
  row(`${EXECUTION}.worktreesFolder`, { kind: 'code', values: [WORKTREES_FOLDER] }, `${EXECUTION}.worktreesFolderHint`),
  row(`${EXECUTION}.branchPrefix`, { kind: 'code', values: [BRANCH_PREFIX] }, `${EXECUTION}.branchPrefixHint`),
])

export const PERMISSIONS_SECTION = section(SECTION_IDS.permissions, `${PERMISSIONS}.description`, [
  group(`${PERMISSIONS}.executionModeGroup`),
  row(`${PERMISSIONS}.executionModeRow`, { kind: 'execution-mode' }, `${PERMISSIONS}.executionModeHint`),
  group(`${PERMISSIONS}.commandsGroup`),
  row(`${PERMISSIONS}.commandApproval`, { kind: 'permission-grant' }, `${PERMISSIONS}.commandApprovalHint`),
  panel(`${PERMISSIONS}.allowlist`, `${PERMISSIONS}.allowlistHint`, 'command-allowlist'),
  note(`${PERMISSIONS}.note`),
])

export const ADVISOR_SECTION = section(SECTION_IDS.advisor, 'settings.sections.advisor.description', [])

export const MEMORY_SKILLS_SECTION = section(SECTION_IDS.memorySkills, `${MEMORY}.description`, [
  row(`${MEMORY}.autoReview`, { kind: 'learning-mode' }, `${MEMORY}.autoReviewHint`),
  row(`${MEMORY}.turnCadence`, { kind: 'learning-turn-cadence' }, `${MEMORY}.turnCadenceHint`),
  row(`${MEMORY}.graphDetail`, { kind: 'memory-graph-detail' }, `${MEMORY}.graphDetailHint`),
  row(`${MEMORY}.storageLocation`, { kind: 'code', values: MEMORY_STORAGE }, `${MEMORY}.storageLocationHint`),
  row(`${MEMORY}.reindexGraph`, actionButton(`${MEMORY}.reindexNow`, 'reindexar-grafo'), `${MEMORY}.reindexSampleHint`),
])

export const USAGE_LIMITS_SECTION = section(SECTION_IDS.usageLimits, `${USAGE}.description`, [
  { kind: 'live-usage' },
  group(`${USAGE}.groupLimits`),
  row(`${USAGE}.pauseAtQuota`, { kind: 'usage-pause-threshold' }, `${USAGE}.pauseAtQuotaHint`),
  row(`${USAGE}.economyLevel`, { kind: 'economy-level' }, `${USAGE}.economyLevelHint`),
  row(`${USAGE}.economyAuto`, { kind: 'economy-auto' }, `${USAGE}.economyAutoHint`),
  panel(`${USAGE}.economyConfig`, `${USAGE}.economyConfigHint`, 'economy-config'),
  group(`${USAGE}.groupModels`),
  panel(`${USAGE}.routing`, `${USAGE}.routingHint`, 'routing-table'),
  row(`${USAGE}.autoCompact`, { kind: 'auto-compact-percent' }, `${USAGE}.autoCompactHint`),
  row(`${USAGE}.fullReport`, actionButton(`${USAGE}.openStats`, 'abrir-estatisticas'), `${USAGE}.fullReportHint`),
])

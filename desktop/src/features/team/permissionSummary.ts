import { t } from '../../i18n'
import type { ActivityRowModel, AgentNameOf } from './activitySummary'
import type { FeedPermissionResult, PermissionResultOutcome, VokiaPermission } from './events'

interface OutcomeMeta {
  key: string
  failed: boolean
}

const OUTCOME_META: Readonly<Record<PermissionResultOutcome, OutcomeMeta>> = {
  allowed: { key: 'team.permissions.summary.allowed', failed: false },
  denied: { key: 'team.permissions.summary.denied', failed: true },
  expired: { key: 'team.permissions.summary.expired', failed: true },
  'project-rule': { key: 'team.permissions.summary.projectRule', failed: false },
  auto: { key: 'team.permissions.summary.auto', failed: false },
  bypass: { key: 'team.permissions.summary.bypass', failed: false },
}

const PENDING_ROW_ID = 'permission-pending'
// Resultados que ninguém precisou decidir: entram recolhidos na conversa.
const AUTOMATIC_OUTCOMES: ReadonlySet<PermissionResultOutcome> = new Set(['auto', 'bypass', 'project-rule'])
const COMMAND_WORDS = 2
const SENTENCE_COMMANDS = 3
const MORE_COMMANDS = '…'

function commandChip(detail: string): ActivityRowModel['chip'] {
  return { label: detail, title: detail, icon: 'generic' }
}

export function permissionResultRow(result: FeedPermissionResult): ActivityRowModel {
  const { key, failed } = OUTCOME_META[result.outcome]
  return {
    id: `permission-result-${result.time}`,
    icon: failed ? 'warning' : 'check',
    verb: t(key),
    chip: commandChip(result.detail),
    failed,
  }
}

export function permissionRequestRow(permission: VokiaPermission, nameOf: AgentNameOf): ActivityRowModel {
  return {
    id: `${PENDING_ROW_ID}-${permission.id}`,
    icon: 'command',
    verb: t('team.permissions.summary.wantsVerb', { name: nameOf(permission.agent) ?? permission.agent }),
    chip: commandChip(permission.detail),
    meta: permission.tool,
    failed: false,
  }
}

export function isAutomaticPermission(result: FeedPermissionResult): boolean {
  return AUTOMATIC_OUTCOMES.has(result.outcome)
}

// "git commit -m ..." vira "git commit": o programa e o subcomando bastam para reconhecer o passo.
function commandHead(detail: string): string {
  return detail.trim().split(/\s+/).slice(0, COMMAND_WORDS).join(' ')
}

export function autoPermissionSentence(agentName: string, results: readonly FeedPermissionResult[]): string {
  const heads = [...new Set(results.map((result) => commandHead(result.detail)))]
  const shown = heads.slice(0, SENTENCE_COMMANDS)
  if (heads.length > SENTENCE_COMMANDS) shown.push(MORE_COMMANDS)
  const commands = shown.join(', ')
  if (results.length === 1) {
    return t('team.permissions.summary.ranOne', { name: agentName, commands })
  }
  return t('team.permissions.summary.ranMany', { name: agentName, count: results.length, commands })
}

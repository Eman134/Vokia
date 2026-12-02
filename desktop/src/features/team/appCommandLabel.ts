import { t } from '../../i18n'
import type { ToolStatus } from './events'

const TOKEN_SEPARATOR = '_'
const COMMAND_TITLE_MAX_CHARS = 80

const ACTION_KEYS = new Set(['create', 'update', 'delete', 'save', 'set', 'list', 'get'])
const ENTITY_KEYS = new Set([
  'role',
  'agent',
  'team',
  'layer',
  'channel',
  'project',
  'provider',
  'setting',
  'backlog_item',
  'item_plan',
  'artifact',
])
const OVERRIDE_KEYS = new Set([
  'set_agent_instructions',
  'send_request',
  'answer_decision',
  'place_agent',
  'reorder_layers',
  'global_search',
])

// Ação e entidade valem em qualquer ordem dos tokens (create_agent e role_create); sem as duas, não há regra.
export function commandPhrase(command: string, status: ToolStatus): string {
  const phase = status === 'ok' ? 'done' : status
  if (OVERRIDE_KEYS.has(command)) {
    return t(`activity.appCommands.overrides.${command}.${phase}`)
  }
  const tokens = command.split(TOKEN_SEPARATOR)
  const actionIndex = tokens.findIndex((token) => ACTION_KEYS.has(token))
  if (actionIndex === -1) {
    return t(`activity.appCommands.fallback.${phase}`)
  }
  const entity = tokens.filter((_, index) => index !== actionIndex).join(TOKEN_SEPARATOR)
  if (!ENTITY_KEYS.has(entity)) {
    return t(`activity.appCommands.fallback.${phase}`)
  }
  const verb = t(`activity.appCommands.actions.${tokens[actionIndex]}.${phase}`)
  const noun = t(`activity.appCommands.entities.${entity}`)
  return `${verb} ${noun}`
}

export function friendlyCommand(command: string): string {
  return command.slice(0, COMMAND_TITLE_MAX_CHARS)
}

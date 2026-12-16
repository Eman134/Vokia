import { i18n } from '../../../i18n'
import type { ToolStatus } from '../events'
import { phaseOf, type RowIconKind } from './activityRowModel'

export interface VokiaCommandSpec {
  icon: RowIconKind
  chipFields?: readonly string[]
  defaultChipKey?: string
}

export const VOKIA_COMMAND_SPECS: Readonly<Record<string, VokiaCommandSpec>> = {
  commands: { icon: 'settings', chipFields: ['domain'], defaultChipKey: 'vokia' },
  tools: { icon: 'settings', defaultChipKey: 'vokia' },
  app_commands_list: { icon: 'settings', chipFields: ['domain'], defaultChipKey: 'vokia' },
  app_command_call: { icon: 'command', chipFields: ['name'] },
  command_search: { icon: 'search', chipFields: ['query'] },
  list_projects: { icon: 'project', defaultChipKey: 'projects' },
  create_project: { icon: 'project', chipFields: ['name'] },
  update_project: { icon: 'project', chipFields: ['name', 'id'] },
  delete_project: { icon: 'project', chipFields: ['id'] },
  list_backlog: { icon: 'backlog', chipFields: ['column'], defaultChipKey: 'backlog' },
  read_card: { icon: 'backlog', chipFields: ['id', 'itemId'] },
  create_card: { icon: 'backlog', chipFields: ['title'] },
  move_card: { icon: 'backlog', chipFields: ['id', 'itemId', 'column'] },
  move_backlog_item: { icon: 'backlog', chipFields: ['id', 'itemId', 'column'] },
  update_card: { icon: 'edit', chipFields: ['id', 'itemId', 'title'] },
  update_backlog_item: { icon: 'edit', chipFields: ['id', 'itemId', 'title'] },
  backlog_add_label: { icon: 'edit', chipFields: ['label', 'id', 'itemId'] },
  backlog_remove_label: { icon: 'edit', chipFields: ['label', 'id', 'itemId'] },
  backlog_set_responsible: { icon: 'agent', chipFields: ['agent', 'id', 'itemId'] },
  backlog_archive_item: { icon: 'backlog', chipFields: ['id', 'itemId'] },
  backlog_restore_item: { icon: 'backlog', chipFields: ['id', 'itemId'] },
  backlog_delete_item: { icon: 'backlog', chipFields: ['id', 'itemId'] },
  submit_for_review: { icon: 'check', chipFields: ['item_id', 'itemId', 'id'] },
  save_item_plan: { icon: 'artifact', chipFields: ['item-id', 'itemId'] },
  update_item_plan: { icon: 'artifact', chipFields: ['itemId'] },
  import_plan: { icon: 'artifact', chipFields: ['title'] },
  set_criterion: { icon: 'check', chipFields: ['criterion-id', 'criterionId'] },
  artifact_set_criterion: { icon: 'check', chipFields: ['criterion-id', 'criterionId'] },
  get_artifact: { icon: 'artifact', chipFields: ['id', 'artifactId'] },
  list_artifacts: { icon: 'artifact', defaultChipKey: 'artifacts' },
  artifacts: { icon: 'artifact', defaultChipKey: 'artifacts' },
  create_artifact: { icon: 'artifact', chipFields: ['title', 'id'] },
  update_artifact: { icon: 'artifact', chipFields: ['id'] },
  delete_artifact: { icon: 'artifact', chipFields: ['id'] },
  artifact: { icon: 'artifact', chipFields: ['op', 'id'] },
  request_decision: { icon: 'warning', chipFields: ['title'] },
  answer_decision: { icon: 'check', chipFields: ['answer', 'id'] },
  dismiss_decision: { icon: 'warning', chipFields: ['id'] },
  propose_request: { icon: 'backlog', chipFields: ['title'] },
  memory_graph_query: { icon: 'search', chipFields: ['query'] },
  memory_graph_save: { icon: 'artifact', chipFields: ['category', 'fact'], defaultChipKey: 'memory' },
  get_context_graph: { icon: 'flow', defaultChipKey: 'graph' },
  list_project_memories: { icon: 'document', defaultChipKey: 'memories' },
  save_project_memory: { icon: 'document', chipFields: ['fact'] },
  run_memory_review: { icon: 'thinking' },
  list_learning_suggestions: { icon: 'thinking' },
  apply_learning_suggestion: { icon: 'check', chipFields: ['id'] },
  dismiss_learning_suggestion: { icon: 'warning', chipFields: ['id'] },
  history_search: { icon: 'search', chipFields: ['query'] },
  history_read: { icon: 'document', chipFields: ['cardId', 'itemId', 'messageId'], defaultChipKey: 'history' },
  list_turn_work_steps: { icon: 'flow', chipFields: ['cardId', 'itemId'] },
  web_search: { icon: 'web', chipFields: ['query'] },
  get_variables: { icon: 'settings', defaultChipKey: 'variables' },
  set_variable: { icon: 'settings', chipFields: ['name'] },
  get_orchestration: { icon: 'flow', defaultChipKey: 'orchestration' },
  list_agents: { icon: 'team', defaultChipKey: 'agents' },
  list_movements: { icon: 'flow', defaultChipKey: 'movements' },
  post_channel_message: { icon: 'channel', chipFields: ['channelId'] },
  send_request: { icon: 'channel', chipFields: ['to'] },
  ask_btw: { icon: 'agent', chipFields: ['agent', 'question'] },
}

export const DELEGATE_COMMAND = 'delegate'
export const CRITERION_COMMANDS: ReadonlySet<string> = new Set(['set_criterion', 'artifact_set_criterion'])

export function vokiaCommandVerb(key: string, status: ToolStatus): string {
  return i18n.global.t(`activity.vokiaCommands.${key}.${phaseOf(status)}`)
}

export function vokiaCommandDefaultChip(spec: VokiaCommandSpec): string | undefined {
  return spec.defaultChipKey ? i18n.global.t(`activity.vokiaCommands.chips.${spec.defaultChipKey}`) : undefined
}

export function normalizeCommandName(name: string): string {
  return name.replace(/-/g, '_').toLowerCase()
}

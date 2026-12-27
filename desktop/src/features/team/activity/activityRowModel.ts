import type { CommandDomain, ToolCategory, ToolStatus } from '../events'
import { fileIconOf, type FileIconKind } from '../fileIcon'
import type { FileEdit } from './fileEdit'

export type CardTitleOf = (cardId: string) => string | undefined
export type AgentNameOf = (id: string) => string | undefined
export type CriterionTextOf = (artifactId: string | undefined, criterionId: string) => string | undefined

export type RowIconKind =
  | FileIconKind
  | 'folder'
  | 'search'
  | 'edit'
  | 'command'
  | 'delegate'
  | 'web'
  | 'thinking'
  | 'other'
  | 'role'
  | 'agent'
  | 'flow'
  | 'channel'
  | 'settings'
  | 'backlog'
  | 'project'
  | 'provider'
  | 'artifact'
  | 'attachment'
  | 'team'
  | 'check'
  | 'warning'

export interface ActivityChip {
  label: string
  title: string
  icon: FileIconKind
}

export interface ActivityRowModel {
  id: string
  icon: RowIconKind
  verb: string
  chip?: ActivityChip
  text?: string
  meta?: string
  groupKey?: string
  items?: string[]
  // Presente nas linhas de edição de arquivo: é o que o hover mostra e o que junta linhas do mesmo arquivo.
  edit?: FileEdit
  // Comando cru sob a frase do agente, quando ele explicou o que o comando faz.
  command?: string
  failed: boolean
  // Ocorrências consecutivas idênticas fundidas nesta linha; ausente quando é uma só.
  count?: number
}

export type ToolPhase = 'running' | 'failed' | 'done'

const PATH_SEPARATOR = /[\\/]/

export const ROW_ICON: Record<ToolCategory, RowIconKind> = {
  read: 'document',
  edit: 'edit',
  command: 'command',
  search: 'search',
  list: 'folder',
  web: 'web',
  mcp: 'other',
  app: 'other',
  agent: 'other',
  plan: 'other',
  other: 'other',
}

const DOMAIN_ICON: Record<CommandDomain, RowIconKind> = {
  team: 'team',
  projects: 'project',
  channels: 'channel',
  backlog: 'backlog',
  artifacts: 'artifact',
  attachments: 'attachment',
  agents: 'agent',
  roles: 'role',
  orchestration: 'flow',
  providers: 'provider',
  settings: 'settings',
  usage: 'provider',
  analytics: 'settings',
  search: 'search',
  learning: 'artifact',
}

// Domínio que o front ainda não conhece (catálogo mais novo) cai no ícone genérico.
export function domainIcon(domain: string | undefined): RowIconKind {
  return domain !== undefined && Object.hasOwn(DOMAIN_ICON, domain) ? DOMAIN_ICON[domain as CommandDomain] : ROW_ICON.app
}

export function phaseOf(status: ToolStatus): ToolPhase {
  if (status === 'running') return 'running'
  return status === 'failed' ? 'failed' : 'done'
}

// Arquivo mostra só o nome no chip e o caminho inteiro no título.
export function fileChip(target: string): ActivityChip {
  const label = target.split(PATH_SEPARATOR).pop() || target
  return { label, title: target, icon: fileIconOf(label) }
}

export function patternChip(target: string): ActivityChip {
  return { label: target, title: target, icon: fileIconOf(target) }
}

export function plainChip(label: string, title = label): ActivityChip {
  return { label, title, icon: 'generic' }
}

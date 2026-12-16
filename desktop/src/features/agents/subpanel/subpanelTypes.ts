import type { AgentBackupMode, AgentNotificationMode, AgentProfile, LlmTarget } from '../../team/teamApi'

export type AgentSubpanelId =
  | 'avatar'
  | 'backup'
  | 'chatColor'
  | 'instructions'
  | 'memories'
  | 'skills'
  | 'files'
  | 'artifacts'
  | 'routines'
  | 'mcp'
  | 'export'
  | 'permissions'
  | 'folders'
  | 'advanced'
  | 'notifications'

export type AgentPatch = Partial<{
  avatar: string
  backupMode: AgentBackupMode | null
  fallback: LlmTarget[]
  chatColor: string | null
  extraDirs: string[]
  command: string
  followDefaultLlm: boolean
  notificationMode: AgentNotificationMode | null
}>

export interface SubpanelProps {
  agent: AgentProfile
  saving: boolean
  removing: boolean
}

export const ROW_CLASSES = 'flex items-center justify-between gap-2 rounded-md border border-line bg-surface-2 px-3 py-2 text-caption'
export const INFO_BOX_CLASSES = 'rounded-md border border-line bg-surface-2 px-3.5 py-3 text-caption'
export const ROW_BUTTON_CLASSES = 'cursor-pointer rounded-sm px-1.5 py-0.5 text-small hover:bg-surface disabled:cursor-not-allowed disabled:opacity-40'

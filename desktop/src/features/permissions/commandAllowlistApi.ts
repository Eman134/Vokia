import { invoke } from '@tauri-apps/api/core'

const GET_COMMAND_ALLOWLIST_COMMAND = 'get_command_allowlist'
const SET_COMMAND_ALLOWLIST_COMMAND = 'set_command_allowlist'
const RESET_COMMAND_ALLOWLIST_COMMAND = 'reset_command_allowlist'
const ADD_PROJECT_COMMAND_RULE_COMMAND = 'add_project_command_rule'

export interface CommandAllowlist {
  patterns: string[]
  defaults: string[]
  customized: boolean
}

export function getCommandAllowlist(): Promise<CommandAllowlist> {
  return invoke<CommandAllowlist>(GET_COMMAND_ALLOWLIST_COMMAND)
}

export function setCommandAllowlist(patterns: string[]): Promise<CommandAllowlist> {
  return invoke<CommandAllowlist>(SET_COMMAND_ALLOWLIST_COMMAND, { patterns })
}

export function resetCommandAllowlist(): Promise<CommandAllowlist> {
  return invoke<CommandAllowlist>(RESET_COMMAND_ALLOWLIST_COMMAND)
}

export function addProjectCommandRule(projectId: number, command: string): Promise<void> {
  return invoke<void>(ADD_PROJECT_COMMAND_RULE_COMMAND, { projectId, command })
}

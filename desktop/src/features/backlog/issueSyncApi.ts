import { invoke } from '@tauri-apps/api/core'
import type { WorkspaceMode } from './backlogTypes'

const LIST_TRACKER_ISSUES_COMMAND = 'list_tracker_issues'
const IMPORT_TRACKER_ISSUES_COMMAND = 'import_tracker_issues'
const GET_CARD_SETTINGS_COMMAND = 'get_project_card_settings'
const SET_CARD_SETTINGS_COMMAND = 'set_project_card_settings'

const SAVE_LINEAR_KEY_COMMAND = 'save_linear_api_key'

export type IssueProvider = 'github' | 'linear'

export interface TrackerIssue {
  provider: IssueProvider
  key: string
  title: string
  url: string
  state: string
  labels: string[]
  author: string | null
  body?: string
}

export interface TrackerIssueEntry extends TrackerIssue {
  cardId: string | null
}

export interface ImportReport {
  created: { key: string; itemId: string }[]
  skipped: string[]
  failed: { key: string; error: string }[]
}

export interface ProjectCardSettings {
  defaultWorkspaceMode: Exclude<WorkspaceMode, 'auto'> | null
  defaultBaseRef: string | null
  closeIssuesOnDone: boolean
  linearTeamKey: string | null
}

export interface ProjectCardSettingsView extends ProjectCardSettings {
  githubRepo: string | null
  ghInstalled: boolean
  linearKeyConfigured: boolean
  linearKeyEnv: string
}

export function listTrackerIssues(projectId: number, provider: IssueProvider, search: string): Promise<TrackerIssueEntry[]> {
  return invoke<TrackerIssueEntry[]>(LIST_TRACKER_ISSUES_COMMAND, { projectId, provider, search: search.trim() || null })
}

export function importTrackerIssues(projectId: number, issues: TrackerIssue[]): Promise<ImportReport> {
  return invoke<ImportReport>(IMPORT_TRACKER_ISSUES_COMMAND, { projectId, issues })
}

export function getProjectCardSettings(projectId: number): Promise<ProjectCardSettingsView> {
  return invoke<ProjectCardSettingsView>(GET_CARD_SETTINGS_COMMAND, { projectId })
}

export function saveLinearApiKey(apiKey: string): Promise<boolean> {
  return invoke<boolean>(SAVE_LINEAR_KEY_COMMAND, { apiKey })
}

export function setProjectCardSettings(projectId: number, settings: ProjectCardSettings): Promise<ProjectCardSettings> {
  return invoke<ProjectCardSettings>(SET_CARD_SETTINGS_COMMAND, { projectId, settings })
}

import { invoke } from '@tauri-apps/api/core'
import type { FeedPermissionResult, VokiaMessage } from '../team/events'

const DB_PROBLEM_COMMAND = 'db_problem'
const LIST_PROJECTS_COMMAND = 'list_projects'
const LOAD_HISTORY_COMMAND = 'load_history'
const LOAD_HISTORY_PAGE_COMMAND = 'load_history_page'
const LOAD_THREAD_SUMMARIES_COMMAND = 'load_thread_summaries'
const SELECT_PROJECT_COMMAND = 'select_project'
const PICK_FOLDER_COMMAND = 'pick_folder'
const INSPECT_FOLDER_COMMAND = 'inspect_folder'
const INSPECT_GITHUB_REPO_COMMAND = 'inspect_github_repo'
const CREATE_PROJECT_COMMAND = 'create_project'
const UPDATE_PROJECT_COMMAND = 'update_project'
const DELETE_PROJECT_COMMAND = 'delete_project'
const CLEAR_CONVERSATION_COMMAND = 'clear_conversation'
const PIN_PROJECT_COMMAND = 'pin_project'
const PROJECT_INSTRUCTIONS_STATUS_COMMAND = 'project_instructions_status'
const LIST_PERMISSION_RULES_COMMAND = 'list_permission_rules'
const LIST_PERMISSION_RESULTS_COMMAND = 'list_permission_results'
const DELETE_PERMISSION_RULE_COMMAND = 'delete_permission_rule'

export type OriginKind = 'folder' | 'github'
export type CloneMode = 'link' | 'fork'
export interface Project {
  id: number
  name: string
  path: string
  selected: boolean
  createdAt: number
  symbol: string
  description: string
  originKind: OriginKind
  originRepo: string | null
  pinned: boolean
  lastActivityAt: number | null
  color: string | null
  setupCommand: string | null
  teardownCommand: string | null
  worktreeCopyPaths: string | null
  worktreeCacheNode: boolean
  worktreeCacheRust: boolean
  verificationCommands: string | null
  verificationMaxAttempts: number
}

export const SETUP_COMMAND_MAX_CHARS = 300

export interface DbProblem {
  reason: string
}

export function fetchDbProblem(): Promise<DbProblem | null> {
  return invoke<DbProblem | null>(DB_PROBLEM_COMMAND)
}

export function listProjects(): Promise<Project[]> {
  return invoke<Project[]>(LIST_PROJECTS_COMMAND)
}

export type HistoryScopeKind = 'all' | 'general' | 'channel' | 'thread' | 'agent'

export interface LoadHistoryPageOptions {
  scopeKind?: HistoryScopeKind
  channelId?: number
  itemId?: string
  agent?: string
  beforeId?: number | null
  limit?: number
}

export interface HistoryPageResponse {
  events: (VokiaMessage & { id: number })[]
  hasMore: boolean
  nextBeforeId: number | null
}

// `lastAt` é o turno mais novo já somado pelo banco; os posteriores vêm das mensagens em memória.
export interface ThreadAgentUsage {
  agent: string
  costUsd: number
  workMs: number
  turns: number
  lastAt: number
}

export interface ThreadSummary {
  itemId: string
  lastActivity: number
  messageCount: number
  exchangeCount: number
  participants: string[]
  usage: ThreadAgentUsage[]
}

export function loadHistory(projectId: number): Promise<VokiaMessage[]> {
  return invoke<VokiaMessage[]>(LOAD_HISTORY_COMMAND, { projectId })
}

export function loadThreadSummaries(projectId: number): Promise<ThreadSummary[]> {
  return invoke<ThreadSummary[]>(LOAD_THREAD_SUMMARIES_COMMAND, { projectId })
}

export function loadHistoryPage(
  projectId: number,
  options: LoadHistoryPageOptions = {},
): Promise<HistoryPageResponse> {
  return invoke<HistoryPageResponse>(LOAD_HISTORY_PAGE_COMMAND, {
    projectId,
    scopeKind: options.scopeKind,
    channelId: options.channelId,
    itemId: options.itemId,
    agent: options.agent,
    beforeId: options.beforeId ?? null,
    limit: options.limit,
  })
}

export type ProjectErrorCode =
  | 'GitNotInstalled' | 'FolderNotFound' | 'NotADirectory'  | 'GhNotInstalled' | 'GhNotAuthenticated' | 'InvalidRepoRef' | 'RepoNotFound' | 'GhFailed'
  | 'DestinationExists' | 'CloneFailed' | 'CloneTimeout' | 'BranchNotFound'
  | 'ProjectAlreadyAdded' | 'CreateInProgress' | 'InvalidIcon' | 'InvalidColor' | 'ProjectNotFound' | 'ProjectBusy' | 'ProjectHasNoFolder' | 'Db'

export interface ProjectError {
  code: ProjectErrorCode
  message: string
  path?: string
  repo?: string
  branch?: string
}

export interface FolderInfo {
  path: string
  name: string
  branch: string | null
  remoteUrl: string | null
  githubRepo: string | null
}

export interface GithubRepoInfo {
  fullName: string
  name: string
  defaultBranch: string | null
  isFork: boolean
  url: string
}

export type NewProjectOrigin =
  | { kind: 'folder'; path: string }
  | { kind: 'github'; repo: string; mode: CloneMode; parentDir: string; branch: string | null }

export interface NewProjectInput {
  name: string
  symbol: string
  description: string
  color: string
  origin: NewProjectOrigin
}

export function isProjectError(error: unknown): error is ProjectError {
  return typeof error === 'object' && error !== null && 'code' in error && 'message' in error
}

export function selectProject(id: number): Promise<void> {
  return invoke<void>(SELECT_PROJECT_COMMAND, { id })
}

export function pickFolder(): Promise<string | null> {
  return invoke<string | null>(PICK_FOLDER_COMMAND)
}

export function inspectFolder(path: string): Promise<FolderInfo> {
  return invoke<FolderInfo>(INSPECT_FOLDER_COMMAND, { path })
}

export function inspectGithubRepo(repo: string): Promise<GithubRepoInfo> {
  return invoke<GithubRepoInfo>(INSPECT_GITHUB_REPO_COMMAND, { repo })
}

export interface ProjectEdit {
  name: string
  symbol: string
  description: string
  color: string
  setupCommand: string
  teardownCommand?: string
  worktreeCopyPaths?: string
  worktreeCacheNode?: boolean
  worktreeCacheRust?: boolean
  verificationCommands?: string
  verificationMaxAttempts?: number
}

export function createProject(input: NewProjectInput): Promise<Project> {
  return invoke<Project>(CREATE_PROJECT_COMMAND, { input })
}

export function updateProject(id: number, input: ProjectEdit): Promise<Project> {
  return invoke<Project>(UPDATE_PROJECT_COMMAND, { id, input })
}

export function deleteProject(id: number): Promise<void> {
  return invoke<void>(DELETE_PROJECT_COMMAND, { id })
}

export interface ClearConversationScope {
  kind: 'all' | 'channel' | 'general' | 'thread' | 'triage'
  channelId?: number
  itemId?: string
  itemIds?: string[]
}

export function clearConversation(projectId: number, scope?: ClearConversationScope): Promise<void> {
  return invoke<void>(CLEAR_CONVERSATION_COMMAND, { projectId, scope: scope ?? null })
}

export function pinProject(id: number | null): Promise<void> {
  return invoke<void>(PIN_PROJECT_COMMAND, { id })
}

export interface PermissionRule {
  tool: string
  command: string
  createdAt: number
  lastUsedAt?: number | null
}

export interface ProjectInstructionsStatus {
  file: string
  chars: number
  limit: number
  truncated: boolean
  omittedSections: string[]
}

export function projectInstructionsStatus(projectId: number): Promise<ProjectInstructionsStatus[]> {
  return invoke<ProjectInstructionsStatus[]>(PROJECT_INSTRUCTIONS_STATUS_COMMAND, { projectId })
}

export function listPermissionRules(projectId: number): Promise<PermissionRule[]> {
  return invoke<PermissionRule[]>(LIST_PERMISSION_RULES_COMMAND, { projectId })
}

export function listPermissionResults(projectId: number): Promise<Omit<FeedPermissionResult, 'type'>[]> {
  return invoke<Omit<FeedPermissionResult, 'type'>[]>(LIST_PERMISSION_RESULTS_COMMAND, { projectId })
}

export function deletePermissionRule(projectId: number, rule: PermissionRule): Promise<void> {
  return invoke<void>(DELETE_PERMISSION_RULE_COMMAND, { projectId, tool: rule.tool, command: rule.command })
}

export interface ProjectFileEntry {
  path: string
  name: string
}

export function fetchProjectFiles(projectId: number, query?: string, limit?: number): Promise<ProjectFileEntry[]> {
  return invoke<ProjectFileEntry[]>('list_project_files', { projectId, query: query ?? null, limit: limit ?? null })
}

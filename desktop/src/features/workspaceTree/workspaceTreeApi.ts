import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export type WorkspaceGitFileStatus = 'modified' | 'added' | 'deleted' | 'renamed' | 'untracked'

export interface WorkspaceDirEntry {
  name: string
  relativePath: string
  isDir: boolean
}

export interface WorkspaceGitEntry {
  path: string
  status: WorkspaceGitFileStatus
}

export interface WorkspaceDiffTotals {
  additions: number
  deletions: number
}

export interface WorkspaceGitStatus {
  isGitRepo: boolean
  branch: string | null
  entries: WorkspaceGitEntry[]
  /** Só vem com `includeTotals`. */
  totals?: WorkspaceDiffTotals
}

export interface WorkspaceDiffLine {
  kind: 'add' | 'del' | 'ctx' | 'hunk'
  text: string
  oldLine: number | null
  newLine: number | null
}

export interface WorkspaceFileContent {
  relativePath: string
  absolutePath: string
  content: string
  previewMarkdown: string | null
  isBinary: boolean
  tooLarge: boolean
  compacted: boolean
  sizeBytes: number
  gitStatus: WorkspaceGitFileStatus | null
  diffLines: WorkspaceDiffLine[]
}

export function listWorkspaceDir(args: {
  projectId: number
  rootPath?: string | null
  relativePath?: string
  showHidden?: boolean
}): Promise<WorkspaceDirEntry[]> {
  return invoke<WorkspaceDirEntry[]>('list_workspace_dir', { args })
}

export interface WorkspaceSearchMatch {
  relativePath: string
  name: string
  matchKind: 'filename' | 'content'
  lineNumber: number | null
  snippet: string | null
}

export function searchWorkspaceFiles(args: {
  projectId: number
  rootPath?: string | null
  query: string
  maxResults?: number
}): Promise<WorkspaceSearchMatch[]> {
  return invoke<WorkspaceSearchMatch[]>('search_workspace_files', { args })
}

export function fetchWorkspaceGitStatus(args: {
  projectId: number
  rootPath?: string | null
  baseRef?: string | null
  targetRef?: string | null
  includeTotals?: boolean
}): Promise<WorkspaceGitStatus> {
  return invoke<WorkspaceGitStatus>('workspace_git_status', { args })
}

export function readWorkspaceFile(args: {
  projectId: number
  rootPath?: string | null
  relativePath: string
  baseRef?: string | null
  targetRef?: string | null
}): Promise<WorkspaceFileContent> {
  return invoke<WorkspaceFileContent>('read_workspace_file', { args })
}

export function writeWorkspaceFile(args: {
  projectId: number
  rootPath?: string | null
  relativePath: string
  content: string
}): Promise<void> {
  return invoke<void>('write_workspace_file', { args })
}

export function openWorkspaceFileExternal(args: {
  projectId: number
  rootPath?: string | null
  relativePath: string
}): Promise<void> {
  return invoke<void>('open_workspace_file', { args })
}

export function deleteWorkspaceFile(args: {
  projectId: number
  rootPath?: string | null
  relativePath: string
}): Promise<void> {
  return invoke<void>('delete_workspace_file', { args })
}

export function revealWorkspaceFile(args: {
  projectId: number
  rootPath?: string | null
  relativePath: string
}): Promise<void> {
  return invoke<void>('reveal_workspace_file', { args })
}

export interface GitLastCommit {
  sha: string
  shortSha: string
  summary: string
  timestamp: number
}

export interface GitRepoSummary {
  branch: string | null
  remote: string | null
  ahead: number
  behind: number
  lastCommit: GitLastCommit | null
}

export interface GitCommitNode {
  sha: string
  shortSha: string
  parents: string[]
  author: string
  timestamp: number
  refs: string[]
  summary: string
}

export interface GitCommitDiffResult {
  files: WorkspaceGitEntry[]
  diffLines: WorkspaceDiffLine[]
}

export function fetchGitRepoSummary(args: {
  projectId: number
  rootPath?: string | null
}): Promise<GitRepoSummary> {
  return invoke<GitRepoSummary>('git_repo_summary', { args })
}

export function commitGitFiles(args: {
  projectId: number
  rootPath?: string | null
  paths: string[]
  summary: string
  description?: string | null
}): Promise<GitLastCommit> {
  return invoke<GitLastCommit>('git_commit_files', { args })
}

export function undoLastGitCommit(args: {
  projectId: number
  rootPath?: string | null
}): Promise<void> {
  return invoke<void>('git_undo_last_commit', { args })
}

export function syncGitAction(args: {
  projectId: number
  rootPath?: string | null
  action: 'fetch' | 'pull' | 'push'
}): Promise<string> {
  return invoke<string>('git_sync_action', { args })
}

export type GitSyncStage = 'connecting' | 'counting' | 'compressing' | 'writing' | 'receiving' | 'resolving' | 'remote'

export interface GitSyncProgress {
  projectId: number
  rootPath: string | null
  action: 'fetch' | 'pull' | 'push'
  stage: GitSyncStage
  percent: number | null
  remote: string | null
}

export function listenGitSyncProgress(handler: (progress: GitSyncProgress) => void): Promise<UnlistenFn> {
  return listen<GitSyncProgress>('git:sync-progress', (event) => handler(event.payload))
}

export function checkoutGitBranch(args: {
  projectId: number
  rootPath?: string | null
  branch: string
}): Promise<void> {
  return invoke<void>('git_checkout_branch', { args })
}

export function fetchGitCommitHistory(args: {
  projectId: number
  rootPath?: string | null
  limit?: number
}): Promise<GitCommitNode[]> {
  return invoke<GitCommitNode[]>('git_commit_history', { args })
}

export function fetchGitCommitFilesDiff(args: {
  projectId: number
  rootPath?: string | null
  sha: string
  relativePath?: string | null
}): Promise<GitCommitDiffResult> {
  return invoke<GitCommitDiffResult>('git_commit_files_diff', { args })
}

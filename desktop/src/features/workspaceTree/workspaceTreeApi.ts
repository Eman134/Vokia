import { invoke } from '@tauri-apps/api/core'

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

export interface WorkspaceGitStatus {
  isGitRepo: boolean
  branch: string | null
  entries: WorkspaceGitEntry[]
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

export function fetchWorkspaceGitStatus(args: {
  projectId: number
  rootPath?: string | null
}): Promise<WorkspaceGitStatus> {
  return invoke<WorkspaceGitStatus>('workspace_git_status', { args })
}

export function readWorkspaceFile(args: {
  projectId: number
  rootPath?: string | null
  relativePath: string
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

export function revealWorkspaceFile(args: {
  projectId: number
  rootPath?: string | null
  relativePath: string
}): Promise<void> {
  return invoke<void>('reveal_workspace_file', { args })
}

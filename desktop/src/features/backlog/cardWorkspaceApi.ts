import { invoke } from '@tauri-apps/api/core'
import type { BacklogItem, WorkspaceMode } from './backlogTypes'

const CARD_WORKSPACE_OPTIONS_COMMAND = 'card_workspace_options'
const LIST_GITHUB_ITEMS_COMMAND = 'list_github_items'
const FETCH_GITHUB_ITEM_COMMAND = 'fetch_github_item'
const SET_ITEM_WORKSPACE_MODE_COMMAND = 'set_item_workspace_mode'
const PREPARE_ITEM_WORKSPACE_COMMAND = 'prepare_item_workspace'
const CREATE_PROJECT_WORKTREE_COMMAND = 'create_project_worktree'

export type GithubItemKind = 'issue' | 'pr'

export interface GithubItem {
  kind: GithubItemKind
  number: number
  title: string
  url: string
  state: string
  labels: string[]
  author: string | null
  body?: string
  headBranch?: string
  isDraft: boolean
  suggestedBranch: string
}

export interface BranchOption {
  name: string
  remote: boolean
  current: boolean
}

export interface WorktreeEntry {
  path: string
  branch: string | null
  head: string
  isMain: boolean
  current: boolean
  dirty: boolean
  itemId: string | null
}

export interface CardWorkspaceOptions {
  isGitRepo: boolean
  canBranch: boolean
  currentBranch: string | null
  githubRepo: string | null
  ghInstalled: boolean
  branches: BranchOption[]
  worktrees: WorktreeEntry[]
  worktreeInclude: string[]
}

export interface CardWorkspaceInput {
  mode: WorkspaceMode
  baseRef?: string
  branch?: string
  useExistingBranch?: boolean
  pullRequest?: number
  copyFrom?: { itemId?: string; includeChanges: boolean }
}

const workspaceOptionsCache = new Map<number, CardWorkspaceOptions>()

export function getCachedCardWorkspaceOptions(projectId: number): CardWorkspaceOptions | null {
  return workspaceOptionsCache.get(projectId) ?? null
}

export async function fetchCardWorkspaceOptions(projectId: number): Promise<CardWorkspaceOptions> {
  const options = await invoke<CardWorkspaceOptions>(CARD_WORKSPACE_OPTIONS_COMMAND, { projectId })
  workspaceOptionsCache.set(projectId, options)
  return options
}

export function listGithubItems(projectId: number, kind: GithubItemKind, search: string): Promise<GithubItem[]> {
  return invoke<GithubItem[]>(LIST_GITHUB_ITEMS_COMMAND, { projectId, kind, search: search.trim() || null })
}

export function fetchGithubItem(projectId: number, reference: string): Promise<GithubItem> {
  return invoke<GithubItem>(FETCH_GITHUB_ITEM_COMMAND, { projectId, reference })
}

export function setItemWorkspaceMode(projectId: number, itemId: string, mode: WorkspaceMode): Promise<void> {
  return invoke<void>(SET_ITEM_WORKSPACE_MODE_COMMAND, { projectId, itemId, mode })
}

export interface CreatedProjectWorktree {
  path: string
  branch: string
  baseRef: string | null
}

export function prepareItemWorkspace(projectId: number, itemId: string, workspace: CardWorkspaceInput): Promise<BacklogItem> {
  return invoke<BacklogItem>(PREPARE_ITEM_WORKSPACE_COMMAND, { projectId, itemId, workspace })
}

export function createProjectWorktree(
  projectId: number,
  options?: { baseRef?: string | null; branch?: string | null; name?: string | null; useExistingBranch?: boolean },
): Promise<CreatedProjectWorktree> {
  return invoke<CreatedProjectWorktree>(CREATE_PROJECT_WORKTREE_COMMAND, {
    projectId,
    baseRef: options?.baseRef?.trim() || null,
    branch: options?.branch?.trim() || null,
    name: options?.name?.trim() || null,
    useExistingBranch: options?.useExistingBranch ?? false,
  })
}

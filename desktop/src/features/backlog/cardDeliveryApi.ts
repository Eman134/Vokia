import { invoke } from '@tauri-apps/api/core'
import { reactive } from 'vue'

export type DiffScope = 'last_turn' | 'card' | 'branch_vs_main'

export interface CardDiffFile {
  path: string
  additions: number
  deletions: number
  patch: string
}

export interface CardDiffReport {
  scope: DiffScope
  files: CardDiffFile[]
  totalAdditions: number
  totalDeletions: number
  baseRef: string
  headRef: string
  hasWorktree: boolean
  reason: string | null
}

export interface DiffLineComment {
  path: string
  line: number
  text: string
}

export type PrState = 'open' | 'merged' | 'closed'
export type CiStatus = 'none' | 'running' | 'passed' | 'failed'

export interface PrStatusReport {
  ghAvailable: boolean
  ghAuthenticated: boolean
  ghReason: string | null
  prNumber: number | null
  prUrl: string | null
  prState: PrState | null
  ciStatus: CiStatus
  ciSummary: string | null
  hasConflicts: boolean
  reviewCommentsCount: number
}

export interface CardGitStatus {
  branch: string | null
  additions: number
  deletions: number
  hasWorktree: boolean
  prNumber: number | null
  prUrl: string | null
  prState: PrState | null
  ciStatus: CiStatus
}

const gitStatusCache = reactive<Record<string, CardGitStatus>>({})
const gitStatusInflight = new Map<string, Promise<CardGitStatus | null>>()

function statusKey(projectId: number, itemId: string): string {
  return `${projectId}:${itemId}`
}

export function cachedCardGitStatus(projectId: number, itemId: string): CardGitStatus | null {
  return gitStatusCache[statusKey(projectId, itemId)] ?? null
}

export async function loadCardGitStatus(
  projectId: number,
  itemId: string,
  force = false,
): Promise<CardGitStatus | null> {
  const key = statusKey(projectId, itemId)
  if (!force && gitStatusCache[key]) {
    return gitStatusCache[key]
  }
  const existing = gitStatusInflight.get(key)
  if (existing) {
    return existing
  }
  const promise = invoke<CardGitStatus>('get_card_git_status', { projectId, itemId })
    .then((status) => {
      gitStatusCache[key] = status
      return status
    })
    .catch(() => gitStatusCache[key] ?? null)
    .finally(() => {
      gitStatusInflight.delete(key)
    })
  gitStatusInflight.set(key, promise)
  return promise
}

export function getCardDiff(
  projectId: number,
  itemId: string,
  scope: DiffScope,
): Promise<CardDiffReport> {
  return invoke<CardDiffReport>('get_card_diff', { projectId, itemId, scope })
}

export function returnCardWithComments(
  projectId: number,
  itemId: string,
  comments: DiffLineComment[],
  summary?: string,
): Promise<string> {
  return invoke<string>('return_card_with_comments', {
    projectId,
    itemId,
    comments,
    summary: summary ?? null,
  })
}

export function acceptCardReview(projectId: number, itemId: string): Promise<void> {
  return invoke<void>('accept_card_review', { projectId, itemId })
}

export function openCardPr(projectId: number, itemId: string): Promise<PrStatusReport> {
  return invoke<PrStatusReport>('open_card_pr', { projectId, itemId })
}

export function checkCardPr(projectId: number, itemId: string): Promise<PrStatusReport> {
  return invoke<PrStatusReport>('check_card_pr', { projectId, itemId })
}

import type { BacklogItem } from '../backlog/backlogTypes'
import type { ConversationScreen } from '../team/timeline'

export interface WorkspaceWorktreeOption {
  path: string
  itemId: string
  publicId: string | null
  title: string
  branch: string | null
  isCurrentThread: boolean
  isChildOfCurrentThread: boolean
  lastActivityAt: number
}

export type WorkspaceScopeSelection =
  | { kind: 'auto' }
  | { kind: 'project' }
  | { kind: 'worktree'; path: string }

const PATH_SEPARATOR = /[\\/]/

export function worktreeFolderName(path: string): string {
  return path.split(PATH_SEPARATOR).filter(Boolean).pop() ?? path
}

export function screenThreadContext(screen: ConversationScreen): {
  itemId: string | null
  parentId: string | null
} {
  if (screen.kind === 'thread') {
    return {
      itemId: screen.subItemId ?? screen.itemId,
      parentId: screen.itemId,
    }
  }
  if (screen.kind === 'copy') {
    return {
      itemId: screen.itemId ?? null,
      parentId: null,
    }
  }
  return { itemId: null, parentId: null }
}

function optionPriority(option: WorkspaceWorktreeOption): number {
  if (option.isCurrentThread) return 2
  if (option.isChildOfCurrentThread) return 1
  return 0
}

export function buildWorktreeOptions(
  items: readonly Pick<
    BacklogItem,
    'id' | 'publicId' | 'title' | 'parent' | 'branch' | 'worktreePath' | 'lastActivityAt'
  >[],
  projectRoot: string,
  screen: ConversationScreen,
): WorkspaceWorktreeOption[] {
  const normalizedProjectRoot = projectRoot.trim()
  const { itemId: currentItemId, parentId } = screenThreadContext(screen)
  const byPath = new Map<string, WorkspaceWorktreeOption>()

  for (const item of items) {
    const wt = item.worktreePath?.trim()
    if (!wt || wt === normalizedProjectRoot) continue

    const isCurrentThread = currentItemId !== null && item.id === currentItemId
    const isChildOfCurrentThread = !isCurrentThread && parentId !== null && item.parent === parentId
    const candidate: WorkspaceWorktreeOption = {
      path: wt,
      itemId: item.id,
      publicId: item.publicId?.trim() || null,
      title: item.title,
      branch: item.branch?.trim() || null,
      isCurrentThread,
      isChildOfCurrentThread,
      lastActivityAt: item.lastActivityAt ?? 0,
    }

    const existing = byPath.get(wt)
    if (!existing) {
      byPath.set(wt, candidate)
      continue
    }

    const candidatePriority = optionPriority(candidate)
    const existingPriority = optionPriority(existing)
    if (
      candidatePriority > existingPriority ||
      (candidatePriority === existingPriority && candidate.lastActivityAt > existing.lastActivityAt)
    ) {
      byPath.set(wt, candidate)
    }
  }

  return Array.from(byPath.values()).sort((a, b) => {
    const priorityDiff = optionPriority(b) - optionPriority(a)
    if (priorityDiff !== 0) return priorityDiff
    const activityDiff = b.lastActivityAt - a.lastActivityAt
    if (activityDiff !== 0) return activityDiff
    return a.title.localeCompare(b.title)
  })
}

export function resolveActiveWorktree(
  options: readonly WorkspaceWorktreeOption[],
  selection: WorkspaceScopeSelection,
): WorkspaceWorktreeOption | null {
  if (selection.kind === 'project') return null
  if (selection.kind === 'worktree') {
    const found = options.find((opt) => opt.path === selection.path)
    if (found) return found
  }
  return options.find((opt) => opt.isCurrentThread) ?? null
}

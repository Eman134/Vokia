import type { BacklogLink, WorkspaceMode } from './backlogTypes'
import type { ProjectCardSettings } from './issueSyncApi'
import type { CardWorkspaceInput, CardWorkspaceOptions, GithubItem, WorktreeEntry } from './cardWorkspaceApi'

export type WorkspaceStart = 'ref' | 'worktree'
export type BranchChoice = 'new' | 'existing'

export interface WorkspaceForm {
  mode: WorkspaceMode
  start: WorkspaceStart
  baseRef: string
  copyFromPath: string
  includeChanges: boolean
  branchChoice: BranchChoice
  branch: string
}

// O padrão do projeto pré-preenche o formulário; o usuário ainda pode trocar tudo no card.
export function emptyWorkspaceForm(
  options: CardWorkspaceOptions | null,
  defaults: ProjectCardSettings | null = null,
): WorkspaceForm {
  return {
    mode: defaults?.defaultWorkspaceMode ?? 'auto',
    start: 'ref',
    baseRef: defaults?.defaultBaseRef ?? options?.currentBranch ?? '',
    copyFromPath: options?.worktrees.find((entry) => entry.isMain)?.path ?? '',
    includeChanges: true,
    branchChoice: 'new',
    branch: '',
  }
}

// Só o checkout principal e worktrees de cards podem ser origem: é o que o backend sabe resolver.
export function copyableWorktrees(options: CardWorkspaceOptions | null): WorktreeEntry[] {
  return options?.worktrees.filter((entry) => entry.isMain || entry.itemId) ?? []
}

function trimmed(value: string): string | undefined {
  const text = value.trim()
  return text === '' ? undefined : text
}

export function workspaceFormError(form: WorkspaceForm, pullRequest: GithubItem | null): 'missingBase' | 'missingSource' | null {
  if (form.mode !== 'worktree' || pullRequest) return null
  if (form.start === 'worktree') return form.copyFromPath ? null : 'missingSource'
  return form.branchChoice === 'existing' && !trimmed(form.baseRef) ? 'missingBase' : null
}

export function toWorkspaceInput(
  form: WorkspaceForm,
  options: CardWorkspaceOptions | null,
  pullRequest: GithubItem | null,
): CardWorkspaceInput {
  if (form.mode !== 'worktree') return { mode: form.mode }
  const branch = trimmed(form.branch)
  if (pullRequest) return { mode: 'worktree', pullRequest: pullRequest.number, branch }
  if (form.start === 'worktree') {
    const source = copyableWorktrees(options).find((entry) => entry.path === form.copyFromPath)
    return {
      mode: 'worktree',
      branch,
      copyFrom: { itemId: source?.isMain ? undefined : (source?.itemId ?? undefined), includeChanges: form.includeChanges },
    }
  }
  if (form.branchChoice === 'existing') {
    return { mode: 'worktree', useExistingBranch: true, branch: trimmed(form.baseRef) }
  }
  return { mode: 'worktree', baseRef: trimmed(form.baseRef), branch }
}

export function githubItemLink(item: GithubItem): BacklogLink {
  return {
    id: `${item.kind}:${item.number}`,
    label: `#${item.number} ${item.title}`,
    kind: item.kind,
    url: item.url,
  }
}

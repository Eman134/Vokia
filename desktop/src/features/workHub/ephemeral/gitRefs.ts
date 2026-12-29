import type { CardWorkspaceOptions, WorktreeEntry } from '../../backlog/cardWorkspaceApi'

export interface SelectedGitRef {
  label: string
  path: string | null
  kind: 'current' | 'worktree' | 'branch' | 'remote'
  // Ref que o git aceita como ponto de partida; o rótulo de um worktree sem branch pode ser o id do card.
  base: string
}

type GitRefSource = Pick<CardWorkspaceOptions, 'isGitRepo' | 'currentBranch' | 'worktrees' | 'branches'>

const SHORT_SHA_LENGTH = 7

function currentRef(source: GitRefSource): SelectedGitRef | null {
  const head = source.worktrees.find((entry) => entry.current)?.head.slice(0, SHORT_SHA_LENGTH)
  const label = source.currentBranch ?? head
  return label ? { label, path: null, kind: 'current', base: label } : null
}

function worktreeRef(entry: WorktreeEntry): SelectedGitRef {
  const head = entry.head.slice(0, SHORT_SHA_LENGTH)
  return { label: entry.branch || entry.itemId || head, path: entry.path, kind: 'worktree', base: entry.branch || head }
}

export function buildGitRefs(source: GitRefSource | null): SelectedGitRef[] {
  if (!source?.isGitRepo) return []
  const current = currentRef(source)
  const linked = source.worktrees.filter((entry) => !entry.current)
  // Branch com checkout em algum worktree só é alcançável por ele.
  const checkedOut = new Set([source.currentBranch, ...linked.map((entry) => entry.branch)])
  const branches = source.branches
    .filter((branch) => branch.remote || !checkedOut.has(branch.name))
    .map((branch): SelectedGitRef => ({ label: branch.name, path: null, kind: branch.remote ? 'remote' : 'branch', base: branch.name }))
  return [...(current ? [current] : []), ...linked.map(worktreeRef), ...branches]
}

// A criação devolve o caminho com "\" e o git lista com "/".
const samePath = (left: string | null, right: string | null): boolean => left?.replace(/\\/g, '/') === right?.replace(/\\/g, '/')

// Depois de recarregar, a escolha segue o mesmo lugar no git; o que sumiu volta para o checkout atual.
export function reconcileSelection(selection: SelectedGitRef | null, refs: SelectedGitRef[]): SelectedGitRef | null {
  const current = refs.find((ref) => ref.kind === 'current') ?? null
  if (selection?.kind !== 'worktree') return current
  const worktrees = refs.filter((ref) => ref.kind === 'worktree')
  const sameFolder = worktrees.find((ref) => samePath(ref.path, selection.path))
  const moved = worktrees.find((ref) => ref.label === selection.label)
  return sameFolder ?? moved ?? current
}

// Onde a escolha já tem pasta é só selecionar; senão, a branch a abrir num worktree novo.
export type BranchCheckout = { ref: SelectedGitRef } | { branch: string }

export function branchCheckout(item: SelectedGitRef, refs: SelectedGitRef[]): BranchCheckout {
  if (item.kind === 'current' || item.kind === 'worktree') return { ref: item }
  if (item.kind === 'branch') return { branch: item.label }
  // "origin/x" com "x" local usa a local, onde quer que ela esteja.
  const local = item.label.slice(item.label.indexOf('/') + 1)
  const existing = refs.find((ref) => ref.kind !== 'remote' && ref.label === local)
  return existing ? branchCheckout(existing, refs) : { branch: item.label }
}

export function isSameRef(left: SelectedGitRef | null, right: SelectedGitRef | null): boolean {
  return left?.kind === right?.kind && left?.label === right?.label && left?.path === right?.path
}

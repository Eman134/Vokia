// Lista e seleção do seletor de branch/worktree a partir do que o git devolve.
// Falhas possíveis: branch de worktree repetida; checkout atual listado como worktree; HEAD destacado sem item atual;
// base que não é ref do git; seleção perdida ou presa a algo que sumiu; rótulo velho após renomear ou trocar de branch;
// caminho com "\" (criação) diferente do caminho com "/" (listagem).
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { branchCheckout, buildGitRefs, reconcileSelection } = jiti('../src/features/workHub/ephemeral/gitRefs.ts')

const HEAD = '08719fb6203888744c30809a70baa0b6cc1d4ac4'
const SHORT = HEAD.slice(0, 7)

const worktree = (path, branch, extra = {}) => ({ path, branch, head: HEAD, isMain: false, current: false, dirty: false, itemId: null, ...extra })
const local = (name) => ({ name, remote: false, current: false })
const options = ({ currentBranch = 'develop', worktrees = [], branches = [] } = {}) => ({
  isGitRepo: true,
  currentBranch,
  worktrees: [worktree('C:/repo', currentBranch, { isMain: true, current: true }), ...worktrees],
  branches: [...(currentBranch ? [local(currentBranch)] : []), ...branches],
})
const summary = (refs) => refs.map((ref) => `${ref.kind}:${ref.label}`)
const find = (refs, kind, label) => refs.find((ref) => ref.kind === kind && ref.label === label)

test('branch com worktree aparece uma vez, como worktree, e as demais seguem como branch e remote', () => {
  const refs = buildGitRefs(options({
    worktrees: [worktree('C:/repo-wt-linux', 'feat/linux-build')],
    branches: [local('feat/linux-build'), local('main'), { name: 'origin/main', remote: true, current: false }],
  }))
  assert.deepEqual(summary(refs), ['current:develop', 'worktree:feat/linux-build', 'branch:main', 'remote:origin/main'])
})

test('HEAD destacado mostra o commit como atual e worktrees destacados usam o commit como base', () => {
  const refs = buildGitRefs(options({ currentBranch: null, worktrees: [worktree('C:/qa', null), worktree('C:/card', null, { itemId: 'T9' })] }))
  assert.deepEqual(summary(refs), [`current:${SHORT}`, `worktree:${SHORT}`, 'worktree:T9'])
  assert.deepEqual(refs.map((ref) => ref.base), [SHORT, SHORT, SHORT])
})

test('projeto num worktree ligado lista o checkout principal e não lista a si mesmo', () => {
  const refs = buildGitRefs({
    isGitRepo: true,
    currentBranch: 'feat/x',
    worktrees: [worktree('C:/repo', 'develop', { isMain: true }), worktree('C:/repo-x', 'feat/x', { current: true })],
    branches: [local('develop'), local('feat/x')],
  })
  assert.deepEqual(summary(refs), ['current:feat/x', 'worktree:develop'])
})

test('sem repositório git não há refs', () => {
  assert.deepEqual(buildGitRefs({ isGitRepo: false, currentBranch: null, worktrees: [], branches: [] }), [])
  assert.deepEqual(buildGitRefs(null), [])
})

test('sem escolha, ou na branch atual, a seleção acompanha o checkout', () => {
  const before = find(buildGitRefs(options()), 'current', 'develop')
  const after = buildGitRefs(options({ currentBranch: 'main' }))
  assert.equal(reconcileSelection(before, after).label, 'main')
  assert.equal(reconcileSelection(null, after).label, 'main')
})

test('worktree criado pelo seletor continua escolhido apesar das barras do caminho', () => {
  const chosen = { kind: 'worktree', label: 'feat/a', path: 'C:\\wt\\a', base: 'feat/a' }
  const refs = buildGitRefs(options({ worktrees: [worktree('C:/wt/a', 'feat/a')] }))
  assert.equal(reconcileSelection(chosen, refs), find(refs, 'worktree', 'feat/a'))
})

test('worktree escolhido acompanha troca de branch e mudança de pasta', () => {
  const chosen = find(buildGitRefs(options({ worktrees: [worktree('C:/wt/a', 'feat/a')] })), 'worktree', 'feat/a')
  const renamed = buildGitRefs(options({ worktrees: [worktree('C:/wt/a', 'feat/b')] }))
  assert.equal(reconcileSelection(chosen, renamed).label, 'feat/b')
  const moved = buildGitRefs(options({ worktrees: [worktree('C:/wt/z', 'feat/a')] }))
  assert.equal(reconcileSelection(chosen, moved).path, 'C:/wt/z')
})

test('worktree removido devolve a seleção à branch atual', () => {
  const full = buildGitRefs(options({ worktrees: [worktree('C:/wt/a', 'feat/a')] }))
  const empty = buildGitRefs(options())
  assert.equal(reconcileSelection(find(full, 'worktree', 'feat/a'), empty).kind, 'current')
})

test('branch local ou só remota pede um worktree; o que já tem pasta é só selecionado', () => {
  const remote = (name) => ({ name, remote: true, current: false })
  const refs = buildGitRefs(options({
    worktrees: [worktree('C:/wt/a', 'feat/a')],
    branches: [local('main'), remote('origin/main'), remote('origin/develop'), remote('origin/feat/a'), remote('origin/feat/nova')],
  }))
  const checkout = (kind, label) => branchCheckout(find(refs, kind, label), refs)
  assert.deepEqual(checkout('branch', 'main'), { branch: 'main' })
  assert.deepEqual(checkout('remote', 'origin/feat/nova'), { branch: 'origin/feat/nova' })
  assert.deepEqual(checkout('remote', 'origin/main'), { branch: 'main' })
  assert.deepEqual(checkout('remote', 'origin/develop'), { ref: find(refs, 'current', 'develop') })
  assert.deepEqual(checkout('remote', 'origin/feat/a'), { ref: find(refs, 'worktree', 'feat/a') })
  assert.deepEqual(checkout('worktree', 'feat/a'), { ref: find(refs, 'worktree', 'feat/a') })
})

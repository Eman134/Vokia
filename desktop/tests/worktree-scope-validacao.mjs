import assert from 'node:assert/strict'
import test from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)

const {
  buildWorktreeOptions,
  resolveActiveWorktree,
  screenThreadContext,
  worktreeFolderName,
} = jiti('../src/features/workspaceTree/worktreeScope.ts')

const PROJECT_ROOT = 'C:/repo/vokia'

const ITEMS = [
  {
    id: 'item-1',
    publicId: 'VOK-1',
    title: 'Main project task',
    parent: undefined,
    branch: 'develop',
    worktreePath: PROJECT_ROOT,
    lastActivityAt: 100,
  },
  {
    id: 'item-2',
    publicId: 'VOK-2',
    title: 'Auth refactor',
    parent: undefined,
    branch: 'feat/auth',
    worktreePath: 'C:/worktrees/vok-2',
    lastActivityAt: 200,
  },
  {
    id: 'item-3',
    publicId: 'VOK-3',
    title: 'Subtask login UI',
    parent: 'item-2',
    branch: 'feat/login-ui',
    worktreePath: 'C:/worktrees/vok-3',
    lastActivityAt: 150,
  },
  {
    id: 'item-4',
    publicId: 'VOK-4',
    title: 'Billing sync',
    parent: undefined,
    branch: 'feat/billing',
    worktreePath: 'C:/worktrees/vok-4',
    lastActivityAt: 350,
  },
  {
    id: 'item-5',
    publicId: 'VOK-5',
    title: 'Shared worktree item',
    parent: undefined,
    branch: 'feat/billing',
    worktreePath: 'C:/worktrees/vok-4',
    lastActivityAt: 300,
  },
  {
    id: 'item-6',
    publicId: 'VOK-6',
    title: 'No worktree task',
    parent: undefined,
    branch: null,
    worktreePath: null,
    lastActivityAt: 500,
  },
]

test('buildWorktreeOptions excludes project root and empty worktrees, and deduplicates by path', () => {
  const options = buildWorktreeOptions(ITEMS, PROJECT_ROOT, { kind: 'all' })
  assert.equal(options.length, 3)
  assert.deepEqual(
    options.map((o) => o.itemId),
    ['item-4', 'item-2', 'item-3'],
  )
})

test('buildWorktreeOptions prioritizes current thread and its subthreads first', () => {
  const options = buildWorktreeOptions(ITEMS, PROJECT_ROOT, {
    kind: 'thread',
    itemId: 'item-2',
  })
  assert.deepEqual(
    options.map((o) => ({
      itemId: o.itemId,
      isCurrent: o.isCurrentThread,
      isChild: o.isChildOfCurrentThread,
    })),
    [
      { itemId: 'item-2', isCurrent: true, isChild: false },
      { itemId: 'item-3', isCurrent: false, isChild: true },
      { itemId: 'item-4', isCurrent: false, isChild: false },
    ],
  )
})

test('buildWorktreeOptions prioritizes subItemId when viewing a subthread', () => {
  const options = buildWorktreeOptions(ITEMS, PROJECT_ROOT, {
    kind: 'thread',
    itemId: 'item-2',
    subItemId: 'item-3',
  })
  assert.equal(options[0]?.itemId, 'item-3')
  assert.equal(options[0]?.isCurrentThread, true)
})

test('resolveActiveWorktree handles auto, explicit project, explicit worktree, and removed fallback', () => {
  const options = buildWorktreeOptions(ITEMS, PROJECT_ROOT, {
    kind: 'thread',
    itemId: 'item-2',
  })

  assert.equal(resolveActiveWorktree(options, { kind: 'auto' })?.itemId, 'item-2')
  assert.equal(resolveActiveWorktree(options, { kind: 'project' }), null)
  assert.equal(
    resolveActiveWorktree(options, { kind: 'worktree', path: 'C:/worktrees/vok-4' })?.itemId,
    'item-4',
  )
  assert.equal(
    resolveActiveWorktree(options, { kind: 'worktree', path: 'C:/worktrees/removed' })?.itemId,
    'item-2',
  )

  const outsideThreadOptions = buildWorktreeOptions(ITEMS, PROJECT_ROOT, { kind: 'all' })
  assert.equal(resolveActiveWorktree(outsideThreadOptions, { kind: 'auto' }), null)
  assert.equal(
    resolveActiveWorktree(outsideThreadOptions, { kind: 'worktree', path: 'C:/worktrees/vok-4' })?.itemId,
    'item-4',
  )
})

test('worktreeFolderName extracts trailing folder segment across separators', () => {
  assert.equal(worktreeFolderName('C:\\worktrees\\vok-2\\'), 'vok-2')
  assert.equal(worktreeFolderName('/tmp/worktrees/vok-3'), 'vok-3')
})

test('buildWorktreeOptions merges standalone git worktrees and deduplicates across path formats', () => {
  const gitWorktrees = [
    { path: 'c:\\repo\\vokia', branch: 'develop', isMain: true, itemId: null },
    { path: 'C:\\worktrees\\vok-2', branch: 'feat/auth', isMain: false, itemId: 'item-2' },
    { path: 'C:/worktrees/manual-hotfix', branch: 'fix/urgent', isMain: false, itemId: null },
  ]
  const options = buildWorktreeOptions(ITEMS, PROJECT_ROOT, { kind: 'all' }, gitWorktrees)
  assert.equal(options.length, 4)
  const standalone = options.find((o) => o.path === 'C:/worktrees/manual-hotfix')
  assert.ok(standalone)
  assert.equal(standalone.title, 'manual-hotfix')
  assert.equal(standalone.branch, 'fix/urgent')
  assert.equal(standalone.publicId, null)

  // Deduplicated despite backslash/casing difference; keeps backlog item metadata.
  const matched = options.filter((o) => o.branch === 'feat/auth')
  assert.equal(matched.length, 1)
  assert.equal(matched[0]?.publicId, 'VOK-2')

  // resolveActiveWorktree matches across Windows separator/casing differences.
  assert.equal(
    resolveActiveWorktree(options, { kind: 'worktree', path: 'c:\\worktrees\\manual-hotfix\\' })?.branch,
    'fix/urgent',
  )
})

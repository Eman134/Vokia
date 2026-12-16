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

test('screenThreadContext supports copy screens linked to an item', () => {
  assert.deepEqual(
    screenThreadContext({
      kind: 'copy',
      copyId: 'dev-1',
      baseAgent: 'dev',
      number: 1,
      itemId: 'item-4',
    }),
    { itemId: 'item-4', parentId: null },
  )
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

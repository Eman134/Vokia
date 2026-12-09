import test from 'node:test'
import assert from 'node:assert/strict'
import {
  COLLISION_GAP,
  computeFitCamera,
  DEFAULT_TASK_H,
  DEFAULT_TASK_W,
  DEFAULT_TERM_H,
  DEFAULT_TERM_W,
  isCanvasVisibleTask,
  matchesCanvasSearch,
  rectsOverlap,
  resolveTaskPositions,
  resolveTerminalRects,
} from '../src/features/terminal-canvas/canvasLayout.ts'

test('isCanvasVisibleTask inclui apenas Ready, In progress e In review sem parent', () => {
  assert.equal(isCanvasVisibleTask({ column: 'Ready' }), true)
  assert.equal(isCanvasVisibleTask({ column: 'In progress' }), true)
  assert.equal(isCanvasVisibleTask({ column: 'In review' }), true)
  assert.equal(isCanvasVisibleTask({ column: 'Done' }), false)
  assert.equal(isCanvasVisibleTask({ column: 'Backlog' }), false)
  assert.equal(isCanvasVisibleTask({ column: undefined }), false)
  assert.equal(isCanvasVisibleTask({ column: 'In progress', parent: 'item-1' }), false)
})

test('matchesCanvasSearch busca por título, id, publicId e agente ignorando acentos e caixa', () => {
  const item = {
    id: 'item-42',
    publicId: 'VOK-42',
    title: 'Implementar Autenticação OAuth',
    description: 'Fluxo de login',
    column: 'In progress',
  }
  assert.equal(matchesCanvasSearch(item, ['Vexa'], ''), true)
  assert.equal(matchesCanvasSearch(item, ['Vexa'], 'autenticacao'), true)
  assert.equal(matchesCanvasSearch(item, ['Vexa'], 'vok-42'), true)
  assert.equal(matchesCanvasSearch(item, ['Vexa'], 'item-42'), true)
  assert.equal(matchesCanvasSearch(item, ['Vexa'], 'vexa'), true)
  assert.equal(matchesCanvasSearch(item, ['Vexa'], 'inexistente'), false)
})

test('resolveTaskPositions garante espaçamento e zero colisões mesmo com posições salvas sobrepostas', () => {
  const ids = ['t1', 't2', 't3', 't4']
  const saved = {
    t1: { x: 100, y: 150 },
    t2: { x: 120, y: 170 },
  }
  const positions = resolveTaskPositions(ids, saved)
  const rects = ids.map((id) => ({
    x: positions[id].x,
    y: positions[id].y,
    w: DEFAULT_TASK_W,
    h: DEFAULT_TASK_H,
  }))

  for (let i = 0; i < rects.length; i += 1) {
    for (let j = i + 1; j < rects.length; j += 1) {
      assert.equal(
        rectsOverlap(rects[i], rects[j], COLLISION_GAP),
        false,
        `tasks ${ids[i]} e ${ids[j]} não devem colidir`,
      )
    }
  }
})

test('resolveTerminalRects abre terminais sem colidir com tasks nem com outros terminais', () => {
  const taskPositions = resolveTaskPositions(['t1', 't2', 't3'], {})
  const placements = [
    { key: 't1:a1', taskPos: taskPositions.t1, agentIndex: 0, agentCount: 2 },
    { key: 't1:a2', taskPos: taskPositions.t1, agentIndex: 1, agentCount: 2 },
    { key: 't2:a1', taskPos: taskPositions.t2, agentIndex: 0, agentCount: 1 },
  ]
  const resolved = resolveTerminalRects(taskPositions, placements, {})

  const allRects = [
    ...Object.entries(taskPositions).map(([id, pos]) => ({
      id,
      x: pos.x,
      y: pos.y,
      w: DEFAULT_TASK_W,
      h: DEFAULT_TASK_H,
    })),
    ...Object.entries(resolved).map(([id, rect]) => ({ id, ...rect })),
  ]

  for (let i = 0; i < allRects.length; i += 1) {
    for (let j = i + 1; j < allRects.length; j += 1) {
      assert.equal(
        rectsOverlap(allRects[i], allRects[j], COLLISION_GAP),
        false,
        `elementos ${allRects[i].id} e ${allRects[j].id} não devem colidir`,
      )
    }
  }
})

test('resolveTerminalRects atualiza tamanho padrão legado quando não houve redimensionamento manual', () => {
  const taskPositions = resolveTaskPositions(['t1'], {})
  const resolved = resolveTerminalRects(
    taskPositions,
    [{ key: 't1:a1', taskPos: taskPositions.t1, agentIndex: 0, agentCount: 1 }],
    {
      't1:a1': { x: 100, y: 600, w: 416, h: 306 },
    },
  )
  assert.equal(resolved['t1:a1'].w, DEFAULT_TERM_W)
  assert.equal(resolved['t1:a1'].h, DEFAULT_TERM_H)

  const custom = resolveTerminalRects(
    taskPositions,
    [{ key: 't1:a1', taskPos: taskPositions.t1, agentIndex: 0, agentCount: 1 }],
    {
      't1:a1': { x: 100, y: 600, w: 416, h: 306, customSize: true },
    },
  )
  assert.equal(custom['t1:a1'].w, 416)
  assert.equal(custom['t1:a1'].h, 306)
})

test('computeFitCamera calcula enquadramento respeitando limites de escala', () => {
  const cam = computeFitCamera(
    [
      { x: 64, y: 136, w: DEFAULT_TASK_W, h: DEFAULT_TASK_H },
      { x: 64, y: 520, w: DEFAULT_TERM_W, h: DEFAULT_TERM_H },
    ],
    { viewportW: 1600, viewportH: 960, minScale: 0.4, maxAutoScale: 1.15 },
  )
  assert.ok(cam.scale >= 0.4 && cam.scale <= 1.15)
  assert.equal(Number.isFinite(cam.x), true)
  assert.equal(Number.isFinite(cam.y), true)
})

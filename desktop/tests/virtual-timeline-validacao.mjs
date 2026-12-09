import test from 'node:test'
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { computeVirtualWindow } = jiti('../src/features/team/virtualTimeline.ts')
const { buildTimeline } = jiti('../src/features/team/timeline.ts')

test('computeVirtualWindow retorna janela vazia quando não há itens', () => {
  const win = computeVirtualWindow([], new Map(), 0, 600)
  assert.deepEqual(win, {
    startIndex: 0,
    endIndex: 0,
    paddingTop: 0,
    paddingBottom: 0,
    totalHeight: 0,
    offsets: [],
  })
})

test('computeVirtualWindow preserva altura total exata em qualquer posição de scroll', () => {
  const keys = Array.from({ length: 100 }, (_, i) => `msg-${i}`)
  const heights = new Map(keys.map((k, i) => [k, 60 + (i % 5) * 30]))
  const gap = 8

  for (const scrollTop of [0, 450, 2500, 6000, 20000]) {
    const win = computeVirtualWindow(keys, heights, scrollTop, 600, { gap, overscanPx: 300 })
    assert.ok(win.startIndex >= 0 && win.startIndex < win.endIndex)
    assert.ok(win.endIndex <= keys.length)
    assert.ok(win.endIndex - win.startIndex < keys.length, 'deve renderizar apenas uma fatia da lista')

    let visibleHeight = 0
    for (let i = win.startIndex; i < win.endIndex; i += 1) {
      visibleHeight += heights.get(keys[i])
      if (i < win.endIndex - 1) visibleHeight += gap
    }
    assert.equal(win.paddingTop + visibleHeight + win.paddingBottom, win.totalHeight)
  }
})

test('computeVirtualWindow com pinToEnd ancora a janela no final da conversa', () => {
  const keys = Array.from({ length: 80 }, (_, i) => `msg-${i}`)
  const heights = new Map()
  const win = computeVirtualWindow(keys, heights, 0, 500, {
    gap: 8,
    estimatedHeight: 100,
    overscanPx: 200,
    pinToEnd: true,
  })
  assert.equal(win.endIndex, 80)
  assert.equal(win.paddingBottom, 0)
  assert.ok(win.startIndex > 60, `esperava começar perto do fim, veio ${win.startIndex}`)
})

test('buildTimeline gera chaves estáveis quando mensagens antigas são pré-anexadas', () => {
  const recent = [
    { type: 'message', id: 10, from: 'user', to: 'ember', text: 'oi', time: 1000 },
    { type: 'message', id: 11, from: 'ember', to: 'user', text: 'olá', time: 2000 },
  ]
  const older = [
    { type: 'message', id: 8, from: 'user', to: 'ember', text: 'antes', time: 500 },
    { type: 'message', id: 9, from: 'ember', to: 'user', text: 'resposta', time: 800 },
  ]

  const beforeKeys = buildTimeline(recent).map((item) => item.key)
  const afterKeys = buildTimeline([...older, ...recent]).map((item) => item.key)

  assert.deepEqual(afterKeys.slice(2), beforeKeys)
  assert.equal(new Set(afterKeys).size, afterKeys.length)
})

test('buildTimeline desambigua chaves de mensagens sem id com mesmo timestamp e remetentes', () => {
  const entries = [
    { type: 'message', from: 'user', to: 'ember', text: 'a', time: 1000 },
    { type: 'message', from: 'user', to: 'ember', text: 'b', time: 1000 },
  ]
  const keys = buildTimeline(entries).map((item) => item.key)
  assert.equal(new Set(keys).size, 2)
})

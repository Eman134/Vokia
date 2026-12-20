import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { test } from 'node:test'

const require = createRequire(import.meta.url)
const jiti = require('jiti')(import.meta.url)
const { diffPrototypes, summarizeChanges } = jiti('../src/features/prototype/prototypeChanges.ts')

const frame = (id, over = {}) => ({ id, title: id, width: 400, height: 800, x: 0, y: 0, revision: 1, html: '<p>a</p>', ...over })
const doc = (frames, tokens = {}) => ({
  schemaVersion: 2,
  tokens: { radius: 10, gap: 14, theme: 'light', font: 'system', ...tokens },
  frames,
  comments: [],
  assets: {},
})
const t = (key, params = {}) => `${key.split('.').pop()}:${Object.values(params).join('|')}`

test('html diferente é edição; só posição diferente é movimento', () => {
  const before = doc([frame('a'), frame('b')])
  const after = doc([frame('a', { html: '<p>b</p>' }), frame('b', { x: 50 })])
  const changes = diffPrototypes(before, after)
  assert.deepEqual(changes.edited, ['a'])
  assert.deepEqual(changes.moved, ['b'])
})

test('frame novo é adicionado e frame que sumiu é removido', () => {
  const changes = diffPrototypes(doc([frame('a'), frame('gone')]), doc([frame('a'), frame('new', { title: 'Nova tela' })]))
  assert.deepEqual(changes.added, ['Nova tela'])
  assert.deepEqual(changes.removed, ['gone'])
})

test('tokens diferentes aparecem como mudança própria', () => {
  const changes = diffPrototypes(doc([frame('a')]), doc([frame('a')], { theme: 'dark' }))
  assert.equal(changes.tokens, true)
  assert.equal(summarizeChanges(changes, t), 'changeTokens:')
})

test('sem diferença o resumo é vazio, para a lista cair no rótulo da versão', () => {
  assert.equal(summarizeChanges(diffPrototypes(doc([frame('a')]), doc([frame('a')])), t), '')
})

test('resumo lista até dois frames e conta os demais', () => {
  const names = ['a', 'b', 'c', 'd']
  const changes = diffPrototypes(doc(names.map((id) => frame(id))), doc(names.map((id) => frame(id, { html: 'x' }))))
  assert.equal(summarizeChanges(changes, t), 'changeEdited:a, b moreFrames:2')
})

// Valida o posicionamento responsivo da paleta de modelos do terminal:
// 1. Sem âncora (rail / atalho), abre no canto inferior esquerdo padrão;
// 2. Com âncora no topo (botão + New), abre logo abaixo do botão;
// 3. Em janelas estreitas, ajusta `left` e `maxWidth` para não vazar da viewport;
// 4. Em dock baixo sem espaço embaixo, abre acima do botão âncora.
// Execução: cd desktop && node --import ./tests/setup-locale.mjs --test tests/terminal-palette-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { computePalettePositionStyle } = await jiti.import('../src/features/terminal/palettePosition.ts')
const {
  readRecentTerminalKeys,
  recordRecentTerminalKey,
  buildRecentTerminalOptions,
} = await jiti.import('../src/features/terminal/paletteRecents.ts')

test('sem âncora mantém posição padrão ao lado do rail', () => {
  const style = computePalettePositionStyle(null, { width: 1280, height: 800 })
  assert.equal(style.bottom, '5rem')
  assert.equal(style.left, 'calc(var(--rail-w, 88px) + 12px)')
  assert.equal(style.top, undefined)
})

test('com âncora no topo abre abaixo do botão New', () => {
  const style = computePalettePositionStyle(
    { top: 6, left: 260, bottom: 34, right: 328 },
    { width: 1280, height: 800 },
  )
  assert.equal(style.top, '42px')
  assert.equal(style.left, '260px')
  assert.equal(style.maxWidth, '608px')
  assert.equal(style.bottom, undefined)
})

test('em janela estreita desloca left para caber na viewport sem cortar nomes', () => {
  const style = computePalettePositionStyle(
    { top: 6, left: 210, bottom: 34, right: 278 },
    { width: 460, height: 800 },
  )
  assert.equal(style.top, '42px')
  assert.equal(style.maxWidth, '436px')
  assert.equal(style.left, '12px')
})

test('em dock baixo sem espaço embaixo abre acima do botão', () => {
  const style = computePalettePositionStyle(
    { top: 680, left: 240, bottom: 708, right: 308 },
    { width: 1280, height: 800 },
  )
  assert.equal(style.bottom, '128px')
  assert.equal(style.top, undefined)
})

test('registra recentes sem duplicatas, respeita limite e resolve opções disponíveis', () => {
  const store = new Map()
  const storage = {
    getItem: (k) => store.get(k) ?? null,
    setItem: (k, v) => store.set(k, v),
  }

  let keys = readRecentTerminalKeys(storage)
  assert.deepEqual(keys, [])

  for (const key of ['claude:haiku', 'gemini:pro', 'shell', 'codex:mini', 'claude:sonnet', 'claude:opus', 'gemini:pro']) {
    keys = recordRecentTerminalKey(keys, key, storage)
  }

  assert.deepEqual(keys, ['gemini:pro', 'claude:opus', 'claude:sonnet', 'codex:mini', 'shell'])
  assert.deepEqual(readRecentTerminalKeys(storage), keys)

  const allOptions = [
    { key: 'claude:opus', group: 'CLAUDE CODE', label: 'opus' },
    { key: 'shell', group: 'Shell', label: 'System shell' },
  ]
  const recents = buildRecentTerminalOptions(allOptions, keys, 'Recent')
  assert.deepEqual(recents, [
    { key: 'claude:opus', renderKey: 'recent:claude:opus', group: 'Recent', label: 'opus' },
    { key: 'shell', renderKey: 'recent:shell', group: 'Recent', label: 'System shell' },
  ])
})

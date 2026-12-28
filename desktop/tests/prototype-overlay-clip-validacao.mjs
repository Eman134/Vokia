// Falhas cobertas: cursor/destaque do agente vazando para fora da viewport do frame quando há scroll interno,
// elemento parcialmente visível sendo desenhado inteiro fora da borda, e elemento totalmente fora continuando visível.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { clipRectToFrame } = jiti('../src/features/prototype/usePrototypeOverlays.ts')

const FRAME = { x: 100, y: 200, width: 400, height: 600 }

test('mantém intacto quando totalmente dentro do frame', () => {
  const inside = { x: 140, y: 260, width: 120, height: 80 }
  assert.deepEqual(clipRectToFrame(inside, FRAME), inside)
})

test('oculta totalmente quando fora da viewport do frame (abaixo, acima ou lateral)', () => {
  assert.equal(clipRectToFrame({ x: 140, y: 805, width: 120, height: 80 }, FRAME), null)
  assert.equal(clipRectToFrame({ x: 140, y: 100, width: 120, height: 95 }, FRAME), null)
  assert.equal(clipRectToFrame({ x: 520, y: 260, width: 120, height: 80 }, FRAME), null)
  assert.equal(clipRectToFrame({ x: 10, y: 260, width: 80, height: 80 }, FRAME), null)
  assert.equal(clipRectToFrame({ x: 140, y: 800, width: 120, height: 80 }, FRAME), null)
})

test('clipa parcialmente para apenas a interseção visível dentro do frame', () => {
  assert.deepEqual(clipRectToFrame({ x: 140, y: 720, width: 120, height: 200 }, FRAME), {
    x: 140,
    y: 720,
    width: 120,
    height: 80,
  })
  assert.deepEqual(clipRectToFrame({ x: 50, y: 180, width: 200, height: 100 }, FRAME), {
    x: 100,
    y: 200,
    width: 150,
    height: 80,
  })
})

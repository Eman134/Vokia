// Validação: espaçamento, resolução de sobreposição e auto-organização de frames do protótipo
// Execução: cd desktop && node --import ./tests/setup-locale.mjs tests/prototype-layout-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { autoLayoutFrames, framePositions, stageBounds, STAGE_PADDING, FRAME_GAP, FRAME_GAP_Y, FRAME_HEADER_PX } = jiti('../src/features/prototype/prototypeLayout.ts')
const { DESIGN_FRAME_ID } = jiti('../src/features/prototype/prototypeTypes.ts')

function makeFrame(id, { width = 390, height = 844, x = 0, y = 0, html = '' } = {}) {
  return { id, title: id, width, height, x, y, revision: 1, html }
}

function assertNoOverlaps(frames, positions) {
  for (let i = 0; i < frames.length; i += 1) {
    for (let j = i + 1; j < frames.length; j += 1) {
      const a = frames[i]
      const b = frames[j]
      const pa = positions.get(a.id)
      const pb = positions.get(b.id)
      const separated =
        pa.x + a.width <= pb.x ||
        pb.x + b.width <= pa.x ||
        pa.y + a.height + FRAME_HEADER_PX <= pb.y ||
        pb.y + b.height + FRAME_HEADER_PX <= pa.y
      assert.equal(separated, true, `frames ${a.id} e ${b.id} estão sobrepostos`)
    }
  }
}

test('autoLayoutFrames organiza telas mobile em grade sem sobreposição e com espaçamento consistente', () => {
  const frames = Array.from({ length: 8 }, (_, index) => makeFrame(`t-${index + 1}`))
  const layout = autoLayoutFrames(frames)

  assertNoOverlaps(frames, layout)
  const p1 = layout.get('t-1')
  const p2 = layout.get('t-2')
  assert.equal(p2.x - (p1.x + 390), FRAME_GAP)

  const rowTwo = [...layout.values()].filter((pos) => pos.y > 0)
  assert.ok(rowTwo.length > 0, '8 telas devem quebrar em mais de uma linha')
  assert.equal(rowTwo[0].y, 844 + FRAME_HEADER_PX + FRAME_GAP_Y)
})

test('autoLayoutFrames ordena por fluxo data-go-to e separa o frame de design', () => {
  const frames = [
    makeFrame('home', { html: '<button data-go-to="perfil">Perfil</button>' }),
    makeFrame('solta'),
    makeFrame('perfil'),
    makeFrame(DESIGN_FRAME_ID, { width: 880, height: 900 }),
  ]
  const layout = autoLayoutFrames(frames)

  assertNoOverlaps(frames, layout)
  assert.equal(layout.get('home').x, 0)
  assert.ok(layout.get('perfil').x < layout.get('solta').x, 'tela ligada por data-go-to fica logo após a origem')
  assert.ok(layout.get(DESIGN_FRAME_ID).y >= 844 + FRAME_HEADER_PX + FRAME_GAP_Y, 'frame de design fica abaixo da grade')
})

test('framePositions separa coordenadas sobrepostas já salvas', () => {
  const frames = [
    makeFrame('a', { x: 0, y: 0 }),
    makeFrame('b', { x: 0, y: 400 }),
    makeFrame('c', { x: 40, y: 420 }),
  ]
  const positions = framePositions(frames)

  assertNoOverlaps(frames, positions)
  assert.equal(positions.get('b').y, 844 + FRAME_HEADER_PX + FRAME_GAP_Y)
})

test('framePositions organiza protótipos legados com todos os frames em (0, 0)', () => {
  const frames = Array.from({ length: 5 }, (_, index) => makeFrame(`legacy-${index + 1}`, { x: 0, y: 0 }))
  const positions = framePositions(frames)

  assertNoOverlaps(frames, positions)
  assert.equal(positions.get('legacy-2').x, 390 + FRAME_GAP)
})

test('stageBounds enquadra frames em coordenadas negativas ou longe da origem', () => {
  const frames = [makeFrame('a', { x: -514, y: -438 }), makeFrame('b', { x: 1000, y: 200 })]
  const bounds = stageBounds(frames, framePositions(frames))

  assert.equal(bounds.x, -514)
  assert.equal(bounds.y, -438)
  assert.equal(bounds.width, 1000 + 390 + 514 + STAGE_PADDING * 2)
  assert.ok(bounds.y + bounds.height >= 200 + 844 + FRAME_HEADER_PX + STAGE_PADDING)

  const shifted = [makeFrame('a', { x: 3000, y: 1000 })]
  assert.equal(stageBounds(shifted, framePositions(shifted)).x, 3000)
})

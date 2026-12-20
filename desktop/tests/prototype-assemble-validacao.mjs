// Falhas cobertas: página grande que levaria dezenas de segundos para montar, seções que entram sem pausa
// entre si e lista vazia ou de uma peça quebrando o cálculo.
// Execução: cd desktop && node --test tests/prototype-assemble-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { assembleDelays, ASSEMBLE_BUDGET_MS } = jiti('../src/features/prototype/prototypeAssemble.ts')

test('sem peças ou com uma só não há espera', () => {
  assert.deepEqual(assembleDelays([]), [])
  assert.deepEqual(assembleDelays([{ section: 0 }]), [0])
})

test('troca de seção espera mais que a cascata dentro da seção', () => {
  const [first, same, other] = assembleDelays([{ section: 0 }, { section: 0 }, { section: 1 }])
  assert.equal(first, 0)
  assert.ok(other > same && same > 0)
})

test('página grande é comprimida para caber no orçamento', () => {
  const pieces = Array.from({ length: 60 }, (_, index) => ({ section: Math.floor(index / 3) }))
  const delays = assembleDelays(pieces)
  const total = delays.reduce((sum, delay) => sum + delay, 0)
  assert.ok(total <= ASSEMBLE_BUDGET_MS + pieces.length, `total ${total}`)
  assert.ok(delays.every((delay) => delay >= 0))
})

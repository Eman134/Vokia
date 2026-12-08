// Formas de falha cobertas:
// 1. a triagem (plano e atribuição) não recebe o texto literal do usuário;
// 2. o prompt de triagem volta a mandar resumir o card, o que apagou os personagens do T3;
// 3. a execução recebe o pedido reescrito em vez do literal;
// 4. a execução perde as linhas de protocolo do plano ou carrega o resumo livre e as confirmações do app.
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { test } from 'node:test'

const require = createRequire(import.meta.url)
const jiti = require('jiti')(import.meta.url)
const { buildPlanPrompt } = jiti('../src/features/backlog/planProposal.ts')
const { buildTriagePrompt } = jiti('../src/features/backlog/triagePrompt.ts')
const { buildRunPrompt } = jiti('../src/features/backlog/useRunItem.ts')

const LITERAL =
  'Lola, uma vaquinha; Pipoca, um pintinho amarelo; Tico, um coelhinho; e Nino, uma raposinha.\n\n---\nReduza para até 1 min'

const item = {
  id: 'T3',
  title: 'Vídeo 3D: Lola',
  description: 'Vídeo infantil 3D com 4 personagens.',
  userRequest: LITERAL,
  criteria: [],
  activity: [],
}

const PLAN = [
  '#plano-pronto',
  '#estimativa ~3h',
  '#lote 1|Roteiro|~20min|Lira: roteiro em 8 cenas',
  '#roteiro 1|quem:lira~ctx:Lola, Pipoca, Tico e Nino~passo:escrever roteiro~pronto:roteiro <=60s',
  '',
  'Card T3 atualizado: Vídeo 3D: Lola.',
  'Plano do card T3 gravado.',
].join('\n')

test('a triagem com plano recebe o pedido literal e a regra de não resumir fatos', () => {
  const prompt = buildPlanPrompt(item, 'completo', 'medio')

  assert.ok(prompt.includes(LITERAL), prompt)
  assert.ok(prompt.indexOf(LITERAL) < prompt.indexOf(item.description), 'o literal vem antes da descrição')
  assert.doesNotMatch(prompt, /no card deixe/i)
  assert.match(prompt, /nunca remova nem troque fatos do pedido do usuário/)
})

test('a triagem de atribuição recebe o pedido literal', () => {
  const snapshot = { layers: [], teams: [], placements: [], edges: [] }

  const prompt = buildTriagePrompt(item, snapshot, [], [])

  assert.ok(prompt.includes(LITERAL), prompt)
})

test('card sem pedido do usuário não ganha bloco vazio', () => {
  const prompt = buildPlanPrompt({ ...item, userRequest: undefined }, 'completo', 'medio')

  assert.doesNotMatch(prompt, /pedido_do_usuario/)
})

test('a execução recebe o literal e só o protocolo do plano', () => {
  const prompt = buildRunPrompt(item, PLAN)

  assert.ok(prompt.includes(LITERAL), prompt)
  assert.match(prompt, /#lote 1\|Roteiro\|~20min\|Lira: roteiro em 8 cenas/)
  assert.match(prompt, /#roteiro 1\|quem:lira~ctx:Lola, Pipoca, Tico e Nino/)
  assert.doesNotMatch(prompt, /Plano do card T3 gravado/)
  assert.doesNotMatch(prompt, /Card T3 atualizado/)
})

test('plano em texto livre, sem lotes, segue inteiro para a execução', () => {
  const prompt = buildRunPrompt(item, 'Fazer o vídeo com os quatro personagens.')

  assert.match(prompt, /Fazer o vídeo com os quatro personagens\./)
})

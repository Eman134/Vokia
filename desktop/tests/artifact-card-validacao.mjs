// Falhas cobertas: resumo com markdown cru ou com o título no lugar do texto, identificador com "_" mutilado,
// plano de card concluído com selo "pronto", proposta com selo de coluna e aba de tipo no singular.
// Execução: cd desktop && node --test tests/artifact-card-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { plainSummary, kindTabLabel } = jiti('../src/features/artifacts/artifactsCopy.ts')
const { planChip, criteriaProgress, planProgressOrCriteria } = jiti('../src/features/artifacts/planProgress.ts')

test('resumo pula o título e tira a marcação', () => {
  assert.equal(plainSummary('## Causa raiz\nEm `emit.rs` o **AgentState** não leva o item.'), 'Em emit.rs o AgentState não leva o item.')
  assert.equal(plainSummary('# Pesquisa: Stream-JSON vs PTY ## Contexto atual - O Vokia usa stdin'), 'Pesquisa: Stream-JSON vs PTY Contexto atual - O Vokia usa stdin')
})

test('resumo mantém identificadores e listas legíveis', () => {
  assert.equal(plainSummary('- usa `run_turns` com a chave\n- e o `base_command`'), 'usa run_turns com a chave e o base_command')
  assert.equal(plainSummary('Texto simples, sem marcação.'), 'Texto simples, sem marcação.')
  assert.equal(plainSummary(''), '')
})

test('plano aceito ou card concluído usa a coluna do card; proposta aberta continua proposta', () => {
  assert.deepEqual(planChip('vinculado', 'Done'), { label: 'concluído', status: 'trabalhando' })
  assert.deepEqual(planChip('vinculado', 'In progress'), { label: 'em andamento', status: 'lote' })
  assert.equal(planChip('vinculado', 'Backlog').label, 'pronto')
  assert.deepEqual(planChip('proposto', 'Done'), { label: 'concluído', status: 'trabalhando' })
  assert.equal(planChip('proposto', 'Backlog').label, 'proposta')
})

test('abas de tipo no plural, com o rótulo do backend para tipo novo', () => {
  assert.equal(kindTabLabel('documento', 'Documento'), 'Documentos')
  assert.equal(kindTabLabel('decisao', 'Decisão'), 'Decisões')
  assert.equal(kindTabLabel('especificacao', 'Especificação'), 'Especificações')
  assert.equal(kindTabLabel('roteiro', 'Roteiro'), 'Roteiro')
})

test('progresso do plano prioriza etapas e cai para critérios do plano ou do card', () => {
  const stageDone = { id: 'plano-T1.1', title: '1', type: 'task', state: 'vinculado', who: 'a', by: 'b', column: 'Done', tags: [], tasks: [], criteria: [], questions: [], links: [], activity: [] }
  const stagePending = { ...stageDone, id: 'plano-T1.2', column: 'Backlog' }
  const cardCriteria = [{ id: 'c1', text: 'a', done: true }, { id: 'c2', text: 'b', done: false }]

  assert.deepEqual(planProgressOrCriteria([stageDone, stagePending], { done: 1, total: 4 }, cardCriteria), {
    done: 1,
    total: 2,
    percent: 50,
    kind: 'stages',
  })
  assert.deepEqual(planProgressOrCriteria([], { done: 2, total: 5 }, cardCriteria), {
    done: 2,
    total: 5,
    percent: 40,
    kind: 'criteria',
  })
  assert.deepEqual(planProgressOrCriteria([], { done: 0, total: 0 }, cardCriteria), {
    done: 1,
    total: 2,
    percent: 50,
    kind: 'criteria',
  })
  assert.equal(planProgressOrCriteria([], undefined, []), undefined)
  assert.deepEqual(criteriaProgress(cardCriteria), { done: 1, total: 2, percent: 50 })
  assert.equal(criteriaProgress([]), undefined)
})

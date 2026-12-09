// Paridade das etapas de um plano entre o modal do card (Breakdown), o artefato do plano e o card vivo da conversa.
// Execução: cd desktop && node tests/stage-parity-validacao.mjs
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { breakdownOf, finishedSteps } = jiti('../src/features/backlog/planBreakdown.ts')
const { parseProposal } = jiti('../src/features/backlog/planProposal.ts')
const { planProgress, stagesOf } = jiti('../src/features/artifacts/planProgress.ts')
const { currentStage, doneStages, stageProgress } = jiti('../src/features/team/taskCard/taskRunView.ts')

const results = []

function test(name, fn) {
  try {
    fn()
    results.push({ name, passed: true })
    console.log(`[PASSOU] ${name}`)
  } catch (error) {
    results.push({ name, passed: false, error: error.message })
    console.log(`[FALHOU] ${name}: ${error.message}`)
  }
}

const PROJECT_ID = 1
const PROPOSAL = [
  '#lote 1|Corrigir schema|Schema ok|Alinhar schema',
  '#lote 2|Validar|Testes ok|Rodar suíte',
  '#lote 3|Revisar|Diff ok|Revisar diff',
].join('\n')

const card = (id, column, parent) => ({
  id,
  title: id,
  type: 'task',
  state: 'vinculado',
  who: 'kairo',
  by: 'axiom',
  column,
  tags: [],
  tasks: [],
  criteria: [],
  questions: [],
  links: [],
  activity: [],
  ...(parent ? { parent } : {}),
})

// Cenário dos anexos do T16: etapa 1 em revisão, etapas 2 e 3 ainda no Backlog.
function scenario(stageOneColumn, stageOneFlowState, stageTwoColumn = 'Backlog', stageTwoFlowState) {
  const root = card('T16', 'In progress')
  const items = [
    root,
    card('plano-T16.1', stageOneColumn, 'T16'),
    card('plano-T16.2', stageTwoColumn, 'T16'),
    card('plano-T16.3', 'Backlog', 'T16'),
    card('T99', 'Backlog'),
  ]
  const flowRows = [
    stageOneFlowState && { projectId: PROJECT_ID, itemId: 'plano-T16.1', agent: 'kairo', layerId: null, edgeId: null, state: stageOneFlowState },
    stageTwoFlowState && { projectId: PROJECT_ID, itemId: 'plano-T16.2', agent: 'sentry', layerId: null, edgeId: null, state: stageTwoFlowState },
  ].filter(Boolean)
  const flow = { stages: flowRows, layerName: () => undefined, edgeLabel: () => undefined }
  const stages = stagesOf(items, root.id)
  const breakdown = breakdownOf(root, parseProposal(PROPOSAL), stages, flow)
  const runCard = {
    stages: stages.map((stage) => ({
      id: stage.id,
      title: stage.title,
      who: stage.who,
      column: stage.column,
      state: flowRows.find((row) => row.itemId === stage.id)?.state ?? null,
      reviewGate: false,
    })),
  }
  return { stages, breakdown, runCard }
}

function assertSameCount({ stages, breakdown, runCard }, done) {
  assert.equal(finishedSteps(breakdown), done, 'Breakdown do modal')
  assert.equal(planProgress(stages).done, done, 'progresso do artefato')
  assert.equal(doneStages(runCard), done, 'card vivo e barra inferior')
}

test('o modal acha as etapas pelo id do card (sem o prefixo plano-)', () => {
  const { stages } = scenario('In review', 'concluida')
  assert.deepEqual(stages.map((stage) => stage.id), ['plano-T16.1', 'plano-T16.2', 'plano-T16.3'])
})

test('etapa em revisão conta como concluída nas três superfícies', () => {
  const view = scenario('In review', 'concluida')
  assertSameCount(view, 1)
  assert.equal(view.breakdown.steps[0].status, 'em revisão')
  assert.equal(stageProgress(view.runCard.stages[0]), 'review')
  assert.equal(currentStage(view.runCard).id, 'plano-T16.2')
})

test('linha da task ainda em andamento não desfaz a coluna In review', () => {
  const view = scenario('In review', 'em_andamento')
  assertSameCount(view, 1)
  assert.equal(view.breakdown.steps[0].status, 'em revisão')
  assert.equal(view.breakdown.steps[0].flowState, undefined)
  assert.equal(stageProgress(view.runCard.stages[0]), 'review')
})

test('etapa em revisão sem linha da task também conta nas três', () => {
  assertSameCount(scenario('In review', undefined), 1)
})

test('etapa em Done fica concluída e distinta da em revisão', () => {
  const view = scenario('Done', 'concluida', 'In review', 'concluida')
  assertSameCount(view, 2)
  assert.equal(view.breakdown.steps[0].status, 'concluído')
  assert.equal(view.breakdown.steps[1].status, 'em revisão')
  assert.equal(stageProgress(view.runCard.stages[0]), 'done')
  assert.equal(stageProgress(view.runCard.stages[1]), 'review')
})

test('etapa aguardando o usuário segue pendente de conclusão e é a etapa atual', () => {
  const view = scenario('In review', 'concluida', 'In progress', 'aguardando')
  assertSameCount(view, 1)
  assert.equal(stageProgress(view.runCard.stages[1]), 'waiting')
  assert.equal(view.breakdown.steps[1].flowState, 'aguardando')
  assert.equal(currentStage(view.runCard).id, 'plano-T16.2')
})

const failed = results.filter((r) => !r.passed)
console.log(`\n=== Resumo: ${results.length - failed.length}/${results.length} passaram ===`)
if (failed.length > 0) {
  process.exit(1)
}

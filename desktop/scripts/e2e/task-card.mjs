// E2E do card vivo de execução contra o app rodando, só por vokia-cli.
// Precisa de VOKIA_URL e VOKIA_TOKEN (rode de dentro de uma sessão de agente do Vokia) e de agentes configurados.
// Execução: cd desktop && node scripts/e2e/task-card.mjs --project <id> --agent <líder> [--timeout-min 20]
import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { parseArgs, promisify } from 'node:util'

const run = promisify(execFile)
const POLL_INTERVAL_MS = 3_000
const DEFAULT_TIMEOUT_MIN = 20
const CHECKPOINT_APPROVE = 'Aprovar'
const REPORT_PATH = 'scripts/e2e/task-card-report.json'

const { values } = parseArgs({
  options: {
    project: { type: 'string' },
    agent: { type: 'string' },
    'timeout-min': { type: 'string', default: String(DEFAULT_TIMEOUT_MIN) },
    cli: { type: 'string', default: process.env.VOKIA_CLI ?? 'vokia-cli' },
  },
})

if (!process.env.VOKIA_URL || !process.env.VOKIA_TOKEN) {
  console.error('Defina VOKIA_URL e VOKIA_TOKEN: o script fala com o app rodando, como um agente.')
  process.exit(2)
}
if (!values.project || !values.agent) {
  console.error('uso: node scripts/e2e/task-card.mjs --project <id> --agent <líder> [--timeout-min 20]')
  process.exit(2)
}

const projectId = Number(values.project)
const timeoutMs = Number(values['timeout-min']) * 60_000
const steps = []

async function cmd(name, args) {
  const { stdout } = await run(values.cli, ['cmd', name, '--json', JSON.stringify(args)], { maxBuffer: 16 * 1024 * 1024 })
  const text = stdout.trim()
  return text === '' ? null : JSON.parse(text)
}

async function step(name, fn) {
  const startedAt = Date.now()
  const detail = await fn()
  steps.push({ name, ms: Date.now() - startedAt, detail })
  console.log(`[OK] ${name}`)
  return detail
}

async function waitFor(description, itemId, predicate) {
  const deadline = Date.now() + timeoutMs
  let last = null
  while (Date.now() < deadline) {
    last = await cmd('get_task_card', { projectId, itemId })
    if (last && predicate(last)) return last
    await new Promise((resolve) => setTimeout(resolve, POLL_INTERVAL_MS))
  }
  throw new Error(`tempo esgotado esperando ${description}; última fase: ${last?.phase ?? 'sem execução'}`)
}

const stamp = new Date().toISOString()
const proposal = [
  '#plano-pronto',
  '#estimativa ~5min',
  '#lote 1|Roteiro|Escrever um roteiro de 3 linhas|Escreva o roteiro em um artefato',
  '#lote 2|Revisão|Revisar o roteiro|Revise o roteiro e registre o resultado',
  'Plano curto para validar o card vivo.',
].join('\n')

try {
  const card = await step('cria o card', () =>
    cmd('create_backlog_item', {
      projectId,
      request: { title: `E2E card vivo ${stamp}`, description: 'Validação automática do card vivo.', origin: 'usuario' },
    }),
  )
  const itemId = card.id

  await step('grava plano com 2 etapas', () =>
    cmd('save_item_plan', { projectId, itemId, plan: { state: 'vinculado', proposal } }),
  )

  const stages = await step('acha as etapas do plano', async () => {
    const items = await cmd('list_backlog', { projectId })
    const found = items.filter((item) => item.parent === itemId).sort((a, b) => a.id.localeCompare(b.id))
    assert.ok(found.length >= 2, `esperava 2 etapas, achei ${found.length}`)
    return found.map((item) => item.id)
  })

  await step('liga o checkpoint na etapa 1', async () => {
    const stage = await cmd('set_stage_review_gate', { projectId, stageId: stages[0], enabled: true })
    assert.equal(stage.reviewGate, true)
  })

  await step('recusa checkpoint em card que não é etapa', async () => {
    await assert.rejects(cmd('set_stage_review_gate', { projectId, stageId: itemId, enabled: true }))
  })

  await step('inicia a execução', async () => {
    await cmd('move_backlog_item', { projectId, id: itemId, column: 'In progress' })
    await cmd('send_request', { projectId, to: values.agent, itemId, text: `Execute o item "${card.title}".` })
  })

  const waiting = await step('pausa no checkpoint da etapa 1', () =>
    waitFor('o checkpoint', itemId, (snapshot) => snapshot.phase === 'aguardando_voce'),
  )
  const review = waiting.decisions.find((decision) => decision.kind === 'revisao' && decision.resolvedAt === null)
  assert.ok(review, 'a execução aguarda você, mas sem revisão aberta')
  const secondBefore = waiting.stages.find((stage) => stage.id === stages[1])
  assert.notEqual(secondBefore?.state, 'em_andamento', 'a etapa 2 começou antes da aprovação')

  await step('aprovar libera a etapa 2', async () => {
    await cmd('answer_decision', { id: review.id, answer: CHECKPOINT_APPROVE })
    return waitFor('a etapa 2', itemId, (snapshot) =>
      snapshot.stages.some((stage) => stage.id === stages[1] && stage.state !== null),
    )
  })

  await step('pausar após o passo atual', async () => {
    const execution = await cmd('pause_task_run', { projectId, itemId })
    assert.equal(execution.pauseRequested, true)
    return waitFor('a pausa', itemId, (snapshot) => ['pausada', 'pausando', 'revisao', 'concluida'].includes(snapshot.phase))
  })

  await step('retomar até o fim', async () => {
    const execution = await cmd('resume_task_run', { projectId, itemId })
    assert.equal(execution.pauseRequested, false)
    return waitFor('o fim da execução', itemId, (snapshot) => ['revisao', 'concluida'].includes(snapshot.phase))
  })

  await step('o card e list_item_artifacts concordam sobre os entregáveis', async () => {
    const snapshot = await cmd('get_task_card', { projectId, itemId })
    const linked = await cmd('list_item_artifacts', { projectId, itemId, executionId: snapshot.execution.id })
    assert.deepEqual(
      linked.map((artifact) => artifact.id).sort(),
      snapshot.artifacts.map((artifact) => artifact.id).sort(),
    )
    return { artifacts: linked.length }
  })

  await step('execuções anteriores do card ficam encerradas', async () => {
    const all = await cmd('list_task_cards', { projectId, itemId })
    assert.ok(all.slice(0, -1).every((snapshot) => snapshot.execution.endedAt !== null))
    return { executions: all.length }
  })

  writeFileSync(REPORT_PATH, JSON.stringify({ ok: true, projectId, itemId, steps }, null, 2))
  console.log(`\nE2E concluído; relatório em ${REPORT_PATH}`)
} catch (error) {
  writeFileSync(REPORT_PATH, JSON.stringify({ ok: false, error: String(error), steps }, null, 2))
  console.error(`\n[FALHOU] ${error instanceof Error ? error.message : String(error)}`)
  process.exit(1)
}

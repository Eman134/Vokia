// E2E da resposta a uma decisão na thread avulsa: a mensagem aparece no clique e a resposta segue na hora.
// Uso (via resposta-decisao-thread-rodar.sh): node e2e/resposta-decisao-thread.cdp.mjs
// App Tauri real, banco novo e CLI falso: o agente pede a decisão pela linha #decisao e o turno roda no backend.
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 30000
const REPLY_DELAY_MS = 4000
const APPROVE_LABEL = 'Aprovar'
const APPROVED = 'Aprovado'
const ASK = 'Commit sugerido.\n#decisao aprovacao|Criar o commit?||'
const DONE = 'Commit criado.'
const UNKNOWN_DECISION_ID = 999999999
const testId = (id) => `[data-testid=${id}]`
const INDICATOR = testId('ephemeral-agent-responding')
const PENDING = '[data-pending=true]'

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-resposta-decisao-thread.md',
  title: 'Resposta a uma decisão na thread avulsa',
  scriptName: 'resposta-decisao-thread.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/resposta-decisao-thread-rodar.sh',
})
const { cdp, check, viewport, screenshot } = run
const { evaluate } = cdp
const invoke = createInvoke(evaluate)
const fake = fakeCli(process.env.FAKE_CLAUDE_DIR)

async function must(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command}: ${JSON.stringify(result.err)}`)
  return result.ok
}
const count = (selector) => evaluate(`document.querySelectorAll(${JSON.stringify(selector)}).length`)
const bodyText = () => evaluate('document.body.innerText')
const appears = (selector) => waitUntil(async () => (await count(selector)) > 0, TIMEOUT_MS)
const gone = (selector) => waitUntil(async () => (await count(selector)) === 0, TIMEOUT_MS)
const shows = (text) => waitUntil(async () => (await bodyText()).includes(text), TIMEOUT_MS)

const userMessages = (roomId) =>
  evaluate(`${STORE('ephemeral')}.displayMessagesOf('${roomId}').filter((m) => m.fromAgent === 'user').map((m) => m.text)`)
const decisionCard = '[data-testid^=decision-card-]'

// Clica em "Aprovar" e lê a tela no mesmo tique, antes de qualquer resposta do backend.
const approveAndSnapshot = () =>
  evaluate(`(async () => {
    const card = document.querySelector('${decisionCard}')
    const button = [...card.querySelectorAll('button')].find((b) => b.innerText.trim() === '${APPROVE_LABEL}')
    button.click()
    await new Promise((resolve) => queueMicrotask(resolve))
    await new Promise((resolve) => queueMicrotask(resolve))
    return {
      bubble: document.querySelector('${PENDING}')?.innerText ?? null,
      indicator: document.querySelectorAll('${INDICATOR}').length,
      cards: document.querySelectorAll('${decisionCard}').length,
    }
  })()`)

async function openThread(projectId, title, members) {
  const room = await must('create_ephemeral_room', {
    draft: {
      kind: 'chat', title, projectId, members, instructions: '', isTemporary: false,
      providerId: members.length ? null : 'claude', model: members.length ? null : 'sonnet',
    },
  })
  await evaluate(`${STORE('ephemeral')}.loadRooms()`)
  await evaluate(`${STORE('navigation')}.openRoom('${room.id}')`)
  await dismissCornerOverlays(evaluate)
  return room
}

async function askDecision(room) {
  fake.reset({ script: [ASK, DONE], delayMs: REPLY_DELAY_MS })
  await evaluate(`void ${STORE('ephemeral')}.sendTurn('${room.id}', 'Corrija e sugira o commit')`)
  if (!(await appears(decisionCard))) throw new Error('o cartão da decisão não apareceu')
  await gone(INDICATOR)
}

async function answered(room, shownAs, prefix) {
  const clickedAt = Date.now()
  const snapshot = await approveAndSnapshot()
  check(`${prefix}: a mensagem aparece no clique, como envio em andamento`, snapshot.bubble?.includes(shownAs), snapshot)
  check(`${prefix}: o estado do agente aparece no clique`, snapshot.indicator === 1 && snapshot.cards === 0, snapshot)
  await screenshot(`${prefix}-01-enviado`)
  const delivered = await waitUntil(() => fake.agentCalls().length >= 2, TIMEOUT_MS)
  check(`${prefix}: a resposta chega ao agente sem a espera de desfazer`, delivered && Date.now() - clickedAt < REPLY_DELAY_MS * 2, Date.now() - clickedAt)
  check(`${prefix}: o turno termina com a resposta do agente`, (await shows(DONE)) && (await gone(INDICATOR)))
  const sent = await userMessages(room.id)
  check(`${prefix}: uma só mensagem, com o mesmo texto do envio`, sent.length === 2 && sent[1] === shownAs && (await count(PENDING)) === 0, sent)
  await screenshot(`${prefix}-02-concluido`)
}

async function rejectedAnswer(projectId) {
  const room = await openThread(projectId, 'Resposta recusada', [])
  await must('append_ephemeral_message', { roomId: room.id, fromAgent: 'claude', toAgent: 'user', text: 'Posso criar?' })
  await evaluate(`${STORE('ephemeral')}.loadMessages('${room.id}')`)
  // Decisão que o backend não conhece: answer_decision recusa de verdade.
  await must('plugin:event|emit', {
    event: 'vokia://event',
    payload: {
      type: 'decision', id: UNKNOWN_DECISION_ID, agent: 'claude', kind: 'aprovacao', title: 'Criar o commit?', detail: '',
      options: [], projectId, itemId: null, roomId: room.id, continuesThread: true,
    },
  })
  if (!(await appears(decisionCard))) throw new Error('o cartão injetado não apareceu')
  await approveAndSnapshot()
  check('recusa: o envio otimista é desfeito', (await gone(PENDING)) && (await gone(INDICATOR)))
  check('recusa: o erro aparece na própria thread', await appears('[role=alert]'))
  check('recusa: a decisão já fechada não volta como cartão', (await count(decisionCard)) === 0)
  await screenshot('recusa-01-erro-na-thread')
}

async function turnThatCannotOpen(projectId) {
  const room = await openThread(projectId, 'Thread apagada por fora', [])
  await askDecision(room)
  // A thread some do banco sem a tela saber: o turno da resposta falha ao abrir.
  await must('discard_ephemeral_room', { roomId: room.id })
  await approveAndSnapshot()
  check('falha ao abrir o turno: a tela não fica presa em "Enviando…"', (await gone(PENDING)) && (await gone(INDICATOR)))
  check('falha ao abrir o turno: o erro aparece na própria thread', await appears('[role=alert]'))
  await screenshot('falha-01-erro-na-thread')
}

let exitCode = 1
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1280, 860)
  const project = await selectBaseProject(evaluate, { composer: false })
  await dismissCornerOverlays(evaluate)
  // Num banco novo os agentes da equipe não têm provedor: sem isto o turno da thread de equipe não abre.
  await must('set_active_llm', { cli: 'claude', model: 'sonnet' })

  const direct = await openThread(project.id, 'Commit direto', [])
  await askDecision(direct)
  await answered(direct, APPROVED, 'direta')

  const team = await openThread(project.id, 'Commit em equipe', [{ projectId: project.id, agentId: 'axiom', agentName: 'Axiom' }])
  await askDecision(team)
  await answered(team, `@axiom ${APPROVED}`, 'equipe')

  await rejectedAnswer(project.id)
  await turnThatCannotOpen(project.id)
} catch (error) {
  check('roteiro sem exceção', false, String(error?.stack ?? error))
  await screenshot('99-erro').catch(() => {})
} finally {
  exitCode = run.report()
  cdp.close()
}
process.exit(exitCode)

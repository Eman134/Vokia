// Uma entrega de ponta a ponta pela tela: novo pedido, triagem, ajuste do plano, execução em etapas, revisão e conclusão.
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { CHANNEL_NAME } from './conversa.mjs'
import { label, TASK_DIALOG, testId } from './tela.mjs'

const TITLE = 'Mensagens da loja'
const FIRST = { file: 'saudacao.txt', text: 'Bem-vindo à loja' }
const SECOND = { file: 'despedida.txt', text: 'Volte sempre' }
const EXTRA_LINE = 'Frete grátis hoje'
const DESCRIPTION = `Criar na raiz do projeto dois arquivos de texto: ${FIRST.file}, com a linha "${FIRST.text}", e ${SECOND.file}, com a linha "${SECOND.text}". Cada arquivo tem só essa linha.`
const STAGE_COUNT = 2
const THREAD_QUESTION = 'Quais arquivos você entregou nesta tarefa? Só os nomes.'
const GENERAL = 'geral'
const REVIEW_COLUMN = 'In review'
const DONE_COLUMN = 'Done'
const EFFECT_TIMEOUT_MS = 60000
const PLAN_TIMEOUT_MS = 20 * 60 * 1000
const RUN_TIMEOUT_MS = 40 * 60 * 1000
const PLAN_DIALOG_BUTTON = 'backlog.plan.panel.requestPlan'

const lotsOf = (plan) => (plan?.proposal ?? '').split('\n').filter((line) => line.trim().startsWith('#lote'))

async function linesOf(reader, id, file) {
  const path = join(await reader.deliveryFolder(id), file)
  return existsSync(path) ? readFileSync(path, 'utf8').split(/\r?\n/).filter((line) => line.trim() !== '') : []
}

async function checkNewRequest({ check, screen, reader, user, state }) {
  await screen.openPage('backlog')
  await screen.clickText('body', label('backlog.newRequest'))
  await screen.fill(testId('new-request-title'), TITLE)
  await screen.fill(testId('new-request-description'), DESCRIPTION)
  await screen.clickText(testId('request-workspace'), label('backlog.workspace.modeLocal'))
  await screen.click(testId('new-request-submit'))
  const card = await user.waitFor('o pedido entrar no quadro', EFFECT_TIMEOUT_MS, async () => (await reader.board()).items.find((item) => item.title === TITLE))
  state.delivery = card.id
  check('o pedido preenchido pelo usuário virou card no Backlog', card.origin === 'usuario' && card.column === 'Backlog', card)
}

async function checkTriage({ check, screen, reader, user, state }) {
  const id = state.delivery
  await screen.openCard(id)
  await screen.clickText(testId('plan-panel'), label('backlog.action.triar'))
  await screen.clickText(testId('plan-execution-style'), label('backlog.modal.executionStyleSolo'))
  await screen.clickText(TASK_DIALOG, label(PLAN_DIALOG_BUTTON))
  const first = await user.waitFor('o plano da triagem', PLAN_TIMEOUT_MS, async () => {
    const plan = await reader.plan(id)
    return lotsOf(plan).length > 0 && plan
  })
  await user.waitIdle('triagem')
  check('a triagem devolveu um plano com etapas', first.state === 'proposto' || first.state === 'vinculado', first)

  if (first.state === 'vinculado') return
  await screen.openCard(id)
  await screen.click(testId('plan-adjust-toggle'))
  await screen.fill(`${testId('plan-summary-card')} textarea`, `Quero exatamente ${STAGE_COUNT} etapas: uma para ${FIRST.file} e outra para ${SECOND.file}.`)
  await screen.clickText(testId('plan-summary-card'), label('backlog.planAdjust.submit'))
  await screen.closeDialogs()
  await user.waitFor('o plano ajustado', PLAN_TIMEOUT_MS, async () => {
    const plan = await reader.plan(id)
    return lotsOf(plan).length === STAGE_COUNT && plan.proposal !== first.proposal
  })
  await user.waitIdle('ajuste do plano')
  check('o ajuste pedido pelo usuário mudou o plano para duas etapas', lotsOf(await reader.plan(id)).length === STAGE_COUNT)
}

// Planejar não é executar: com o plano pronto e o time parado, o usuário precisa conseguir iniciar o card.
async function checkReadyToStart({ check, screen, reader, state }) {
  const card = await reader.card(state.delivery)
  const ready = ['Backlog', 'Ready'].includes(card.column)
  check('planejar não põe o card em andamento', ready, card.column)
  if (ready) return
  // A saída que resta ao usuário para um card preso: parar a execução que não existe e começar de novo.
  await screen.click(testId('stop-item'))
}

async function checkRun(ctx) {
  const { check, screen, reader, user, state } = ctx
  const id = state.delivery
  await screen.openCard(id)
  await checkReadyToStart(ctx)
  if (await screen.sees(testId('plan-accept-and-run'))) await screen.click(testId('plan-accept-and-run'))
  else {
    if (await screen.sees(testId('plan-accept'))) await screen.click(testId('plan-accept'))
    await screen.click(testId('run-item'))
  }
  await screen.closeDialogs()
  await user.waitFor('o card começar', EFFECT_TIMEOUT_MS, async () => !['Backlog', 'Ready'].includes((await reader.card(id)).column))
  const stages = await reader.stages(id)
  check('aprovar o plano criou uma etapa por lote', stages.length === lotsOf(await reader.plan(id)).length, stages)

  await screen.openThread(id)
  check('a thread mostra o andamento da execução', await screen.sees(testId('task-run-card'), EFFECT_TIMEOUT_MS))
  await user.waitFor('a entrega chegar à revisão', RUN_TIMEOUT_MS, async () => (await reader.card(id)).column === REVIEW_COLUMN)
  await user.waitIdle('execução do plano')
  const delivered = await Promise.all([FIRST, SECOND].map(({ file }) => linesOf(reader, id, file)))
  check('os dois arquivos estão no disco com o texto exato', delivered[0].join('\n') === FIRST.text && delivered[1].join('\n') === SECOND.text, delivered)
}

async function checkThreadQuestion({ check, screen, reader, user, state }) {
  if ((await reader.card(state.delivery)).column !== REVIEW_COLUMN) throw new Error('não há entrega em revisão para perguntar')
  await screen.openThread(state.delivery)
  const { messages, text } = await user.say(THREAD_QUESTION)
  check('na thread, o agente sabe o que entregou', [FIRST, SECOND].every(({ file }) => text.includes(file)), text)
  check('a pergunta e a resposta ficaram na thread do card', messages.every((message) => message.item_id !== null), messages)
  check('perguntar não tira a entrega da revisão', (await reader.card(state.delivery)).column === REVIEW_COLUMN)
  const inThread = (await screen.pageText()).includes(THREAD_QUESTION)
  await screen.openChannel(CHANNEL_NAME)
  const inChannel = (await screen.pageText()).includes(THREAD_QUESTION)
  await screen.openChannel(GENERAL)
  const inGeneral = (await screen.pageText()).includes(THREAD_QUESTION)
  check('a conversa da thread do card não vaza para os canais', inThread && !inChannel && !inGeneral, { inThread, inChannel, inGeneral })
}

async function checkReviewAndFinish({ check, screen, reader, user, state }) {
  const id = state.delivery
  if ((await reader.card(id)).column !== REVIEW_COLUMN) throw new Error('não há entrega em revisão para corrigir')
  const since = user.lastMessageId()
  await screen.openCard(id)
  await screen.click(testId('return-to-ready'))
  await screen.fill(testId('review-change-input'), `Acrescente em ${SECOND.file} uma segunda linha: "${EXTRA_LINE}".`)
  await screen.click(testId('review-send-change'))
  await screen.closeDialogs()
  const expected = `${SECOND.text}\n${EXTRA_LINE}`
  await user.waitFor('a correção pedida na revisão', RUN_TIMEOUT_MS, async () => (await linesOf(reader, id, SECOND.file)).join('\n') === expected)
  await user.waitFor('o card voltar para revisão', RUN_TIMEOUT_MS, async () => (await reader.card(id)).column === REVIEW_COLUMN)
  await user.waitIdle('correção da revisão')
  check('a mudança pedida na revisão foi feita sem mexer no outro arquivo', (await linesOf(reader, id, FIRST.file)).join('\n') === FIRST.text, user.messagesSince(since))

  await screen.openCard(id)
  await screen.click(testId('complete-item'))
  await user.waitFor('o card ser concluído', EFFECT_TIMEOUT_MS, async () => (await reader.card(id)).column === DONE_COLUMN)
  await screen.closeDialogs()
  const run = await user.waitFor('a execução encerrar', EFFECT_TIMEOUT_MS, async () => {
    const current = await reader.taskCard(id)
    return current.execution.endedAt != null && current
  })
  check('concluir encerra o card e a execução', run.phase === 'concluida', run.phase)
}

export const DELIVERY_SCENARIOS = [
  ['novo pedido pelo quadro', checkNewRequest],
  ['triagem e ajuste do plano', checkTriage],
  ['aprovar e implementar', checkRun],
  ['perguntar na thread', checkThreadQuestion],
  ['pedir mudança e concluir', checkReviewAndFinish],
]

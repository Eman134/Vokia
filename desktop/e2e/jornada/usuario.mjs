// O papel do usuário: conversa pelo campo de mensagem, responde decisões e permissões clicando nos cartões e espera o time.
import { sleep } from '../cdp-comum.mjs'
import { STORE } from '../store-acessor.mjs'
import { label, testId } from './tela.mjs'

const POLL_MS = 2000
// O time fica ocioso por instantes entre um turno e a passagem para o próximo agente.
const IDLE_READS = 4
const REPLY_TIMEOUT_MS = 10 * 60 * 1000
const IDLE_TIMEOUT_MS = 20 * 60 * 1000
// Fechar o painel perde as respostas parciais: a rodada volta à primeira pergunta.
const ROUND_ATTEMPTS = 3
const USER = 'user'
const GENERAL = 'geral'
const FALLBACK_ANSWER = 'Pode seguir com o que você recomendar.'
const PANEL = testId('decision-panel')
// Confirmar uma ação destrutiva é o objeto de um cenário: nunca se responde no automático.
const CONSENT_KIND = 'consentimento'
// Espelha CONSENT_DENY_ANSWER de src/features/decisions/decisionCopy.ts.
const CLOUD_CONSENT_DENY = 'Não ativar'
const CHOICE_KINDS = ['escolha', 'pergunta']
// Botão que o usuário aperta para seguir em frente em cada cartão sem opções de escolha.
const GO_AHEAD_LABEL = {
  permissao: 'decisions.approve',
  aprovacao: 'decisions.approve',
  plano: 'decisions.planApprove',
  acao_manual: 'decisions.manualDone',
}
const QUOTA_NOTICE = /quota reached|usage limit|hit your limit/i
const DECISIONS = STORE('decisions')
const TEAM = STORE('team')

export class QuotaError extends Error {}

export function createUser({ screen, evaluate, readDb, projectId }) {
  const answered = []

  // As listas da store são proxies do Vue, que o CDP devolve como objetos: em JSON elas voltam a ser listas.
  const pendingCards = async () =>
    JSON.parse(await evaluate(`JSON.stringify(${DECISIONS}.cards.map(({ key, kind, agent, title, options, questions, itemId, channelId, roomId }) => ({ key, kind, agent, title, options, itemId, channelId, roomId, questions: questions.map(({ title, options, recommended }) => ({ title, options, recommended })) })))`))

  async function locateCard(card) {
    const selector = testId(`decision-card-${card.key}`)
    if (await screen.sees(selector)) return selector
    await screen.closeDialogs()
    if (!(await screen.sees(PANEL))) {
      if (!(await screen.sees(testId('decisions-button')))) await screen.openChannel(GENERAL)
      await screen.click(testId('decisions-button'))
      // Dispensar um aviso no caminho conta como clique fora e pode fechar o painel.
      if (!(await screen.sees(PANEL))) await screen.click(testId('decisions-button'))
    }
    return `${PANEL} ${selector}`
  }

  // Lê a pergunta da vez na tela em vez de contar cliques: a rodada pode ser redesenhada no meio da resposta.
  async function answerRound(scope, questions, choice) {
    const review = `${scope} ${testId('question-round-review')}`
    for (let step = 0; step < questions.length * ROUND_ATTEMPTS && !(await screen.sees(review)); step += 1) {
      const title = (await screen.read(`${scope} ${testId('question-round-title')}`)).trim()
      const question = questions.find((entry) => entry.title.trim() === title) ?? questions[0]
      const option = question.options.includes(choice) ? choice : (question.recommended ?? question.options[0])
      if (!option) await screen.fill(`${scope} ${testId('question-round-text')} input`, FALLBACK_ANSWER)
      else if (!(await screen.seesPressed(scope, option))) await screen.clickText(scope, option)
      await screen.click(`${scope} ${testId('question-round-advance')}`)
    }
    if (!(await screen.sees(review))) throw new Error('a rodada de perguntas não chegou à revisão')
    await screen.click(`${scope} ${testId('question-round-advance')}`)
  }

  async function answerChoice(scope, card, choice) {
    const wanted = choice ?? card.options[0]
    if (wanted && card.options.includes(wanted)) await screen.clickText(scope, wanted)
    else await screen.fill(`${scope} input`, wanted ?? FALLBACK_ANSWER)
    await screen.clickText(scope, label(card.kind === 'escolha' ? 'decisions.choose' : 'decisions.answer'))
  }

  // `choice` é a opção ou o texto do botão; sem ela, o usuário aceita o caminho sugerido.
  async function answer(card, choice) {
    const scope = await locateCard(card)
    answered.push({ ...card, choice: choice ?? null })
    if (card.questions.length > 0) await answerRound(scope, card.questions, choice)
    else if (CHOICE_KINDS.includes(card.kind)) await answerChoice(scope, card, choice)
    else if (choice) await screen.clickText(scope, choice)
    else if (GO_AHEAD_LABEL[card.kind]) await screen.clickText(scope, label(GO_AHEAD_LABEL[card.kind]))
    else await screen.click(`${scope} ${testId('decision-dismiss')}`)
    // A resposta espera a janela de desfazer; "Enviar agora" a dispensa quando o cartão ainda está na tela.
    if (await screen.seesText(scope, label('decisions.sendNow'))) await screen.clickText(scope, label('decisions.sendNow'))
    // Aberto, o painel cobre o campo de mensagem.
    if (await screen.sees(PANEL, 0)) await screen.click(testId('decision-panel-close'))
  }

  async function answerRoutineCards(reserved) {
    for (const card of await pendingCards()) {
      if (reserved(card)) continue
      // A nuvem é recusada; as outras confirmações (excluir um card) são respondidas pelo cenário que as pediu.
      const refusal = card.options.includes(CLOUD_CONSENT_DENY) ? label('decisions.consentDeny') : undefined
      if (card.kind === CONSENT_KIND && !refusal) continue
      await answer(card, refusal)
    }
  }

  async function failOnQuota() {
    const notice = await evaluate(`${TEAM}.feed.map((entry) => String(entry.text ?? entry.message ?? '')).find((text) => ${QUOTA_NOTICE}.test(text)) ?? null`)
    if (notice !== null) throw new QuotaError(`a cota do Claude acabou durante a jornada: ${notice.slice(0, 200)}`)
  }

  async function waitFor(what, timeoutMs, probe, reserved = () => false) {
    const deadline = Date.now() + timeoutMs
    for (;;) {
      await answerRoutineCards(reserved)
      await failOnQuota()
      const value = await probe()
      if (value !== null && value !== undefined && value !== false) return value
      if (Date.now() > deadline) throw new Error(`tempo esgotado: ${what}`)
      await sleep(POLL_MS)
    }
  }

  const waitCard = (what, timeoutMs, matches) => waitFor(what, timeoutMs, async () => (await pendingCards()).find(matches), matches)

  async function waitIdle(what) {
    let idleReads = 0
    await waitFor(`time ocioso (${what})`, IDLE_TIMEOUT_MS, async () => {
      const idle = await evaluate(`Object.values(${TEAM}.states).every((state) => state === 'idle')`)
      idleReads = idle ? idleReads + 1 : 0
      return idleReads >= IDLE_READS
    })
  }

  const lastMessageId = () => readDb('SELECT COALESCE(MAX(id), 0) AS id FROM messages')[0].id
  const messagesSince = (since) =>
    readDb(`SELECT id, from_agent, to_agent, text, channel_id, item_id FROM messages WHERE project_id = ${projectId} AND id > ${since} ORDER BY id`)
  const repliesSince = (since) => messagesSince(since).filter((message) => message.from_agent !== USER)

  // Escreve na conversa aberta, espera alguém responder e o time parar; devolve o que entrou no histórico.
  async function say(text) {
    const since = lastMessageId()
    await screen.sendMessage(text)
    await waitFor(`resposta a "${text.slice(0, 60)}"`, REPLY_TIMEOUT_MS, () => repliesSince(since).length > 0)
    await waitIdle(text.slice(0, 60))
    const replies = repliesSince(since)
    return { messages: messagesSince(since), replies, text: replies.filter((reply) => reply.to_agent === USER).map((reply) => reply.text).join('\n') }
  }

  const rooms = () => readDb('SELECT id, title, project_id FROM ephemeral_rooms ORDER BY created_at')

  // Threads avulsas têm tabela própria de mensagens e não passam pela fila do time.
  const lastRoomMessageId = () => readDb('SELECT COALESCE(MAX(id), 0) AS id FROM ephemeral_messages')[0].id

  const lastRoomReply = (since) => readDb(`SELECT room_id, text FROM ephemeral_messages WHERE id > ${since} AND from_agent <> '${USER}' ORDER BY id DESC LIMIT 1`)[0]

  async function waitRoomReply(since, what) {
    await waitFor(`resposta na thread a "${what.slice(0, 60)}"`, REPLY_TIMEOUT_MS, () => lastRoomReply(since))
    await waitFor('a thread ficar livre', IDLE_TIMEOUT_MS, async () => !(await screen.sees(testId('ephemeral-stop-turn'))))
    // Quem recebeu a pergunta pode delegar: a resposta é a última fala, não a primeira.
    const reply = lastRoomReply(since)
    return { roomId: reply.room_id, text: reply.text }
  }

  async function sayInRoom(text) {
    const since = lastRoomMessageId()
    await screen.sendInRoom(text)
    return waitRoomReply(since, text)
  }

  return { answer, answered, lastMessageId, lastRoomMessageId, messagesSince, pendingCards, rooms, say, sayInRoom, waitCard, waitFor, waitIdle, waitRoomReply }
}

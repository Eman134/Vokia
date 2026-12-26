// Threads avulsas do projeto: cada uma guarda o próprio contexto, não vaza para canais, serve para trabalhar e pode virar card.
import { CHANNEL_NAME } from './conversa.mjs'
import { label, TASK_DIALOG, testId } from './tela.mjs'

const SECRET = 'tucano-7'
const TITLE = 'Conversa do tucano'
const GENERAL = 'geral'
const EFFECT_TIMEOUT_MS = 60000
const DECISION_TIMEOUT_MS = 10 * 60 * 1000
const CHOSEN_CURRENCY = 'Real'
const CARD_TITLE = 'Moeda da loja'
const ASK_SECRET = 'Qual palavra eu pedi para você guardar nesta conversa? Responda só a palavra ou, se eu não pedi nenhuma, "nenhuma".'

async function checkThreads({ check, screen, user, projectId, projectName }) {
  await screen.startThread(projectName)
  const first = await user.sayInRoom(`Guarde uma palavra só para esta conversa, sem salvar na memória do projeto: ${SECRET}. Responda apenas "guardado".`)
  const created = user.rooms().find((room) => room.id === first.roomId)
  check('a nova thread nasce no projeto escolhido', created?.project_id === projectId, created)

  await screen.startThread(projectName)
  const second = await user.sayInRoom(ASK_SECRET)
  check('outra thread não enxerga a conversa da primeira', second.roomId !== first.roomId && !second.text.includes(SECRET), second)

  await screen.openRoom(first.roomId)
  const back = await screen.contentText()
  check('a barra lateral volta à primeira thread com o histórico dela', back.includes(SECRET) && !back.includes(ASK_SECRET), back.slice(0, 1500))
  const again = await user.sayInRoom(ASK_SECRET)
  check('ao voltar, a thread mantém o contexto', again.roomId === first.roomId && again.text.includes(SECRET), again)

  const leaks = []
  for (const channel of [CHANNEL_NAME, GENERAL]) {
    await screen.openChannel(channel)
    if ((await screen.contentText()).includes(SECRET)) leaks.push(channel)
  }
  check('a conversa da thread não vaza para os canais', leaks.length === 0, leaks)

  await screen.openRoomMenu(first.roomId)
  await screen.click(testId('room-menu-rename'))
  await screen.fill(`${TASK_DIALOG} input`, TITLE)
  await screen.clickText(TASK_DIALOG, label('common.save'))
  const renamed = await user.waitFor('a thread ser renomeada', EFFECT_TIMEOUT_MS, () => user.rooms().some((room) => room.id === first.roomId && room.title === TITLE))
  check('renomear a thread muda o nome na barra lateral', renamed && (await screen.roomTitle(first.roomId)).includes(TITLE), user.rooms())

  await screen.openRoomMenu(second.roomId)
  await screen.clickText('[role="menu"]', label('workHub.discard'))
  await user.waitFor('a thread ser descartada', EFFECT_TIMEOUT_MS, () => user.rooms().every((room) => room.id !== second.roomId))
  check('descartar remove só a thread escolhida', user.rooms().some((room) => room.id === first.roomId) && !(await screen.seesRoom(second.roomId)), user.rooms())
}

// O agente pode completar o nome da opção, como em "Real (BRL)".
const optionOf = ({ options, questions }, wanted) => [options, ...questions.map((question) => question.options)].flat().find((option) => option.startsWith(wanted))

async function checkThreadWork({ check, screen, reader, user, projectName }) {
  await screen.startThread(projectName)
  const code = await user.sayInRoom('Leia src/carrinho.js e me diga, em uma frase, de qual arquivo ele importa a função de soma.')
  check('na thread o agente lê o código do projeto', code.text.includes('calculo.js'), code)

  await screen.sendInRoom(`Estou em dúvida entre ${CHOSEN_CURRENCY} e Dólar como moeda da loja. Me mostre um cartão de decisão com essas duas opções e, depois que eu responder, confirme qual foi a moeda.`)
  const card = await user.waitCard('o cartão de decisão da moeda', DECISION_TIMEOUT_MS, (pending) => optionOf(pending, CHOSEN_CURRENCY) !== undefined)
  check('a decisão pertence à thread em que foi pedida', card.roomId === code.roomId, card)
  const cardSelector = testId(`decision-card-${card.key}`)
  await screen.openChannel(GENERAL)
  const leaked = await screen.sees(cardSelector)
  await screen.openRoom(code.roomId)
  check('a decisão da thread aparece nela e não no canal', !leaked && (await screen.sees(cardSelector)), { leaked })

  const beforeAnswer = user.lastRoomMessageId()
  await user.answer(card, optionOf(card, CHOSEN_CURRENCY))
  const confirmed = await user.waitRoomReply(beforeAnswer, 'escolha da moeda')
  check('a resposta do cartão volta para a mesma thread', confirmed.roomId === code.roomId && confirmed.text.includes(CHOSEN_CURRENCY), confirmed)

  await screen.openRoomMenu(code.roomId)
  await screen.click(testId('room-menu-card'))
  await screen.fill(`${TASK_DIALOG} input`, CARD_TITLE)
  await screen.clickText(TASK_DIALOG, label('workHub.turnIntoCard'))
  const created = await user.waitFor('a thread virar card', EFFECT_TIMEOUT_MS, async () => (await reader.board()).items.find((item) => item.title === CARD_TITLE))
  check('transformar em card leva a thread para o Backlog', created.column === 'Backlog' && user.rooms().every((room) => room.id !== code.roomId), created)
  await screen.openThread(created.id)
  check('a thread do card mantém a conversa', (await screen.contentText()).includes('src/carrinho.js'))
  const recalled = await user.say('Qual moeda eu escolhi para a loja? Responda em uma palavra.')
  check('o agente continua a conversa dentro do card', recalled.text.includes(CHOSEN_CURRENCY), recalled.text)
}

export const THREAD_SCENARIOS = [
  ['conversar em threads', checkThreads],
  ['trabalhar pela thread', checkThreadWork],
]

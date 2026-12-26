// Conversa num canal: criar o canal, perguntar sobre o código, manter o contexto, lembrar, decidir e pausar um agente.
import { label, TASK_DIALOG, testId } from './tela.mjs'

export const PROJECT_FILES = {
  'README.md': '# Loja de teste\n\nProjeto usado pela jornada E2E.\n',
  'src/calculo.js': 'export function somarParcelas(parcelas) {\n  return parcelas.reduce((total, parcela) => total + parcela, 0)\n}\n',
  'src/carrinho.js': "import { somarParcelas } from './calculo.js'\n\nexport const totalDoCarrinho = (itens) => somarParcelas(itens.map((item) => item.preco))\n",
}
const CHANNEL = 'loja'
const OTHER_CHANNEL = 'avisos'
const GENERAL = 'geral'
const KEYWORD = 'girassol-42'
const CHOSEN_COLOR = 'Verde'
const DECISION_TIMEOUT_MS = 10 * 60 * 1000
const EFFECT_TIMEOUT_MS = 60000

async function createChannel(screen, name, memberNames) {
  await screen.click(testId('work-hub-new-channel'))
  await screen.fill('#channel-name', name)
  for (const member of memberNames) await screen.click(`${TASK_DIALOG} label:has(input[value="${member}"])`)
  await screen.clickText(TASK_DIALOG, label('channels.createChannel'))
}

async function checkChannels({ check, screen, reader, user, projectName, state }) {
  await screen.showProjectChannels(projectName)
  await createChannel(screen, CHANNEL, ['ember', state.worker])
  await createChannel(screen, OTHER_CHANNEL, ['ember', state.worker])
  const created = await user.waitFor('os canais aparecerem', EFFECT_TIMEOUT_MS, async () => {
    const channels = await reader.channels()
    const pair = [CHANNEL, OTHER_CHANNEL].map((name) => channels.find((channel) => channel.name === name))
    return pair.every(Boolean) && pair
  })
  state.channel = created[0]
  check('o usuário cria canais pelo diálogo, com os membros marcados', created.every((channel) => channel.members.length === 2), created)
}

async function checkQuestions({ check, screen, user, state }) {
  await screen.openChannel(CHANNEL)
  const first = await user.say('Oi! Dá uma olhada em src/calculo.js e me conta, em uma frase, o que a função de lá faz.')
  check('o agente leu o código e explicou a função', /\bsom(a|ar|e|ando)\b/i.test(first.text), first.text)
  const second = await user.say('E qual arquivo do projeto usa ela?')
  check('a pergunta seguinte é entendida pelo contexto da conversa', second.text.includes('carrinho.js'), second.text)

  const strays = [...first.messages, ...second.messages].filter((message) => message.item_id === null && message.channel_id !== state.channel.id)
  check('a conversa ficou gravada no canal em que aconteceu', strays.length === 0, strays)
  const mark = 'E qual arquivo do projeto usa ela?'
  const here = (await screen.pageText()).includes(mark)
  await screen.openChannel(OTHER_CHANNEL)
  const inOther = (await screen.pageText()).includes(mark)
  await screen.openChannel(GENERAL)
  const inGeneral = (await screen.pageText()).includes(mark)
  check('a conversa aparece no canal dela e não vaza para os outros', here && !inOther && !inGeneral, { here, inOther, inGeneral })
}

async function checkMemory({ check, screen, reader, user }) {
  await screen.openChannel(CHANNEL)
  await screen.sendMessage(`/lembrar A palavra-chave das entregas da loja é ${KEYWORD}`)
  const saved = await user.waitFor('a memória ser gravada', EFFECT_TIMEOUT_MS, async () => (await reader.memories()).some((memory) => memory.fact.includes(KEYWORD)))
  check('/lembrar guarda o fato no projeto', saved)
  await screen.openChannel(GENERAL)
  const { text } = await user.say('Qual é a palavra-chave das entregas da loja que eu pedi para lembrar?')
  check('o time recupera a memória em outro canal', text.includes(KEYWORD), text)
}

async function checkDecision({ check, screen, user, state }) {
  await screen.openChannel(CHANNEL)
  const since = user.lastMessageId()
  await screen.sendMessage(`Estou em dúvida entre Azul e ${CHOSEN_COLOR} para a cor principal da loja. Me mostre um cartão de decisão com essas duas opções para eu escolher e, depois que eu responder, confirme qual foi a cor.`)
  const card = await user.waitCard('o cartão de decisão das cores', DECISION_TIMEOUT_MS, ({ options, questions }) =>
    // O agente escolhe o formato: cartão simples ou rodada de perguntas.
    [options, ...questions.map((question) => question.options)].flat().includes(CHOSEN_COLOR))
  check('a decisão abriu no canal do pedido', card.channelId === state.channel.id, card)
  const beforeAnswer = user.lastMessageId()
  await user.answer(card, CHOSEN_COLOR)
  const confirmed = await user.waitFor('o agente retomar depois da escolha', DECISION_TIMEOUT_MS, () =>
    user.messagesSince(beforeAnswer).some((message) => message.from_agent !== 'user' && message.text.toLowerCase().includes(CHOSEN_COLOR.toLowerCase())))
  await user.waitIdle('escolha da cor')
  check('o agente seguiu com a opção que o usuário clicou', confirmed, user.messagesSince(since))
}

async function checkBtw({ check, screen, user }) {
  await screen.openChannel(CHANNEL)
  const since = user.lastMessageId()
  await screen.sendMessage('/btw Quanto é 17 + 25? Responda só com o número.')
  const answered = await user.waitFor('a resposta do /btw', DECISION_TIMEOUT_MS, async () => (await screen.read(testId('btw-window'))).includes('42'))
  check('/btw responde na janela própria, sem entrar na conversa', answered && user.messagesSince(since).length === 0, user.messagesSince(since))
  await screen.click(`${testId('btw-window')} button[aria-label="${label('team.btw.closeAria')}"]`)
}

async function checkPause({ check, screen, reader, user, state }) {
  await screen.openChannel(CHANNEL)
  const isPaused = async () => (await reader.pauses()).some((pause) => pause.agent === state.worker)
  await screen.sendMessage(`/pausar ${state.worker}`)
  const paused = await user.waitFor('o agente pausar', EFFECT_TIMEOUT_MS, isPaused)
  await screen.sendMessage(`/pausar ${state.worker}`)
  const resumed = await user.waitFor('o agente retomar', EFFECT_TIMEOUT_MS, async () => !(await isPaused()))
  check('/pausar pausa o agente e, repetido, o retoma', paused && resumed)
  const { replies } = await user.say(`@${state.workerName} está por aí? Responda só "presente".`)
  check('o agente mencionado responde depois de retomado', replies.some((reply) => reply.from_agent.startsWith(state.worker)), replies)
}

export const CHANNEL_NAME = CHANNEL
export const CONVERSATION_SCENARIOS = [
  ['criar canais', checkChannels],
  ['perguntas sobre o código', checkQuestions],
  ['memória do projeto', checkMemory],
  ['decisão por cartão', checkDecision],
  ['pergunta /btw', checkBtw],
  ['pausar e retomar um agente', checkPause],
]

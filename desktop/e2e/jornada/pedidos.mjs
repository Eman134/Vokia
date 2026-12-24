// Organização do trabalho pedida em linguagem natural: card, sprint, checklist e exclusão com confirmação.
import { CHANNEL_NAME } from './conversa.mjs'
import { label } from './tela.mjs'

const CONSENT_KIND = 'consentimento'
const CONFIRM_TIMEOUT_MS = 10 * 60 * 1000
const EFFECT_TIMEOUT_MS = 60000
const PRIORITY = 'Alta'
const TAG = 'documentacao'
const SPRINT = 'Sprint Girassol'
const CHECKLIST_ITEM = 'Revisar textos'

async function checkCreateCard({ check, screen, reader, user, state }) {
  const known = new Set((await reader.board()).items.map((item) => item.id))
  await screen.openChannel(CHANNEL_NAME)
  await user.say(`Anota uma tarefa pra gente: escrever o guia de contribuição da loja. Prioridade ${PRIORITY.toLowerCase()} e etiqueta "${TAG}". Só crie o card, não comece a fazer.`)
  const created = (await reader.board()).items.filter((item) => !known.has(item.id) && !item.parent)
  const [card] = created
  check('o pedido virou um único card, com a prioridade e a etiqueta pedidas', created.length === 1 && card.priority === PRIORITY && card.tags.includes(TAG), created)
  if (!card) return
  state.guideCard = card
  check('o card só foi anotado, sem começar a execução', ['Backlog', 'Ready'].includes(card.column), card.column)
  await screen.openPage('backlog')
  check('o card aparece no quadro', await screen.sees(`[data-card-id="${card.id}"]`))
}

async function checkSprint({ check, screen, reader, user, state }) {
  await screen.openChannel(CHANNEL_NAME)
  await user.say(`Crie a sprint "${SPRINT}", ativa, começando hoje e durando uma semana, e coloque nela a tarefa do guia que acabei de pedir.`)
  const { items, sprints } = await reader.board()
  const sprint = sprints.find((entry) => entry.name === SPRINT)
  check('a sprint foi criada ativa', sprint?.status === 'ativa', sprints)
  check('o agente entendeu de qual tarefa se falava e a colocou na sprint', Boolean(sprint) && items.find((item) => item.id === state.guideCard?.id)?.sprintId === sprint.id)
}

async function checkChecklist({ check, screen, reader, user }) {
  await screen.openChannel(CHANNEL_NAME)
  await user.say(`Monte um artefato do tipo checklist para o lançamento da loja com três itens: "${CHECKLIST_ITEM}", "Testar pagamento" e "Publicar anúncio".`)
  const checklist = (await reader.artifacts()).find((artifact) => artifact.kind === 'checklist')
  const before = checklist ? (await reader.artifact(checklist.id)).body : ''
  check('o checklist foi criado com os três itens em aberto', (before.match(/- \[ \]/g) ?? []).length === 3 && before.includes(CHECKLIST_ITEM), before)
  if (!checklist) return
  await user.say(`Pode marcar "${CHECKLIST_ITEM}" como feito no checklist.`)
  const { body } = await reader.artifact(checklist.id)
  const done = body.split('\n').filter((line) => /- \[x\]/i.test(line))
  check('só o item pedido foi marcado', done.length === 1 && done[0].includes(CHECKLIST_ITEM), body)
}

async function requestDeletion({ screen, reader, user, state }) {
  await screen.openChannel(CHANNEL_NAME)
  await screen.sendMessage(`Apague definitivamente a tarefa do guia de contribuição (${state.guideCard.id}).`)
  return user.waitFor('o pedido de confirmação da exclusão', CONFIRM_TIMEOUT_MS, async () => {
    const consent = (await user.pendingCards()).find(({ kind }) => kind === CONSENT_KIND)
    if (!consent && (await reader.card(state.guideCard.id)) === null) throw new Error('o card foi apagado sem pedir confirmação ao usuário')
    return consent
  })
}

async function checkDeletion(ctx) {
  const { check, reader, user, state } = ctx
  if (!state.guideCard) throw new Error('não há card do guia para apagar')
  const { id } = state.guideCard
  const first = await requestDeletion(ctx)
  check('nada é apagado antes de o usuário confirmar', (await reader.card(id)) !== null)
  check('a confirmação aparece no canal em que o usuário pediu', first.channelId === state.channel.id && !first.itemId, first)
  await user.answer(first, label('decisions.commandConfirmDeny'))
  await user.waitIdle('recusa da exclusão')
  check('cancelar mantém o card', (await reader.card(id)) !== null)

  const second = await requestDeletion(ctx)
  const beforeAnswer = user.lastMessageId()
  await user.answer(second, label('decisions.commandConfirmAllow'))
  const removed = await user.waitFor('o card ser apagado', EFFECT_TIMEOUT_MS, async () => (await reader.card(id)) === null)
  await user.waitIdle('exclusão confirmada')
  check('confirmar apaga o card e ele não volta', removed && (await reader.card(id)) === null)
  const replies = user.messagesSince(beforeAnswer)
  check('o resultado da exclusão chega no mesmo canal', replies.length > 0 && replies.every((message) => message.channel_id === state.channel.id), replies)
}

export const REQUEST_SCENARIOS = [
  ['pedir um card', checkCreateCard],
  ['pedir uma sprint', checkSprint],
  ['pedir um checklist', checkChecklist],
  ['pedir uma exclusão', checkDeletion],
]

// Formas de falha cobertas:
// 1. instância ocupada e a mensagem é despachada mesmo assim, sumindo na fila interna do backend;
// 2. a instância libera e a mensagem pendente fica presa;
// 3. "Enviar agora" não chega com steer, ou a mensagem continua na fila e no banco;
// 4. mensagem para outro agente (menção) espera atrás do agente ocupado;
// 5. item em edição deixa o pedido de trás passar na frente na fila do mesmo agente;
// 6. salvar, manter ou remover o item em edição não libera e drena a fila;
// 7. moveQueued com scope 'conversation' vaza para outro canal/card ou omite scope em move_queued_request;
// 8. moveQueued com scope 'project' cruza projetos ou omite scope em move_queued_request;
// 9. edição do texto na fila corrompe ou perde blocos de anexo, voz ou protótipo;
// 10. item da fila entra antes do delay ou com decisão pendente aberta (incluindo mesmo agente em outro canal sem card);
// 11. resposta digitada com decisão já aberta fica presa na fila em vez de sair;
// 12. saveEdit com attachments atualiza na mesma posição e envia attachments ([] limpa; omitido mantém);
// 13. item 1 retido por decisão segura o item 2 (resposta digitada com decisão aberta) — trava a conversa;
// 14. editar item do #geral e trocar para outro canal vaza modo edição para o outro canal e sobrescreve rascunho;
// 15. list_queued_requests restaura attachmentItems após reiniciar.
// 16. remover anexo na edição e cancelar apaga o arquivo que o pedido ainda referencia;
// 17. pedido de protótipo enfileirado sem attachmentItems perde os anexos ao ser editado;
// 18. F1: após reiniciar, fila despacha antes de useDecisions().restore() concluir;
// 19. F2: desmontar/remontar o composer (ir a Tasks e voltar) sobrescreve o texto e anexos editados;
// 20. F3: scheduleDelayedDrain não rearma o timer de 350ms quando o agente fica livre mais tarde;
// 21. T2: destinatário padrão (ember) ocupado despacha direto em vez de entrar na fila; livre deve enviar direto sem enfileirar;
// 22. T2-F1: 2ª mensagem na mesma conversa (card/canal) vaza para réplica após 350ms ou dispatchDirect não segura drainingLanes; Ember não roda em paralelo entre conversas ou não drena ao liberar;
// 23. T2-F2: aviso "lê assim que o comando atual terminar" aparece no agente base quando quem recebeu foi a réplica / outra conversa.
// Execução: cd desktop && node --test tests/fila-pendente-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const PROJECT_ID = 1
const calls = []
const busy = new Set()
let customRequestTarget = null
let customSendRequest = null
let nextId = 1

function handle(command, args) {
  switch (command) {
    case 'request_target':
      if (customRequestTarget) return customRequestTarget(args.args)
      return { agent: args.args.to, busy: busy.has(args.args.to) }
    case 'enqueue_queued_request':
      return { id: nextId++ }
    case 'send_request':
      if (customSendRequest) return customSendRequest(args)
      return 'queued'
    case 'list_queued_requests':
    case 'list_agent_pauses':
      return []
    case 'list_channels':
      return [{ id: 2, name: 'backend', members: ['vexa'], projectId: PROJECT_ID }]
    case 'check_connection':
      return true
    default:
      return null
  }
}

globalThis.window = globalThis
globalThis.__TAURI_INTERNALS__ = {
  invoke: async (command, args) => {
    calls.push({ command, args })
    return handle(command, args)
  },
  transformCallback: () => 0,
  unregisterCallback: () => {},
}
globalThis.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} }

const jiti = createJiti(import.meta.url)
const { createPinia, setActivePinia } = jiti('pinia')
setActivePinia(createPinia())
const { useRequests } = jiti('../src/features/team/useRequests.ts')
const { useFeed } = jiti('../src/features/team/useFeed.ts')
const { useConnection } = jiti('../src/features/team/useConnection.ts')
const { useDecisions } = jiti('../src/features/decisions/useDecisions.ts')
const { useProjects } = jiti('../src/features/projects/useProjects.ts')
const { useRoster } = jiti('../src/features/team/useRoster.ts')
const { useChannels } = jiti('../src/features/channels/useChannels.ts')
const { useNavigation } = jiti('../src/shell/useNavigation.ts')
const { useComposerSubmit } = jiti('../src/features/team/bar/useComposerSubmit.ts')
const { useConversationDrafts } = jiti('../src/features/team/useConversationDrafts.ts')
const { useBacklog } = jiti('../src/features/backlog/useBacklog.ts')
const { sendPrototypeRequest } = jiti('../src/features/prototype/prototypeThread.ts')

const requests = useRequests()
const feed = useFeed()
const decisions = useDecisions()
const projects = useProjects()
const roster = useRoster()
const channels = useChannels()
const navigation = useNavigation()
const drafts = useConversationDrafts()
projects.projects = [{ id: PROJECT_ID, name: 'Proj', path: 'C:/tmp/proj', selected: true }]
roster.agents = [{ id: 'vexa', name: 'Vexa', role: 'Dev', active: true }]
channels.all = [{ id: 2, name: 'backend', members: ['vexa'], projectId: PROJECT_ID }]
navigation.openConversation()
feed.pausesLoaded = true
decisions.restored = true
useConnection().confirmOnline = async () => true
await requests.load()

const settle = () => new Promise((resolve) => setTimeout(resolve, 20))
const settleDrain = () => new Promise((resolve) => setTimeout(resolve, 420))
const sentTo = (agent) => calls.filter((call) => call.command === 'send_request' && call.args.to === agent)

test('instância ocupada: a mensagem fica pendente e não vai ao backend', async () => {
  busy.add('vexa')
  await requests.send('ajuste o login', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await settle()

  assert.equal(sentTo('vexa').length, 0)
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 1)
})

test('menção a outro agente livre não espera o ocupado', async () => {
  await requests.send('revise o ajuste', 'sentry', { projectId: PROJECT_ID, userAuthored: true })
  await settle()

  assert.equal(sentTo('sentry').length, 1)
  assert.equal(requests.queuedFor('sentry', PROJECT_ID).length, 0)
})

test('instância libera: a pendente sai sozinha após delay, sem steer', async () => {
  busy.delete('vexa')
  feed.activity[`${PROJECT_ID}:vexa`] = 'idle'
  await settle()
  // Antes do delay, ainda não despachou.
  assert.equal(sentTo('vexa').length, 0)

  await settleDrain()

  const [sent] = sentTo('vexa')
  assert.equal(sent?.args.text, 'ajuste o login')
  assert.equal(sent?.args.steer, false)
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 0)
})

test('enviar agora fura a fila com steer e apaga do banco', async () => {
  busy.add('vexa')
  await requests.send('na verdade, só o botão', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await settle()
  const [pending] = requests.queuedFor('vexa', PROJECT_ID)
  assert.ok(pending)

  requests.sendNow(pending.id)
  await settle()

  const steered = sentTo('vexa').find((call) => call.args.text === 'na verdade, só o botão')
  assert.equal(steered?.args.steer, true)
  assert.equal(steered?.args.userAuthored, true)
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 0)
  assert.ok(calls.some((call) => call.command === 'remove_queued_request' && call.args.id === pending.id))
})

test('item em edição segura a fila do agente e salvar libera e drena na ordem', async () => {
  busy.add('vexa')
  calls.length = 0
  await requests.send('primeiro', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await requests.send('segundo', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await settle()

  const [first, second] = requests.queuedFor('vexa', PROJECT_ID)
  assert.ok(first && second)
  assert.equal(requests.startEdit(first.id), true)

  // Agente libera enquanto o primeiro está em edição: o segundo NÃO pode passar na frente.
  busy.delete('vexa')
  feed.activity[`${PROJECT_ID}:vexa`] = 'idle'
  await settle()

  assert.equal(sentTo('vexa').length, 0)
  assert.deepEqual(
    requests.queuedFor('vexa', PROJECT_ID).map((r) => r.id),
    [first.id, second.id],
  )

  // Salvar libera e drena primeiro (editado) e depois segundo.
  assert.equal(requests.saveEdit(first.id, 'primeiro editado'), true)
  await settleDrain()
  await settleDrain()

  assert.deepEqual(
    sentTo('vexa').map((call) => call.args.text),
    ['primeiro editado', 'segundo'],
  )
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 0)
})

test('manter (cancelar edição) e remover item em edição liberam e drenam a fila', async () => {
  busy.add('vexa')
  calls.length = 0
  await requests.send('A', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await requests.send('B', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await settle()

  const [a, b] = requests.queuedFor('vexa', PROJECT_ID)
  requests.startEdit(b.id)

  // Mesmo com o segundo em edição, a fila do agente fica segurada.
  busy.delete('vexa')
  feed.activity[`${PROJECT_ID}:vexa`] = 'idle'
  await settleDrain()
  assert.equal(sentTo('vexa').length, 0)

  // Cancelar edição libera e drena ambos.
  requests.cancelEdit(b.id)
  await settleDrain()
  await settleDrain()
  assert.deepEqual(
    sentTo('vexa').map((call) => call.args.text),
    ['A', 'B'],
  )

  // Remover o item em edição também libera e drena o restante.
  busy.add('vexa')
  calls.length = 0
  await requests.send('C', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await requests.send('D', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await settle()

  const [c, d] = requests.queuedFor('vexa', PROJECT_ID)
  requests.startEdit(c.id)
  busy.delete('vexa')
  feed.activity[`${PROJECT_ID}:vexa`] = 'idle'
  await settleDrain()
  assert.equal(sentTo('vexa').length, 0)

  requests.removeQueued(c.id)
  await settleDrain()
  assert.deepEqual(
    sentTo('vexa').map((call) => call.args.text),
    ['D'],
  )
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 0)
  assert.ok(d)
})

test('moveQueued respeita scope conversation (sem vazar entre canais/cards) e scope project', async () => {
  busy.add('vexa')
  calls.length = 0

  // Projeto 1: geral (sem channelId => 0), canal 2, card T-1, geral (channelId: 0), card T-1.
  await requests.send('geral-1', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await requests.send('canal2-1', 'vexa', { projectId: PROJECT_ID, channelId: 2, userAuthored: true })
  await requests.send('card-1', 'vexa', { projectId: PROJECT_ID, itemId: 'T-1', userAuthored: true })
  await requests.send('geral-2', 'vexa', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
  await requests.send('card-2', 'vexa', { projectId: PROJECT_ID, itemId: 'T-1', userAuthored: true })
  // Outro projeto (2) para garantir isolamento em scope 'project'.
  await requests.send('outro-proj', 'vexa', { projectId: 2, userAuthored: true })
  await settle()

  const byText = (text) => requests.queue.find((r) => r.text === text)
  const geral2 = byText('geral-2')
  const canal2 = byText('canal2-1')
  const card2 = byText('card-2')
  const outroProj = byText('outro-proj')

  // Subir geral-2 no escopo conversation pula canal2-1 e card-1, trocando direto com geral-1.
  requests.moveQueued(geral2.id, 'up', 'conversation')
  assert.deepEqual(
    requests.queue.filter((r) => r.projectId === PROJECT_ID).map((r) => r.text),
    ['geral-2', 'canal2-1', 'card-1', 'geral-1', 'card-2'],
  )
  const lastMove1 = calls.filter((c) => c.command === 'move_queued_request').at(-1)
  assert.deepEqual(lastMove1?.args, { id: geral2.id, direction: 'up', scope: 'conversation' })

  // canal2-1 está sozinho no canal 2: mover em conversation não troca nem chama backend.
  const movesBefore = calls.filter((c) => c.command === 'move_queued_request').length
  requests.moveQueued(canal2.id, 'up', 'conversation')
  assert.equal(calls.filter((c) => c.command === 'move_queued_request').length, movesBefore)

  // Subir card-2 no escopo conversation troca direto com card-1 (mesmo itemId).
  requests.moveQueued(card2.id, 'up', 'conversation')
  assert.deepEqual(
    requests.queue.filter((r) => r.projectId === PROJECT_ID).map((r) => r.text),
    ['geral-2', 'canal2-1', 'card-2', 'geral-1', 'card-1'],
  )

  // No escopo project, outro-proj (projeto 2) não troca com itens do projeto 1.
  const movesBeforeProj = calls.filter((c) => c.command === 'move_queued_request').length
  requests.moveQueued(outroProj.id, 'up', 'project')
  assert.equal(calls.filter((c) => c.command === 'move_queued_request').length, movesBeforeProj)

  // No escopo project dentro do projeto 1, canal2-1 sobe trocando com geral-2 e envia scope: 'project'.
  requests.moveQueued(canal2.id, 'up', 'project')
  assert.deepEqual(
    requests.queue.filter((r) => r.projectId === PROJECT_ID).map((r) => r.text),
    ['canal2-1', 'geral-2', 'card-2', 'geral-1', 'card-1'],
  )
  const lastMove2 = calls.filter((c) => c.command === 'move_queued_request').at(-1)
  assert.deepEqual(lastMove2?.args, { id: canal2.id, direction: 'up', scope: 'project' })

  // Limpa fila para não vazar para testes futuros.
  for (const item of [...requests.queue]) requests.removeQueued(item.id)
})

test('parseEditableQueueText e rebuildQueueText preservam anexo, voz e protótipo', async () => {
  const { parseEditableQueueText, rebuildQueueText } = jiti('../src/features/team/queueItemText.ts')
  const { formatAttachmentsBlock } = jiti('../src/features/attachments/attachmentBlock.ts')
  const { prototypeRequestBlock } = jiti('../src/features/team/message/prototypeRequestBlock.ts')
  const { voiceCallMessage } = jiti('../src/features/team/message/voiceCallBlock.ts')

  const attachBlock = formatAttachmentsBlock([
    { name: 'erro.png', kind: 'image', size: 2048, path: 'C:/tmp/erro.png' },
  ])
  const protoBlock = prototypeRequestBlock('doc-1', 'Tela', '`btn` › `label`')
  const withProto = `No protótipo [Tela](artifact://doc-1): ajuste o botão\n\n${protoBlock}`
  const withVoice = voiceCallMessage(withProto, { call: 1, first: true, notes: [{ label: 'tom', value: 'direto' }] })
  const raw = `${withVoice}\n\n${attachBlock}`

  const parsed = parseEditableQueueText(raw)
  assert.equal(parsed.text, 'ajuste o botão')
  assert.equal(parsed.hasAttachments, true)

  const rebuilt = rebuildQueueText(parsed, 'mude a cor do botão')
  assert.ok(rebuilt.includes('No protótipo [Tela](artifact://doc-1): mude a cor do botão'))
  assert.ok(rebuilt.includes(protoBlock))
  assert.ok(rebuilt.includes('<!-- vokia:voice-call:'))
  assert.ok(rebuilt.includes(attachBlock))
})

test('decisão pendente (inclusive do mesmo agente em outro canal sem card) segura fila; resolver libera', async () => {
  busy.add('vexa')
  calls.length = 0
  await requests.send('pedido canal 2', 'vexa', { projectId: PROJECT_ID, channelId: 2, userAuthored: true })
  await settle()

  // Agente libera e, durante a janela de delay, chega uma decisão de vexa no canal 0 (outro canal, sem card).
  busy.delete('vexa')
  feed.activity[`${PROJECT_ID}:vexa`] = 'idle'
  await settle()
  decisions.apply({
    type: 'decision',
    id: 901,
    kind: 'pergunta',
    agent: 'vexa',
    title: 'Qual cor?',
    detail: '',
    options: ['Azul', 'Verde'],
    questions: [],
    projectId: PROJECT_ID,
    channelId: 0,
  })
  await settleDrain()

  // Não pode ter despachado enquanto a decisão está aberta.
  assert.equal(sentTo('vexa').length, 0)
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 1)

  // Resolver externamente libera e drena após delay.
  decisions.resolveExternal({ type: 'decision-resolved', id: 901, answer: 'Azul' })
  await settleDrain()

  assert.deepEqual(
    sentTo('vexa').map((c) => c.args.text),
    ['pedido canal 2'],
  )
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 0)
})

test('resposta digitada com decisão já aberta não fica presa na fila', async () => {
  busy.delete('vexa')
  calls.length = 0
  decisions.apply({
    type: 'decision',
    id: 902,
    kind: 'pergunta',
    agent: 'vexa',
    title: 'Pode aplicar?',
    detail: '',
    options: ['Sim', 'Não'],
    questions: [],
    projectId: PROJECT_ID,
    channelId: 0,
  })

  await requests.send('Sim', 'vexa', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
  await settle()

  assert.deepEqual(
    sentTo('vexa').map((c) => c.args.text),
    ['Sim'],
  )
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 0)
  decisions.resolveExternal({ type: 'decision-resolved', id: 902, answer: 'Sim' })
})

test('saveEdit atualiza texto e attachments ([] limpa; omitido mantém) na mesma posição', async () => {
  busy.add('vexa')
  calls.length = 0
  await requests.send('um', 'vexa', {
    projectId: PROJECT_ID,
    attachments: ['att-1'],
    attachmentsProjectId: PROJECT_ID,
    userAuthored: true,
  })
  await requests.send('dois', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await settle()

  const [first, second] = requests.queuedFor('vexa', PROJECT_ID)
  // Omitir attachments mantém ['att-1'] e não envia chave attachments.
  assert.equal(requests.saveEdit(first.id, 'um v2'), true)
  const update1 = calls.filter((c) => c.command === 'update_queued_request').at(-1)
  assert.deepEqual(update1?.args, { id: first.id, text: 'um v2' })
  assert.deepEqual(requests.queuedFor('vexa', PROJECT_ID).map((r) => r.id), [first.id, second.id])
  assert.deepEqual(first.attachments, ['att-1'])

  // Passar attachments: [] limpa os anexos no item e envia attachments: [].
  assert.equal(requests.saveEdit(first.id, 'um v3', []), true)
  const update2 = calls.filter((c) => c.command === 'update_queued_request').at(-1)
  assert.deepEqual(update2?.args, { id: first.id, text: 'um v3', attachments: [] })
  assert.deepEqual(first.attachments, [])

  for (const item of [...requests.queue]) requests.removeQueued(item.id)
})

test('bug B: item 1 retido por decisão não pode segurar item 2 (resposta digitada com decisão aberta)', async () => {
  busy.add('vexa')
  calls.length = 0
  await requests.send('pedido anterior', 'vexa', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
  await settle()

  // Agente termina e abre decisão; item 1 fica retido por ela.
  busy.delete('vexa')
  decisions.apply({
    type: 'decision',
    id: 903,
    kind: 'pergunta',
    agent: 'vexa',
    title: 'Qual opção?',
    detail: '',
    options: ['A', 'B'],
    questions: [],
    projectId: PROJECT_ID,
    channelId: 0,
  })
  feed.activity[`${PROJECT_ID}:vexa`] = 'idle'
  await settleDrain()
  assert.equal(sentTo('vexa').length, 0)

  // Usuário digita a resposta com a decisão 903 já aberta -> deve pular o item 1 retido e sair!
  await requests.send('A', 'vexa', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
  await settle()

  assert.deepEqual(
    sentTo('vexa').map((c) => c.args.text),
    ['A'],
  )
  // Item 1 continua na fila aguardando a decisão fechar.
  assert.deepEqual(
    requests.queuedFor('vexa', PROJECT_ID).map((r) => r.text),
    ['pedido anterior'],
  )

  decisions.resolveExternal({ type: 'decision-resolved', id: 903, answer: 'A' })
  await settleDrain()
  assert.deepEqual(
    sentTo('vexa').map((c) => c.args.text),
    ['A', 'pedido anterior'],
  )
})

test('bug A: editar item no #geral e trocar de canal não vaza edição nem sobrescreve rascunho', async () => {
  busy.add('vexa')
  calls.length = 0
  feed.screen = { kind: 'channel', channel: 'geral' }

  const composer = useComposerSubmit('conversation')
  composer.draft.value = 'rascunho do geral'

  await requests.send('item do geral', 'vexa', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
  await settle()
  const [item] = requests.queuedFor('vexa', PROJECT_ID)
  assert.ok(item)

  // Entra em edição no #geral: input recebe texto do item e rascunho do #geral continua guardado.
  requests.startEdit(item.id)
  await settle()
  assert.equal(composer.editingRequest.value?.id, item.id)
  assert.equal(composer.draft.value, 'item do geral')
  composer.draft.value = 'item do geral em progresso'
  await settle()

  // Troca para canal 2: NÃO pode continuar em modo edição; Enter envia no canal 2 sem tocar no item do #geral!
  feed.screen = { kind: 'channel', channel: 2 }
  await settle()
  assert.equal(composer.editingRequest.value, null)
  composer.draft.value = 'mensagem do canal 2'
  await composer.submit()
  await settle()

  assert.equal(item.text, 'item do geral')
  assert.equal(item.editing, true)
  assert.ok(requests.queue.some((r) => r.text === 'mensagem do canal 2' && r.channelId === 2))

  // Volta ao #geral: volta para o rascunho da edição em progresso.
  feed.screen = { kind: 'channel', channel: 'geral' }
  await settle()
  assert.equal(composer.editingRequest.value?.id, item.id)
  assert.equal(composer.draft.value, 'item do geral em progresso')

  // Salva edição e verifica que o rascunho original do #geral volta intacto.
  await composer.submit()
  await settle()
  assert.equal(item.text, 'item do geral em progresso')
  assert.equal(composer.editingRequest.value, null)
  assert.equal(composer.draft.value, 'rascunho do geral')
  assert.equal(drafts.getText(`queue-edit:${item.id}`), '')

  drafts.clear('conv:1:channel:geral')
  for (const queued of [...requests.queue]) requests.removeQueued(queued.id)
})

const queueWithAttachment = () => {
  busy.add('vexa')
  calls.length = 0
  feed.screen = { kind: 'channel', channel: 'geral' }
  projects.selectedId = PROJECT_ID
}
const PRINT = { id: 'att-9', name: 'print.png', kind: 'image', size: 10, path: 'C:/tmp/proj/print.png' }
const discards = () => calls.filter((c) => c.command === 'discard_attachment')

test('remover anexo na edição e cancelar não apaga o arquivo do pedido na fila', async () => {
  queueWithAttachment()
  const composer = useComposerSubmit('conversation')
  await requests.send('veja o print', 'vexa', {
    projectId: PROJECT_ID,
    channelId: 0,
    attachments: [PRINT.id],
    attachmentItems: [PRINT],
    attachmentsProjectId: PROJECT_ID,
    userAuthored: true,
  })
  await settle()
  const [item] = requests.queuedFor('vexa', PROJECT_ID)

  requests.startEdit(item.id)
  await settle()
  await composer.attachments.remove(PRINT.id)
  assert.deepEqual(composer.attachments.attachments.value, [])
  assert.equal(discards().length, 0)

  composer.cancelQueueEdit()
  await settle()
  assert.deepEqual(item.attachments, [PRINT.id])
  requests.startEdit(item.id)
  await settle()
  assert.deepEqual(composer.attachments.attachments.value.map((a) => a.id), [PRINT.id])

  composer.cancelQueueEdit()
  for (const queued of [...requests.queue]) requests.removeQueued(queued.id)
})

test('pedido de protótipo na fila leva os anexos para a edição', async () => {
  queueWithAttachment()
  useBacklog().items = [{ id: 'CARD1', title: 'Tela', column: 'In progress' }]
  await sendPrototypeRequest(
    { projectId: PROJECT_ID, documentId: 'doc-1', title: 'Tela', agent: 'vexa', itemId: 'CARD1' },
    'ajuste o topo',
    { ids: [PRINT.id], projectId: PROJECT_ID, attachments: [PRINT] },
  )
  await settle()

  const [item] = requests.queuedFor('vexa', PROJECT_ID)
  assert.deepEqual(item.attachmentItems, [PRINT])
  for (const queued of [...requests.queue]) requests.removeQueued(queued.id)
})

test('F1: fila não despacha enquanto decisions.restored é false (mesmo após >350ms)', async () => {
  busy.add('vexa')
  calls.length = 0
  await requests.send('aguarda restore', 'vexa', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
  await settle()

  decisions.restored = false
  busy.delete('vexa')
  feed.activity[`${PROJECT_ID}:vexa`] = 'idle'
  await settleDrain()

  assert.equal(sentTo('vexa').length, 0)
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 1)

  decisions.apply({
    type: 'decision',
    id: 950,
    kind: 'pergunta',
    agent: 'vexa',
    title: 'Confirmar?',
    detail: '',
    options: ['Sim', 'Não'],
    questions: [],
    projectId: PROJECT_ID,
    channelId: 0,
  })
  decisions.restored = true
  await settleDrain()
  assert.equal(sentTo('vexa').length, 0)

  decisions.resolveExternal({ type: 'decision-resolved', id: 950, answer: 'Sim' })
  await settleDrain()
  assert.deepEqual(
    sentTo('vexa').map((c) => c.args.text),
    ['aguarda restore'],
  )
})

test('F2: remontar o composer (ex.: ir a Tasks e voltar) preserva texto e anexos da edição em progresso', async () => {
  busy.add('vexa')
  calls.length = 0
  feed.screen = { kind: 'channel', channel: 'geral' }

  const attOriginal = { id: 'att-orig', name: 'orig.png', kind: 'image', size: 100, path: 'C:/tmp/orig.png' }
  const attNovo = { id: 'att-novo', name: 'novo.png', kind: 'image', size: 200, path: 'C:/tmp/novo.png' }
  await requests.send('texto original', 'vexa', {
    projectId: PROJECT_ID,
    channelId: 0,
    attachments: [attOriginal.id],
    attachmentItems: [attOriginal],
    attachmentsProjectId: PROJECT_ID,
    userAuthored: true,
  })
  await settle()
  const [item] = requests.queuedFor('vexa', PROJECT_ID)
  assert.ok(item)

  const composer1 = useComposerSubmit('conversation')
  requests.startEdit(item.id)
  await settle()
  composer1.draft.value = 'texto editado antes de ir a Tasks'
  composer1.attachments.replace([attOriginal, attNovo], PROJECT_ID, `queue-edit:${item.id}`)
  await settle()

  const composer2 = useComposerSubmit('conversation')
  await settle()
  assert.equal(composer2.draft.value, 'texto editado antes de ir a Tasks')
  assert.deepEqual(
    composer2.attachments.attachments.value.map((a) => a.id),
    [attOriginal.id, attNovo.id],
  )

  await composer2.submit()
  await settle()
  assert.equal(item.text, 'texto editado antes de ir a Tasks')
  assert.deepEqual(item.attachments, [attOriginal.id, attNovo.id])

  for (const queued of [...requests.queue]) requests.removeQueued(queued.id)
})

test('F3: delay de 350ms rearma quando o agente fica livre mais tarde', async () => {
  busy.add('vexa')
  calls.length = 0
  await requests.send('rearma timer', 'vexa', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
  await settle()

  busy.delete('vexa')
  feed.activity[`${PROJECT_ID}:vexa`] = 'working'
  await new Promise((r) => setTimeout(r, 200))

  feed.activity[`${PROJECT_ID}:vexa`] = 'idle'
  await new Promise((r) => setTimeout(r, 200))
  assert.equal(sentTo('vexa').length, 0)

  await new Promise((r) => setTimeout(r, 220))
  assert.deepEqual(
    sentTo('vexa').map((c) => c.args.text),
    ['rearma timer'],
  )
})

test('T2: destinatário padrão (ember) ocupado fica na fila com Enviar agora; livre envia direto', async () => {
  busy.delete('ember')
  calls.length = 0

  // Livre: envia direto sem gravar na fila do banco.
  await requests.send('oi ember livre', 'ember', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
  await settle()
  assert.deepEqual(
    sentTo('ember').map((c) => c.args.text),
    ['oi ember livre'],
  )
  assert.equal(calls.some((c) => c.command === 'enqueue_queued_request' && c.args.to === 'ember'), false)
  assert.equal(requests.queuedFor('ember', PROJECT_ID).length, 0)

  // Ocupado: entra na fila e "Enviar agora" entrega com steer: true.
  busy.add('ember')
  calls.length = 0
  await requests.send('quebra o turno ember', 'ember', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
  await settle()
  assert.equal(sentTo('ember').length, 0)
  const [queued] = requests.queuedFor('ember', PROJECT_ID)
  assert.ok(queued)

  requests.sendNow(queued.id)
  await settle()
  const steered = sentTo('ember').find((c) => c.args.text === 'quebra o turno ember')
  assert.equal(steered?.args.steer, true)
  assert.equal(requests.queuedFor('ember', PROJECT_ID).length, 0)
  busy.delete('ember')
})

test('atividade de outro agente não reinicia a espera de quem já está livre', async () => {
  queueWithAttachment()
  await requests.send('pedido que espera', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await settle()
  busy.delete('vexa')
  feed.activity[`${PROJECT_ID}:vexa`] = 'idle'

  let tick = 0
  const noisy = setInterval(() => {
    feed.activity[`${PROJECT_ID}:sentry`] = tick++ % 2 === 0 ? 'thinking' : 'idle'
  }, 100)
  try {
    await new Promise((resolve) => setTimeout(resolve, 900))
    assert.deepEqual(sentTo('vexa').map((c) => c.args.text), ['pedido que espera'])
  } finally {
    clearInterval(noisy)
    for (const queued of [...requests.queue]) requests.removeQueued(queued.id)
  }
})

test('T2-F1 (canal e card): 2ª mensagem na mesma conversa fica na fila com réplica livre e passa channelId/itemId', async () => {
  calls.length = 0
  let resolveFirst = null
  const firstInFlight = new Promise((resolve) => {
    resolveFirst = resolve
  })
  const busyScopes = new Set()
  customRequestTarget = ({ to, itemId, channelId }) => {
    const scope = itemId !== undefined ? `item:${itemId}` : `ch:${channelId ?? 0}`
    // Na mesma conversa ocupada, devolve o agente do turno com busy=true (mesmo havendo réplica livre).
    if (busyScopes.has(`${to}:${scope}`)) return { agent: to, busy: true }
    // Em outra conversa, réplica livre atende.
    return { agent: `${to}-2`, busy: false }
  }
  customSendRequest = (args) => {
    if (args.text === 'primeira no canal') return firstInFlight
    return 'started'
  }

  try {
    // 1. Canal #geral: 1ª mensagem em voo (dispatchDirect segura drainingLanes).
    await requests.send('primeira no canal', 'flint', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
    busyScopes.add('flint:ch:0')

    // 2ª mensagem no mesmo canal: entra na fila e NÃO pode sair após >350ms enquanto 1ª está em voo ou turno ativo.
    await requests.send('segunda no canal', 'flint', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
    await settleDrain()

    assert.equal(sentTo('flint').filter((c) => c.args.text === 'segunda no canal').length, 0)
    assert.equal(requests.queuedFor('flint', PROJECT_ID).length, 1)
    assert.ok(calls.some((c) => c.command === 'request_target' && c.args.args.channelId === 0))

    // Mesmo após dispatchDirect encerrar, request_target(channelId=0) devolve busy=true -> segue na fila.
    resolveFirst('started')
    await settleDrain()
    assert.equal(sentTo('flint').filter((c) => c.args.text === 'segunda no canal').length, 0)
    assert.equal(requests.queuedFor('flint', PROJECT_ID).length, 1)

    // 2. Card CARD-F1: mesma regra com itemId.
    busyScopes.add('flint:item:CARD-F1')
    await requests.send('segunda no card', 'flint', { projectId: PROJECT_ID, itemId: 'CARD-F1', userAuthored: true })
    await settleDrain()

    assert.equal(sentTo('flint').filter((c) => c.args.text === 'segunda no card').length, 0)
    assert.ok(requests.queuedFor('flint', PROJECT_ID).some((r) => r.itemId === 'CARD-F1'))
    assert.ok(calls.some((c) => c.command === 'request_target' && c.args.args.itemId === 'CARD-F1'))
  } finally {
    customRequestTarget = null
    customSendRequest = null
    for (const queued of [...requests.queue]) requests.removeQueued(queued.id)
  }
})

test('T2-F1 (Ember): roda em paralelo entre conversas e sai da fila assim que a conversa fica livre', async () => {
  calls.length = 0
  const busyScopes = new Set(['ember:ch:0'])
  customRequestTarget = ({ to, itemId, channelId }) => {
    const scope = itemId !== undefined ? `item:${itemId}` : `ch:${channelId ?? 0}`
    return { agent: to, busy: busyScopes.has(`${to}:${scope}`) }
  }

  try {
    // No #geral (ocupado), 2ª mensagem para Ember fica na fila.
    await requests.send('fila ember geral', 'ember', { projectId: PROJECT_ID, channelId: 0, userAuthored: true })
    await settle()
    assert.equal(sentTo('ember').length, 0)
    assert.equal(requests.queuedFor('ember', PROJECT_ID).length, 1)

    // No #canal2 (livre), Ember recebe direto em paralelo sem esperar #geral!
    await requests.send('paralelo ember canal2', 'ember', { projectId: PROJECT_ID, channelId: 2, userAuthored: true })
    await settle()
    assert.deepEqual(
      sentTo('ember').map((c) => c.args.text),
      ['paralelo ember canal2'],
    )
    assert.equal(requests.queuedFor('ember', PROJECT_ID).length, 1)

    // Quando o #geral fica livre, o item da Ember sai da fila automaticamente.
    busyScopes.delete('ember:ch:0')
    feed.activity[`${PROJECT_ID}:ember`] = 'idle'
    await settleDrain()
    assert.deepEqual(
      sentTo('ember').map((c) => c.args.text),
      ['paralelo ember canal2', 'fila ember geral'],
    )
    assert.equal(requests.queuedFor('ember', PROJECT_ID).length, 0)
  } finally {
    customRequestTarget = null
    for (const queued of [...requests.queue]) requests.removeQueued(queued.id)
  }
})

test('T2-F2: aviso waitsToReadMessage só ativa para quem de fato recebeu naquela conversa', async () => {
  const { dispatchVokiaEvent } = jiti('../src/features/team/eventRegistry.ts')

  // Flint trabalha no #geral com ferramenta em execução.
  dispatchVokiaEvent({
    type: 'agent-state',
    agent: 'flint',
    state: 'thinking',
    projectId: PROJECT_ID,
    channelId: 0,
  })
  dispatchVokiaEvent({
    type: 'agent-activity',
    agent: 'flint',
    projectId: PROJECT_ID,
    activity: {
      tools: [{ callId: 'c1', name: 'Bash', target: 'sleep', status: 'running' }],
    },
  })

  // Mensagem enviada no #canal2 (quem recebeu foi flint-2): NÃO pode acionar aviso em flint!
  dispatchVokiaEvent({
    type: 'message',
    id: 9001,
    from: 'user',
    to: 'flint',
    text: 'oi no canal 2',
    time: Date.now(),
    projectId: PROJECT_ID,
    channelId: 2,
  })
  assert.equal(feed.waitsToReadMessage('flint'), false)

  // Mensagem enviada no #geral (mesma conversa do turno de flint): agora sim aciona.
  dispatchVokiaEvent({
    type: 'message',
    id: 9002,
    from: 'user',
    to: 'flint',
    text: 'mude no geral',
    time: Date.now(),
    projectId: PROJECT_ID,
    channelId: 0,
  })
  assert.equal(feed.waitsToReadMessage('flint'), true)

  dispatchVokiaEvent({
    type: 'agent-state',
    agent: 'flint',
    state: 'idle',
    projectId: PROJECT_ID,
    channelId: 0,
  })
  assert.equal(feed.waitsToReadMessage('flint'), false)
})

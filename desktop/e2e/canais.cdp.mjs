// E2E 5T dos canais. Uso (via canais-rodar.sh): node e2e/canais.cdp.mjs <pre|run|report> <ui|reabre>
// App Tauri real com o CLI falso, dirigido pela UI (diálogo "Novo canal", lista, exclusão). A fase reabre confere a persistência depois de fechar e abrir o app.
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-canais'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-5t'
const POLL_MS = 250
const SETTLE_MS = 400
const WAIT_MS = 15000
const VIEWPORT = { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false }
const PROJECT_SYMBOL = 'folder'
const FIRST_PROJECT = 'Projeto 5T'
const SECOND_PROJECT = 'Outro 5T'
const INVALID_NAME_MESSAGE = 'Nome de canal inválido: use de 2 a 32 letras minúsculas, números ou hífen.'
const GENERAL_TAKEN_MESSAGE = 'O canal #geral já existe.'
const NAME_TAKEN_MESSAGE = 'Já existe um canal #front neste projeto.'
const PERSISTED_TEXT = 'mensagem persistida no front'
const DIALOG = `document.querySelector('[role="dialog"]')`
const LIST = `document.querySelector('aside')`
const channelButton = (name) => `document.querySelector('aside button[aria-label="Abrir canal #${name}"]')`
const BETWEEN = (from, to, text, time) => ({ type: 'message', from, to, text, time, projectId: null })

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-canais.md',
  title: 'Etapa 5T · E2E de canais',
  scriptName: 'canais.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/canais-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

async function waitUntilTrue(read, description, timeoutMs = WAIT_MS) {
  const deadline = Date.now() + timeoutMs
  let last
  while (Date.now() < deadline) {
    last = await read()
    if (last) return last
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description} | último=${JSON.stringify(last)}`)
}

const expectOk = (result, what) => {
  if (result.err !== undefined) throw new Error(`${what} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}
const listed = () => evaluate(`[...document.querySelectorAll('aside button[aria-label^="Abrir canal #"]')].map((b) => b.getAttribute('aria-label').slice('Abrir canal #'.length)).filter((name) => name !== 'geral')`)
const dialogText = () => evaluate(`${DIALOG}?.innerText ?? null`)
const screenLabel = () => evaluate(`document.querySelector('[data-testid="conversation-screen"]')?.textContent.trim() ?? null`)
const panelText = () => evaluate(`document.querySelector('[data-testid="conversation-screen"]').closest('section').innerText`)
const groupSummaries = () => evaluate(`[...document.querySelectorAll('details summary')].map((summary) => summary.innerText.replace(/\\s+/g, ' ').trim())`)
const feedPush = (entry) => evaluate(`${STORE('feed')}.feed.push(${JSON.stringify(entry)})`)

async function openChannel(name) {
  await clickElement(channelButton(name))
  await sleep(SETTLE_MS)
}

async function openDialog() {
  await clickElement(`[...document.querySelectorAll('aside button')].find((b) => b.textContent.trim() === 'Novo canal')`)
  await waitUntilTrue(async () => (await evaluate(`${DIALOG} !== null`)), 'diálogo Novo canal aberto')
  await sleep(SETTLE_MS)
}

async function closeDialog() {
  await clickElement(`[...${DIALOG}.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Fechar')`)
  await waitUntilTrue(async () => !(await evaluate(`${DIALOG} !== null`)), 'diálogo fechado')
}

// Preenche e envia o formulário do diálogo aberto. Devolve se o diálogo fechou (criou) ou o texto que ele mostra (erro).
async function submitChannel(name, memberNames) {
  await clickElement(`${DIALOG}.querySelector('input[aria-label="Nome do canal"]')`)
  await evaluate(`${DIALOG}.querySelector('input[aria-label="Nome do canal"]').select()`)
  await send('Input.insertText', { text: name })
  for (const member of memberNames) {
    await clickElement(`[...${DIALOG}.querySelectorAll('label')].find((label) => label.textContent.trim() === ${JSON.stringify(member)})`)
  }
  await sleep(SETTLE_MS)
  await clickElement(`[...${DIALOG}.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Criar canal')`)
  await sleep(SETTLE_MS * 2)
  return (await dialogText()) ?? 'FECHOU'
}

async function createChannelByUi(name, memberNames) {
  await openDialog()
  const outcome = await submitChannel(name, memberNames)
  if (outcome !== 'FECHOU') throw new Error(`criar #${name} falhou na UI: ${outcome}`)
}

async function deleteChannelByUi(name) {
  await clickElement(`[...document.querySelectorAll('aside button')].find((b) => b.textContent.trim() === 'Excluir canal #${name}')`)
  await sleep(SETTLE_MS)
  await clickElement(`document.querySelector('aside [data-testid="confirm-accept"]')`)
  await sleep(SETTLE_MS * 2)
}

async function newProject(name) {
  const root = mkdtempSync(join(tmpdir(), `vokia-e2e-5t-${name.replaceAll(' ', '')}-`))
  return expectOk(await invoke('create_project', { input: { name, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: root } } }), 'create_project').id
}

async function goToConversations() {
  await send('Emulation.setDeviceMetricsOverride', VIEWPORT)
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await waitUntilTrue(() => evaluate(`Boolean(${LIST})`), 'lista de conversas montada')
  await sleep(SETTLE_MS)
}

const RUN = {
  async ui() {
    const first = await newProject(FIRST_PROJECT)
    const second = await newProject(SECOND_PROJECT)
    expectOk(await invoke('select_project', { id: first }), 'select_project')
    await evaluate(`${STORE('projects')}.load()`)
    await goToConversations()
    check('estado inicial: só #geral na lista, sem canais criados', (await listed()).length === 0 && (await evaluate(`Boolean(document.querySelector('aside button[aria-label="Abrir canal #geral"]'))`)), await listed())

    // (1) criar canal e ele aparece na lista
    await createChannelByUi('front', ['Vexa', 'Kairo'])
    check('1: "front" {Vexa, Kairo} criado pela UI aparece na lista', sameList(await listed(), ['front']), await listed())
    await createChannelByUi('time', ['Vexa', 'Kairo', 'Ember'])
    await createChannelByUi('copia', ['Vexa', 'Kairo'])
    check('1: a lista mantém a ordem de criação (front, time, copia)', sameList(await listed(), ['front', 'time', 'copia']), await listed())
    await createChannelByUi('#Maiusculo-1', ['Oracle', 'Sentry'])
    check('1: "#Maiusculo-1" é normalizado para "maiusculo-1" na lista', (await listed()).includes('maiusculo-1'), await listed())

    // (2) nome inválido, com a mensagem literal
    await openDialog()
    let picked = ['Vexa', 'Kairo']
    for (const invalid of ['a', 'nome com espaço', '-comeca-com-hifen', 'acentuação', 'x'.repeat(33)]) {
      const outcome = await submitChannel(invalid, picked)
      picked = []
      check(`2: nome "${invalid.slice(0, 12)}${invalid.length > 12 ? '…' : ''}" mostra "${INVALID_NAME_MESSAGE}" e o diálogo continua aberto`, outcome !== 'FECHOU' && outcome.includes(INVALID_NAME_MESSAGE), outcome)
    }
    const general = await submitChannel('geral', [])
    check(`2: "geral" mostra "${GENERAL_TAKEN_MESSAGE}"`, general !== 'FECHOU' && general.includes(GENERAL_TAKEN_MESSAGE), general)
    await clickElement(`[...${DIALOG}.querySelectorAll('label')].find((label) => label.textContent.trim() === 'Kairo')`)
    const withoutMembers = await evaluate(`[...${DIALOG}.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Criar canal').disabled`)
    check('2: com só 1 agente marcado "Criar canal" fica desabilitado', withoutMembers === true, withoutMembers)
    await clickElement(`[...${DIALOG}.querySelectorAll('label')].find((label) => label.textContent.trim() === 'Kairo')`)
    await closeDialog()
    check('2: nenhum canal foi criado pelas tentativas inválidas', sameList(await listed(), ['front', 'time', 'copia', 'maiusculo-1']), await listed())

    // (3) nome repetido
    await openDialog()
    const repeated = await submitChannel('front', ['Vexa', 'Kairo'])
    check(`3: "front" de novo mostra "${NAME_TAKEN_MESSAGE}"`, repeated !== 'FECHOU' && repeated.includes(NAME_TAKEN_MESSAGE), repeated)
    const repeatedCase = await submitChannel('#FRONT', [])
    check('3: "#FRONT" (outra caixa, com #) também é o mesmo canal', repeatedCase !== 'FECHOU' && repeatedCase.includes(NAME_TAKEN_MESSAGE), repeatedCase)
    check('3: o canal repetido não duplicou a lista', sameList(await listed(), ['front', 'time', 'copia', 'maiusculo-1']), await listed())
    await closeDialog()

    // (5) tela do canal mostra o nome do grupo; (6) sobreposição e empate
    const now = Date.now()
    await feedPush(BETWEEN('vexa', 'kairo', 'vexa para kairo um', now))
    await feedPush(BETWEEN('kairo', 'vexa', 'kairo para vexa dois', now + 1))
    await feedPush(BETWEEN('ember', 'vexa', 'ember para vexa tres', now + 2))
    await feedPush(BETWEEN('vexa', 'ember', 'vexa para ember quatro', now + 3))
    await openChannel('front')
    check('5: a tela do canal mostra "#front" como nome da tela', (await screenLabel()) === '#front', await screenLabel())
    const frontText = await panelText()
    check('5: as mensagens entre Vexa e Kairo aparecem uma a uma na tela do canal, sem details nem contador "N mensagens"', frontText.includes('vexa para kairo um') && frontText.includes('kairo para vexa dois') && (await detailsCount()) === 0 && !/\d+ mensagens/.test(frontText), { detailsCount: await detailsCount(), frontText: frontText.slice(-300) })
    check('6: sobreposição: #front {Vexa, Kairo} é menor que #time e leva a conversa; a da Ember não entra', !(await panelText()).includes('ember para vexa tres'), (await panelText()).slice(-300))
    await openChannel('time')
    const timeText = await panelText()
    check('6: sobreposição: em #time só a conversa que #front não contém (Ember e Vexa); as mensagens aparecem individualmente', timeText.includes('ember para vexa tres') && timeText.includes('vexa para ember quatro') && !timeText.includes('vexa para kairo um') && (await detailsCount()) === 0, { timeText: timeText.slice(-300), detailsCount: await detailsCount() })
    await openChannel('copia')
    check('6: empate (#front e #copia com os mesmos membros): a conversa fica no de menor id (#front), #copia fica sem ela', !(await panelText()).includes('vexa para kairo um'), (await panelText()).slice(-300))

    // persistência de uma mensagem com a marca do canal (conferida na fase reabre)
    const front = (await evaluate(`${STORE('channels')}.channels.find((channel) => channel.name === 'front').id`))
    expectOk(await invoke('send_request', { projectId: first, text: PERSISTED_TEXT, to: 'vexa', channelId: front }), 'send_request')
    await sleep(SETTLE_MS * 4)

    // (4) excluir canal
    await openChannel('maiusculo-1')
    await deleteChannelByUi('maiusculo-1')
    check('4: excluir "maiusculo-1" pela UI tira o canal da lista', !(await listed()).includes('maiusculo-1') && sameList(await listed(), ['front', 'time', 'copia']), await listed())
    check('4: excluindo o canal aberto a tela volta para #geral', (await screenLabel()) === '#geral', await screenLabel())

    // (7) trocar de projeto não mostra canal do outro
    await evaluate(`${STORE('projects')}.select(${second})`)
    await waitUntilTrue(async () => (await listed()).length === 0, 'lista sem os canais do outro projeto')
    check('7: no outro projeto a lista não mostra os canais do primeiro', (await listed()).length === 0, await listed())
    await createChannelByUi('solo', ['Ember', 'Oracle'])
    check('7: o canal criado no outro projeto aparece só lá', sameList(await listed(), ['solo']), await listed())
    await evaluate(`${STORE('projects')}.select(${first})`)
    await waitUntilTrue(async () => (await listed()).includes('front'), 'canais do primeiro projeto de volta')
    check('7: voltando ao primeiro projeto a lista tem os dele e não o "solo"', sameList(await listed(), ['front', 'time', 'copia']), await listed())
  },

  async reabre() {
    await goToConversations()
    await waitUntilTrue(async () => (await listed()).length > 0, 'canais carregados depois de reabrir')
    check('8: depois de reabrir o app os canais continuam na lista, sem o excluído e sem o do outro projeto', sameList(await listed(), ['front', 'time', 'copia']), await listed())
    await openChannel('front')
    await waitUntilTrue(async () => (await panelText()).includes(PERSISTED_TEXT), 'mensagem do canal no histórico recarregado')
    check('8: a mensagem enviada ao canal volta do histórico na tela de #front', (await panelText()).includes(PERSISTED_TEXT), (await panelText()).slice(-300))
    await evaluate(`document.querySelector('aside button[aria-label="Abrir canal #geral"]').click()`)
    await sleep(SETTLE_MS)
    check('8: e continua fora de #geral', !(await panelText()).includes(PERSISTED_TEXT), (await panelText()).slice(-300))
  },
}

const sameList = (left, right) => JSON.stringify(left) === JSON.stringify(right)

async function runPhase() {
  await cdp.connect()
  try {
    await waitForAppMount()
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

const PRE = { ui: resetDataDir, reabre: () => {} }

if (MODE === 'pre') PRE[PHASE]?.()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()

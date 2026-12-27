// E2E da Etapa 50C (tela de criação de agente) no app Tauri real. Uso (via agentes-criacao-rodar.sh): node e2e/agentes-criacao.cdp.mjs <pre|run|post|restore|report> <fase>
// Fases: criar, reinicio, limite, celula-vazia, somente-leitura. O diálogo abre sempre pelo Mapa do time.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { createComposer, STORE } from './composer-comum.mjs'
import { BUTTON_BY_TEXT, CELL_ADD, createMapDialog, DIALOG, HEADER_ADD, SHIFT } from './mapa-dialogo-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e50c'
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-50c'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const AGENTS_FILE = join(DATA_DIR ?? '', 'agents.json')
const SETTLE_MS = 400
const SLOW_CREATE_MS = 1500
const MAX_AGENTS = 12
const EVIDENCE_LIMIT = 230
const INITIAL_AVATAR = 'ambar'
const LAST_AVATAR = 'selene-ouro'
const INVALID_NAME = 'Nome inválido: use de 2 a 20 letras ou dígitos, começando por letra, sem espaço, @ ou :.'
const reserved = (name) => `O nome ${name} é reservado pelo app.`
const inUse = (name) => `Já existe um agente chamado ${name}.`
const LIMIT_MESSAGE = `O time já tem o máximo de ${MAX_AGENTS} agentes.`
const TAB_PRESSES = 24

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/evidencias-50c/RESULTADO-script.md',
  title: 'Etapa 50C · Tela de criação de agente',
  scriptName: 'agentes-criacao.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/agentes-criacao-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const composer = createComposer(cdp)
const { evaluate, invoke, send, clickElement } = cdp
const { key, setField, prepare, openMap, openFrom, waitClosed, closeWithEscape, activeText, dialogOpen } = createMapDialog(cdp)
const fake = fakeCli(FAKE_DIR ?? '')
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)

function verify(name, passed, observed = '') {
  const text = JSON.stringify(observed)
  kit.check(`${name}${passed ? '' : ` → observado: ${text.length > EVIDENCE_LIMIT ? `${text.slice(0, EVIDENCE_LIMIT)}…` : text}`}`, passed, observed)
}

const roster = (expression) => evaluate(`${STORE('roster')}.${expression}`)

const MATRIX_JS = `(() => {
  const cells = [...document.querySelector('section[aria-label="Mapa"] .grid').children]
  const cardsOf = (cell) => [...cell.children].filter((child) => child.querySelector('svg')).map((card) => ({ name: card.querySelector('span.truncate').textContent.trim(), line: card.querySelectorAll('span.truncate')[1]?.textContent.trim(), current: card.getAttribute('aria-current'), ring: card.className.includes('ring-accent') }))
  return { team: [...cells[4].querySelectorAll('span')].map((span) => span.textContent.trim()), layers: cells.slice(5, 8).map(cardsOf), empty: cells.slice(5, 8).map((cell) => [...cell.querySelectorAll('button')].map((button) => button.textContent.trim())) }
})()`
const matrix = () => evaluate(MATRIX_JS)
const layerNames = (state) => state.layers.map((cards) => cards.map((card) => card.name))

const DIALOG_STATE_JS = `(() => {
  const dialog = document.querySelector('${DIALOG}')
  if (!dialog) return null
  const [nameInput, roleInput] = dialog.querySelectorAll('input')
  const radios = [...dialog.querySelectorAll('[role="radio"]')]
  const create = [...dialog.querySelectorAll('button')].find((button) => button.textContent.trim() === 'Criar')
  return {
    labelledBy: document.getElementById(dialog.getAttribute('aria-labelledby'))?.textContent.trim(),
    modal: dialog.getAttribute('aria-modal'),
    name: nameInput.value, role: roleInput.value,
    focusIsName: document.activeElement === nameInput,
    avatar: radios.find((radio) => radio.getAttribute('aria-checked') === 'true')?.dataset.avatar,
    radioCount: radios.length,
    labels: [...dialog.querySelectorAll('label > span')].map((span) => span.textContent.trim().replace(/\\s+/g, ' ')),
    cli: dialog.querySelector('select[aria-label="Roda em"]').value,
    cliOptions: [...dialog.querySelector('select[aria-label="Roda em"]').options].map((option) => [option.value, option.textContent.trim()]),
    model: dialog.querySelector('select[aria-label="Modelo"]').value,
    modelOptions: [...dialog.querySelector('select[aria-label="Modelo"]').options].map((option) => option.value),
    createDisabled: create.disabled,
    notice: dialog.querySelector('p.flex-1')?.textContent.trim() ?? null,
  }
})()`
const dialog = () => evaluate(DIALOG_STATE_JS)

const fill = async (name, role) => {
  await setField(0, name)
  await setField(1, role)
}
const pickAvatar = (id) => clickElement(`document.querySelector('${DIALOG} [data-avatar="${id}"]')`)
const select = async (label, value) => {
  await evaluate(`(() => { const select = document.querySelector('${DIALOG} select[aria-label="${label}"]'); select.value = ${JSON.stringify(value)}; select.dispatchEvent(new Event('change', { bubbles: true })) })()`)
  await sleep(SETTLE_MS / 2)
}
const clickCreate = () => clickElement(BUTTON_BY_TEXT(DIALOG, 'Criar'))
async function screenshot(name) {
  const shot = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(shot.data, 'base64'))
}



const fileJson = () => JSON.parse(readFileSync(AGENTS_FILE, 'utf8'))
const listed = async () => (await invoke('list_agents')).ok
const hasModel = (entry, model) => entry.argv.some((arg, index) => arg === '--model' && entry.argv[index + 1] === model)
const slowCreate = () => evaluate(`(() => {
  if (window.__slowCreate) return
  window.__createCalls = 0
  const original = window.fetch.bind(window)
  window.fetch = async (input, init) => {
    const url = typeof input === 'string' ? input : input.url
    if (url.includes('create_agent')) { window.__createCalls += 1; await new Promise((resolve) => setTimeout(resolve, ${SLOW_CREATE_MS})) }
    return original(input, init)
  }
  window.__slowCreate = true
})()`)

async function criar() {
  await prepare()
  await composer.installRequestLog()
  await openMap()
  const base = await listed()

  // Critério 1: abertura pelo cabeçalho, foco, avatar inicial, rótulos e presets do backend.
  const headerButton = await evaluate(`(() => { const b = ${HEADER_ADD}; return { disabled: b.disabled, ariaDisabled: b.getAttribute('aria-disabled') } })()`)
  verify('crit 1: "+ Agente" do cabeçalho está habilitado', headerButton.disabled === false && headerButton.ariaDisabled !== 'true', headerButton)
  await openFrom(HEADER_ADD)
  let state = await dialog()
  verify('crit 1: diálogo "Novo agente" (role=dialog, aria-modal, aria-labelledby) abre pelo "+ Agente" do cabeçalho', state !== null && state.labelledBy === 'Novo agente' && state.modal === 'true', state)
  verify('crit 1: foco inicial em Nome; Nome e Papel vazios; Criar desabilitado', state.focusIsName && state.name === '' && state.role === '' && state.createDisabled, state)
  verify(`crit 1: avatar inicial "${INITIAL_AVATAR}" (primeiro perfil não usado) e doze perfis na grade`, state.avatar === INITIAL_AVATAR && state.radioCount === 12, { avatar: state.avatar, count: state.radioCount })
  verify('rótulos literais: Nome, Papel, Avatar, Roda em, Modelo', same(state.labels.filter((label) => ['Nome', 'Papel', 'Avatar', 'Roda em', 'Modelo'].includes(label)), ['Nome', 'Papel', 'Roda em', 'Modelo']) && (await evaluate(`document.querySelector('${DIALOG}').innerText`)).includes('Avatar'), state.labels)
  verify('"Roda em" vem dos presets do backend (list_agents): mesmos ids e rótulos; Modelo = models do preset, padrão = defaultModel', same(state.cliOptions, base.presets.map((preset) => [preset.id, preset.label])) && same(state.modelOptions, base.presets[0].models) && state.cli === base.presets[0].id && state.model === base.presets[0].defaultModel, { state: [state.cli, state.model, state.cliOptions, state.modelOptions], presets: base.presets })
  verify(`observação: o backend tem ${base.presets.length} preset(s); a troca de "Roda em" volta o Modelo ao padrão só é exercitável com 2 ou mais`, true, base.presets.map((preset) => preset.id))

  await screenshot('dialogo-claro')
  await evaluate(`document.documentElement.dataset.theme = 'dark'`)
  await sleep(SETTLE_MS)
  await screenshot('dialogo-escuro')
  await evaluate(`document.documentElement.dataset.theme = 'light'`)

  // Grade de avatares por teclado.
  await evaluate(`document.querySelector('${DIALOG} [data-avatar="${INITIAL_AVATAR}"]').focus()`)
  await key('ArrowRight')
  const afterRight = await dialog()
  verify('teclado: seta direita move a seleção do avatar ("ambar" → "vesper") e o foco acompanha', afterRight.avatar === 'vesper' && (await evaluate(`document.activeElement.dataset.avatar`)) === 'vesper', afterRight.avatar)
  await key('ArrowLeft')
  await key('ArrowLeft')
  await key('ArrowLeft')
  verify('teclado: seta esquerda a partir do primeiro perfil ("lume") dá a volta para o último', (await dialog()).avatar === LAST_AVATAR, (await dialog()).avatar)
  await pickAvatar(INITIAL_AVATAR)

  // Criar desabilitado com campo vazio; papel só com espaços.
  await setField(0, 'Bia')
  verify('Criar fica desabilitado com Papel vazio', (await dialog()).createDisabled === true)
  await setField(1, '   ')
  verify('Criar fica desabilitado com Papel só de espaços', (await dialog()).createDisabled === true)
  await setField(0, '')
  await setField(1, 'Designer')
  verify('Criar fica desabilitado com Nome vazio', (await dialog()).createDisabled === true)

  // Esc e Cancelar fecham sem criar e devolvem o foco.
  await fill('Fantasma', 'Nada')
  await closeWithEscape()
  verify('crit 1: Esc fecha sem criar e devolve o foco ao "+ Agente"', (await waitClosed()) && (await activeText()) === '+ Agente' && same((await listed()).agents.map((agent) => agent.name), base.agents.map((agent) => agent.name)), await activeText())
  await openFrom(HEADER_ADD)
  verify('reabrir depois de cancelar: campos vazios de novo', (await dialog()).name === '' && (await dialog()).role === '')
  await clickElement(BUTTON_BY_TEXT(DIALOG, 'Cancelar'))
  verify('crit 1: "Cancelar" fecha sem criar e devolve o foco ao "+ Agente"', (await waitClosed()) && (await activeText()) === '+ Agente' && (await listed()).agents.length === base.agents.length, await activeText())

  // Sem CLI ou modelo (presets vazios em memória) o Criar fica desabilitado mesmo com Nome e Papel válidos.
  const savedPresets = await roster('presets.map((preset) => ({ ...preset, models: [...preset.models] }))')
  await roster('presets = []')
  await openFrom(HEADER_ADD)
  await fill('SemCli', 'Teste')
  state = await dialog()
  verify('Criar fica desabilitado sem CLI e sem modelo (presets vazios) mesmo com Nome e Papel válidos', state.cli === '' && state.model === '' && state.createDisabled === true, { cli: state.cli, model: state.model, disabled: state.createDisabled })
  await closeWithEscape()
  await waitClosed()
  await evaluate(`${STORE('roster')}.presets = ${JSON.stringify(savedPresets)}`)
  await sleep(SETTLE_MS)
  await openFrom(HEADER_ADD)
  await fill('SemModelo', 'Teste')
  await select('Modelo', '')
  state = await dialog()
  verify('Criar fica desabilitado sem modelo (modelo vazio) com CLI escolhido', state.model === '' && state.createDisabled === true, { model: state.model, disabled: state.createDisabled })
  await closeWithEscape()
  await waitClosed()

  // Critério 4: erros do backend, valores mantidos.
  await openFrom(HEADER_ADD)
  const cases = [['ember', inUse('Ember')], ['EMBER', inUse('Ember')], ['Sentry', inUse('Sentry')], ['todos', reserved('todos')], ['Ana Maria', INVALID_NAME]]
  for (const [name, message] of cases) {
    await fill(name, 'Teste')
    await pickAvatar('onix')
    await select('Modelo', 'opus')
    await clickCreate()
    await waitUntil(async () => ((await dialog())?.notice ? true : null), 5000)
    state = await dialog()
    verify(`crit 4: "${name}" mostra a mensagem literal do backend no aviso do diálogo`, state?.notice === message, state?.notice)
    verify(`crit 4: "${name}" mantém os valores digitados (nome, papel, avatar, modelo), foco em Nome, diálogo aberto`, state.name === name && state.role === 'Teste' && state.avatar === 'onix' && state.model === 'opus' && state.focusIsName, { name: state.name, role: state.role, avatar: state.avatar, model: state.model, focusIsName: state.focusIsName, active: await evaluate(`document.activeElement?.tagName + ':' + (document.activeElement?.getAttribute('aria-label') ?? '')`) })
    await clickElement(BUTTON_BY_TEXT(DIALOG, '×'))
    await sleep(SETTLE_MS)
    const dismissed = await dialog()
    verify(`foco: ao fechar o aviso de "${name}" no "×" o foco volta ao campo Nome, o aviso some e os valores ficam`, dismissed.notice === null && dismissed.focusIsName && dismissed.name === name && dismissed.role === 'Teste', { notice: dismissed.notice, focusIsName: dismissed.focusIsName })
  }
  const inside = []
  for (let press = 0; press < TAB_PRESSES; press += 1) {
    await key('Tab')
    inside.push(await evaluate(`document.querySelector('${DIALOG}').contains(document.activeElement)`))
  }
  for (let press = 0; press < TAB_PRESSES; press += 1) {
    await key('Tab', SHIFT)
    inside.push(await evaluate(`document.querySelector('${DIALOG}').contains(document.activeElement)`))
  }
  verify(`foco: Tab e Shift+Tab (${TAB_PRESSES} vezes cada) depois do "×" nunca saem do diálogo`, inside.every(Boolean), inside.filter((value) => !value).length)
  await evaluate(`document.querySelector('${DIALOG} input').focus()`)
  await key('Escape')
  verify('foco: depois do "×" o Esc fecha o diálogo (sem criar nada)', await waitClosed(), await dialogOpen())
  await openFrom(HEADER_ADD)
  verify('crit 4: nada foi criado pelas tentativas recusadas', (await listed()).agents.length === base.agents.length && !existsAgent(await listed(), 'ana'), (await listed()).agents.length)
  await closeWithEscape()
  await waitClosed()

  // Critério 3: Bia, duplo clique, Enter, Esc durante o envio.
  await slowCreate()
  await openFrom(HEADER_ADD)
  await fill('Bia', 'Designer')
  await pickAvatar('onix')
  await select('Modelo', 'sonnet')
  await evaluate(`document.querySelectorAll('${DIALOG} input')[1].focus()`)
  await key('Enter')
  const sending = await dialog()
  verify('Enter no Papel envia; durante o envio o Criar fica desabilitado', sending !== null && sending.createDisabled === true, sending)
  const locked = await evaluate(`(() => { const dialog = document.querySelector('${DIALOG}'); const controls = [...dialog.querySelectorAll('fieldset input, fieldset select, fieldset button')]; return { total: controls.length, disabled: controls.filter((control) => control.matches(':disabled')).length } })()`)
  verify('durante o envio os 17 controles do formulário (Nome, Papel, 12 avatares, Novo perfil, Roda em, Modelo) ficam desabilitados', locked.total === 17 && locked.disabled === locked.total, locked)
  await clickCreate().catch(() => {})
  await key('Escape')
  verify('Esc durante o envio não fecha o diálogo', await dialogOpen())
  verify('duplo clique / Enter + clique durante o envio: um único create_agent', (await evaluate('window.__createCalls')) === 1, await evaluate('window.__createCalls'))
  verify('crit 3: o diálogo fecha sozinho quando o backend responde', await waitClosed())
  const after = await matrix()
  verify('crit 3: linha do time vai a "6 agentes" e Bia aparece em Implementação, depois de Oracle', same(after.team, ['T', 'Time', '6 agentes']) && same(layerNames(after), [['Ember'], ['Vexa', 'Kairo', 'Oracle', 'Bia'], ['Sentry']]), { team: after.team, layers: layerNames(after) })
  const bia = after.layers[1].find((card) => card.name === 'Bia')
  verify('crit 3: o cartão da Bia está destacado (aria-current e anel) e os outros não', bia?.current === 'true' && bia.ring && after.layers.flat().filter((card) => card.current === 'true').length === 1, bia)
  verify('foco volta ao "+ Agente" depois de criar', (await activeText()) === '+ Agente', await activeText())
  const listing = await listed()
  const biaProfile = listing.agents.find((agent) => agent.id === 'bia')
  verify('crit 3: list_agents tem a Bia (Designer, onix, claude, sonnet, builtin false)', same([biaProfile?.name, biaProfile?.role, biaProfile?.avatar, biaProfile?.cli, biaProfile?.model, biaProfile?.builtin], ['Bia', 'Designer', 'onix', 'claude', 'sonnet', false]), biaProfile)
  const onDisk = fileJson().agents.find((agent) => agent.id === 'bia')
  verify('crit 3: o agents.json em disco tem a Bia com os mesmos dados', same([onDisk?.name, onDisk?.role, onDisk?.avatar, onDisk?.cli, onDisk?.model], ['Bia', 'Designer', 'onix', 'claude', 'sonnet']), onDisk)

  // "@Bia" sem reiniciar e pedido com --model sonnet.
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await sleep(SETTLE_MS)
  await composer.focus()
  await composer.clear()
  await composer.type('@')
  const menu = await composer.menuNames()
  verify('crit 3: sem reiniciar, "@Bia" aparece no menu do @ depois dos outros', same(menu, ['Ember', 'Vexa', 'Kairo', 'Sentry', 'Oracle', 'Bia']), menu)
  await composer.clear()
  fake.reset({})
  const sent = await composer.sendText('@Bia desenhe a tela')
  const call = fake.agentCalls().find((entry) => entry.role.startsWith('You are Bia'))
  verify('crit 3: o pedido chega à Bia (to=bia) e ela responde', sent.request?.to === 'bia' && sent.arrows.includes('bia>user'), { request: sent.request, arrows: sent.arrows })
  verify('crit 3: o CLI falso recebe "You are Bia, Designer." com --model sonnet no argv', call !== undefined && call.role.startsWith('You are Bia, Designer.') && hasModel(call, 'sonnet'), call?.argv)
  fake.reset({})
  await composer.resetFeed()
  await evaluate(`${STORE('team')}.send('peça ao bia: diga oi', 'ember')`)
  await sleep(SETTLE_MS * 3)
  await composer.waitIdle()
  await sleep(SETTLE_MS)
  const delegation = await composer.feedArrows()
  verify('Ember delegando à Bia: user>ember, ember>bia, bia>ember, ember>user', same(delegation, ['user>ember', 'ember>bia', 'bia>ember', 'ember>user']), delegation)
  verify('nenhum erro não tratado na fase', (await composer.errors()).length === 0, await composer.errors())
}

const existsAgent = (listing, id) => listing.agents.some((agent) => agent.id === id)

async function reinicio() {
  await prepare()
  await openMap()
  const state = await matrix()
  verify('crit 5: depois de reiniciar o app, a Bia continua em Implementação (mesma posição) e o time tem 6 agentes', same(layerNames(state), [['Ember'], ['Vexa', 'Kairo', 'Oracle', 'Bia'], ['Sentry']]) && state.team[2] === '6 agentes', { team: state.team, layers: layerNames(state) })
  verify('crit 5: o cartão da Bia mostra "Designer · livre" e não vem destacado depois do reinício', state.layers[1].find((card) => card.name === 'Bia')?.line === 'Designer · livre' && state.layers.flat().every((card) => card.current === null), state.layers[1])
  const profile = (await listed()).agents.find((agent) => agent.id === 'bia')
  verify('crit 5: list_agents devolve os mesmos dados da Bia (Designer, onix, claude, sonnet)', same([profile?.name, profile?.role, profile?.avatar, profile?.cli, profile?.model], ['Bia', 'Designer', 'onix', 'claude', 'sonnet']), profile)
  await composer.installRequestLog()
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await sleep(SETTLE_MS)
  fake.reset({})
  const sent = await composer.sendText('@Bia retome')
  const call = fake.agentCalls().find((entry) => entry.role.startsWith('You are Bia'))
  verify('crit 5: depois do reinício o pedido à Bia ainda usa --model sonnet', sent.request?.to === 'bia' && call !== undefined && hasModel(call, 'sonnet'), call?.argv)
}

async function limite() {
  await prepare()
  const current = (await listed()).agents.length
  for (let index = current; index < MAX_AGENTS; index += 1) {
    const created = await invoke('create_agent', { draft: { name: `Extra${index}`, role: 'Preenchimento', avatar: 'lume', cli: 'claude', model: 'haiku', modelTier: 'basic' } })
    if (created.err !== undefined) throw new Error(`create_agent Extra${index}: ${JSON.stringify(created.err)}`)
  }
  await roster('load()')
  await openMap()
  const full = await matrix()
  verify(`${MAX_AGENTS} agentes: a linha diz "${MAX_AGENTS} agentes" e a célula Implementação cresce com todos os cartões`, full.team[2] === `${MAX_AGENTS} agentes` && full.layers[1].length === MAX_AGENTS - 2, { team: full.team, implementacao: full.layers[1].length })
  const page = await evaluate(`(() => { const page = document.querySelector('section[aria-label="Mapa"]').parentElement; return { horizontal: document.documentElement.scrollWidth <= innerWidth && page.scrollWidth <= page.clientWidth, vertical: page.scrollHeight > page.clientHeight } })()`)
  verify('célula grande: página sem rolagem horizontal e com rolagem vertical quando precisa', page.horizontal, page)
  await openFrom(HEADER_ADD)
  await fill('Treze', 'Excedente')
  await clickCreate()
  await waitUntil(async () => ((await dialog())?.notice ? true : null), 5000)
  const state = await dialog()
  verify('crit 4: o 13º agente mostra a mensagem literal do backend e mantém os valores', state.notice === LIMIT_MESSAGE && state.name === 'Treze' && state.role === 'Excedente', { notice: state.notice, name: state.name })
  verify('o 13º agente não foi criado', (await listed()).agents.length === MAX_AGENTS, (await listed()).agents.length)
  await closeWithEscape()
}

async function celulaVazia() {
  await prepare()
  await openMap()
  const state = await matrix()
  verify('crit 2: arquivo sem Sentry deixa a camada Revisão vazia com o botão "+ agente"', same(state.empty, [[], [], ['+ agente']]) && same(layerNames(state), [['Ember'], ['Vexa', 'Kairo', 'Oracle'], []]), { empty: state.empty, layers: layerNames(state) })
  await openFrom(CELL_ADD)
  const dialogState = await dialog()
  verify('crit 2: o "+ agente" de Revisão abre o mesmo diálogo "Novo agente", com foco em Nome', dialogState?.labelledBy === 'Novo agente' && dialogState.focusIsName, dialogState)
  await closeWithEscape()
  verify('Esc devolve o foco ao botão "+ agente" da célula', (await waitClosed()) && (await activeText()) === '+ agente', await activeText())
  await openFrom(CELL_ADD)
  await clickElement(BUTTON_BY_TEXT(DIALOG, 'Cancelar'))
  verify('Cancelar devolve o foco ao botão "+ agente" da célula', (await waitClosed()) && (await activeText()) === '+ agente', await activeText())
  await openFrom(CELL_ADD)
  await fill('Lia', 'Revisora')
  await evaluate(`document.querySelectorAll('${DIALOG} input')[0].focus()`)
  await key('Enter')
  await waitClosed()
  const after = await matrix()
  verify('crit 2: criar pela célula de Revisão põe o agente em Implementação (camada provisória) e a célula de Revisão continua vazia', same(layerNames(after), [['Ember'], ['Vexa', 'Kairo', 'Oracle', 'Lia'], []]) && same(after.empty, [[], [], ['+ agente']]), { layers: layerNames(after), empty: after.empty })
  verify('Enter no Nome também envia (criou a Lia)', (await listed()).agents.some((agent) => agent.id === 'lia'))
}

async function somenteLeitura() {
  await prepare()
  await openMap()
  const before = await matrix()
  const bytesBefore = readFileSync(AGENTS_FILE, 'utf8')
  kit.denyDirWrite()
  try {
    await openFrom(HEADER_ADD)
    await fill('Mia', 'Escrita')
    await clickCreate()
    const notice = await waitUntil(async () => (await dialog())?.notice ?? null, 8000)
    const state = await dialog()
    verify('falha de gravação (diretório sem escrita): o aviso mostra a mensagem do backend e o diálogo continua aberto com os valores', notice !== null && state?.name === 'Mia' && state?.role === 'Escrita', { notice, name: state?.name })
    await closeWithEscape()
    await waitClosed()
    const after = await matrix()
    verify('falha de gravação: a matriz e o time ficam iguais (sem agente fantasma)', same(after, before) && !(await listed()).agents.some((agent) => agent.id === 'mia'), { team: after.team })
    verify('falha de gravação: o agents.json segue com os mesmos bytes', readFileSync(AGENTS_FILE, 'utf8') === bytesBefore)
  } finally {
    kit.restoreDirAcl()
  }
}

const PHASES = { criar, reinicio, limite, 'celula-vazia': celulaVazia, 'somente-leitura': somenteLeitura }
const SEED_AGENTS = [
  { id: 'kairo', name: 'Kairo', role: 'Backend Developer', avatar: 'vesper', cli: 'claude', model: 'haiku', builtin: false },
  { id: 'oracle', name: 'Oracle', role: 'Researcher', avatar: 'ambar-ouro', cli: 'claude', model: 'haiku', builtin: false },
]
const FRESH_PHASES = new Set(['criar', 'celula-vazia', 'somente-leitura'])

function pre() {
  mkdirSync(OUT_DIR, { recursive: true })
  if (FRESH_PHASES.has(PHASE)) kit.resetDataDir()
  if (PHASE === 'celula-vazia') writeFileSync(AGENTS_FILE, JSON.stringify({ version: 1, agents: SEED_AGENTS }, null, 2))
}

async function run() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    fake.reset({})
    await PHASES[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') pre()
else if (MODE === 'run') await run().catch((error) => kit.check('execução do roteiro', false, error.stack))
else if (MODE === 'restore') kit.restoreDirAcl()
else if (MODE === 'report') kit.report()

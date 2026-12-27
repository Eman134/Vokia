// E2E da página Agentes. Uso (via agentes-painel-rodar.sh): node e2e/agentes-painel.cdp.mjs
// App Tauri real e banco isolado; gestos com mouse e teclado reais do CDP. Cobre filtros, busca, seções
// (criar, renomear, arrastar agente entre seções), ficha com gravação automática, janela avançada e idioma ao vivo.
import { applyLanguage, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 500
const AUTOSAVE_WAIT_MS = 1200
const ROSTER_TIMEOUT_MS = 15000
// Checagem de status e descoberta de modelos dos CLIs da máquina levam alguns segundos; antes disso o provedor aberto não tem modelos.
const STATUS_TIMEOUT_MS = 30000
const DRAG_STEPS = 12
// Nome de agente: 2 a 20 letras ou dígitos, sem espaço.
const CUSTOM_NAME = 'PainelE2E'
const CUSTOM_TITLE = 'Revisora de testes'
const SECTION_NAME = 'Seção E2E'
const SECTION_RENAMED = 'Seção Renomeada'
const SEARCH_TEXT = 'painele2e'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const T_JS = `${GLOBALS_JS}.$t`
const ROSTER_JS = `${GLOBALS_JS}.$pinia._s.get('roster')`
const SECTIONS_JS = `${GLOBALS_JS}.$pinia._s.get('agentSections')`
const PROVIDERS_JS = `${GLOBALS_JS}.$pinia._s.get('providers')`
const LIST = `document.querySelector('[data-testid=agents-sectioned-list]')`
const SHEET = `document.querySelector('[data-testid=agent-follow-global]')?.closest('aside')`
const CARD = (name) => `[...document.querySelectorAll('[data-testid=agents-mini-cards] > button')].find((b) => b.querySelector('b')?.textContent.trim() === ${JSON.stringify(name)})`
const SECTION_OF_CARD = (name) => `${CARD(name)}?.closest('[data-section-key]')?.dataset.sectionKey ?? null`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-agentes-painel.md',
  title: 'Página Agentes · seções, ficha e idioma',
  scriptName: 'agentes-painel.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/agentes-painel-rodar.sh',
})
const { cdp, check, unverified, info, navigate, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const mouse = (type, x, y, extra = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, ...extra })
const centerOf = (js) =>
  evaluate(`(() => { const e = ${js}; if (!e) return null; const b = e.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`)
const exists = (js) => evaluate(`Boolean(${js})`)
const activeText = () => evaluate(`document.activeElement?.textContent.trim() ?? ''`)
const activeLabel = () => evaluate(`document.activeElement?.getAttribute('aria-label') ?? ''`)
const sheetName = () => evaluate(`${SHEET}?.querySelector('input')?.value ?? null`)
const cardNames = () => evaluate(`[...document.querySelectorAll('[data-testid=agents-mini-cards] > button b')].map((b) => b.textContent.trim())`)

// Sem `text`, o Chromium não gera o caractere e o Enter não dispara o envio implícito do formulário.
async function pressKey(key, code, keyCode, text) {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: keyCode, ...(text ? { text } : {}) })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: keyCode })
  await sleep(SETTLE_MS)
}
const pressEscape = () => pressKey('Escape', 'Escape', 27)
const pressEnter = () => pressKey('Enter', 'Enter', 13, '\r')

async function typeText(text) {
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
}

async function clickByText(text, scope = 'document') {
  await clickElement(`[...${scope}.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(text)})`)
  await sleep(SETTLE_MS)
}

async function createCustomAgent() {
  if (!(await waitUntil(() => evaluate(`${ROSTER_JS}.agents.some((agent) => agent.builtin)`), ROSTER_TIMEOUT_MS))) {
    throw new Error('o elenco não carregou os agentes embutidos')
  }
  const created = await evaluate(`(async () => {
    const roster = ${ROSTER_JS}
    const used = new Set(roster.agents.map((agent) => agent.avatar))
    const avatar = ['lume', 'ambar', 'vesper'].find((id) => !used.has(id)) ?? 'lume'
    const base = roster.agents.find((agent) => agent.builtin)
    try {
      const profile = await roster.create({ name: ${JSON.stringify(CUSTOM_NAME)}, role: base.role, avatar, cli: base.cli, model: base.model, modelTier: 'basic', command: '', followDefaultLlm: true, fallback: [] })
      return { id: profile.id }
    } catch (error) { return { error: String(error) } }
  })()`)
  if (created.error) throw new Error(`não criou o agente próprio: ${created.error}`)
  return created.id
}

async function checkDomainFiltersAndSearch() {
  const all = (await cardNames()).length
  const custom = await translate('agents.panel.filterCustom')
  await clickElement(`document.querySelector('[data-testid=agents-domain-chip-custom]')`)
  await sleep(SETTLE_MS)
  const filtered = await cardNames()
  // O elenco inicial já traz agentes iniciais que não são embutidos; o filtro tem de casar com eles e com o criado.
  const expected = await evaluate(`${ROSTER_JS}.agents.filter((agent) => !agent.builtin).map((agent) => agent.name)`)
  const sameSet = filtered.length === expected.length && expected.every((name) => filtered.includes(name))
  check(`o filtro "${custom}" mostra só os agentes não embutidos`, sameSet && filtered.includes(CUSTOM_NAME), { all, filtered, expected })
  await clickElement(`document.querySelector('[data-testid=agents-domain-chip-all]')`)
  await sleep(SETTLE_MS)
  check('o filtro "todos" volta a lista inteira', (await cardNames()).length === all, { all })
  await clickElement(`document.querySelector('input')`)
  await typeText(SEARCH_TEXT)
  const searched = await cardNames()
  check('a busca ignora maiúsculas e acha o agente pelo nome', searched.length === 1 && searched[0] === CUSTOM_NAME, searched)
  await evaluate(`(() => { const input = document.querySelector('input'); input.value = ''; input.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await sleep(SETTLE_MS)
}

async function checkCreateSection() {
  const newButton = await translate('agents.sections.newButton')
  await clickElement(`document.querySelector('[data-testid=new-agent-section-btn]')`)
  await sleep(SETTLE_MS)
  check('"nova seção" abre o formulário com o campo em foco', await evaluate(`document.activeElement?.closest('[data-testid=new-agent-section-form]') !== null`))
  await pressEscape()
  check('Esc fecha o formulário e devolve o foco ao botão', !(await evaluate(`Boolean(document.querySelector('[data-testid=new-agent-section-form]'))`)) && (await activeLabel()) === newButton, await activeLabel())
  await clickElement(`document.querySelector('[data-testid=new-agent-section-btn]')`)
  await sleep(SETTLE_MS)
  await typeText(SECTION_NAME)
  info('formulário antes do Enter', await evaluate(`({ active: document.activeElement?.tagName, value: document.activeElement?.value ?? null, form: Boolean(document.querySelector('[data-testid=new-agent-section-form]')) })`))
  await pressEnter()
  const id = await evaluate(`${SECTIONS_JS}.sections.find((section) => section.name === ${JSON.stringify(SECTION_NAME)})?.id ?? null`)
  check('Enter cria a seção e ela aparece na lista', id !== null && (await evaluate(`Boolean(document.querySelector('[data-testid=agent-section-${id}]'))`)), id)
  return id
}

async function checkRenameSection(id) {
  const section = `document.querySelector('[data-testid=agent-section-${id}]')`
  const header = await centerOf(`${section}.querySelector('header')`)
  await mouse('mouseMoved', header.x, header.y)
  await sleep(SETTLE_MS)
  const rename = await translate('agents.sections.rename')
  await clickElement(`${section}.querySelector('button[aria-label=${JSON.stringify(rename)}]')`)
  await sleep(SETTLE_MS)
  const field = await evaluate(`(() => { const e = document.activeElement; return { tag: e?.tagName, value: e?.value, start: e?.selectionStart, end: e?.selectionEnd } })()`)
  check('renomear põe o nome atual num campo já selecionado', field.tag === 'INPUT' && field.value === SECTION_NAME && field.start === 0 && field.end === SECTION_NAME.length, field)
  // Tecla a tecla: inserir o nome de uma vez não revela um campo que reseleciona o texto a cada caractere.
  for (const char of SECTION_RENAMED) await send('Input.dispatchKeyEvent', { type: 'char', text: char })
  await sleep(SETTLE_MS)
  const typed = await evaluate(`document.activeElement?.value ?? null`)
  check('digitar tecla a tecla mantém o nome inteiro', typed === SECTION_RENAMED, typed)
  await pressEnter()
  const shown = await evaluate(`${section}.querySelector('header button span:nth-child(2)')?.textContent.trim() ?? null`)
  check('Enter grava o novo nome da seção', shown === SECTION_RENAMED, shown)
}

async function checkVokiaTeam(otherSectionId) {
  const team = `document.querySelector('[data-testid=agent-section-time-padrao]')`
  const name = await evaluate(`${team}?.querySelector('header button span:nth-child(2)')?.textContent.trim() ?? null`)
  check('a seção fixa se chama "Vokia"', name === 'Vokia', name)
  const actions = await evaluate(`[...${team}.querySelectorAll('header button[aria-label]')].map((b) => b.getAttribute('aria-label'))`)
  const rename = await translate('agents.sections.rename')
  const remove = await translate('agents.sections.delete')
  check('a seção Vokia não oferece renomear nem excluir', !actions.includes(rename) && !actions.includes(remove), actions)
  for (const agent of ['Ember', 'Advisor']) {
    check(`${agent} começa na seção Vokia`, (await evaluate(SECTION_OF_CARD(agent))) === 'time-padrao', await evaluate(SECTION_OF_CARD(agent)))
  }
  const from = await centerOf(CARD('Ember'))
  const to = await centerOf(`document.querySelector('[data-testid=agent-section-${otherSectionId}] header')`)
  await mouse('mouseMoved', from.x, from.y)
  await mouse('mousePressed', from.x, from.y)
  for (let step = 1; step <= DRAG_STEPS; step += 1) {
    await mouse('mouseMoved', from.x + ((to.x - from.x) * step) / DRAG_STEPS, from.y + ((to.y - from.y) * step) / DRAG_STEPS, { buttons: 1 })
  }
  await mouse('mouseReleased', to.x, to.y)
  await sleep(SETTLE_MS)
  check('arrastar o Ember não o tira da seção Vokia', (await evaluate(SECTION_OF_CARD('Ember'))) === 'time-padrao', await evaluate(SECTION_OF_CARD('Ember')))
  await clickElement(CARD('Ember'))
  await sleep(SETTLE_MS)
  await clickElement(`document.querySelector('[data-testid=agent-more-options-toggle]')`)
  await sleep(SETTLE_MS)
  check('a ficha do Ember não oferece trocar de seção', !(await exists(`document.querySelector('[data-testid=agent-section-select]')`)))
  await screenshot('agentes-vokia-team')
}

async function checkDragBetweenSections(id) {
  const before = await sheetName()
  const from = await centerOf(CARD(CUSTOM_NAME))
  const to = await centerOf(`document.querySelector('[data-testid=agent-section-${id}] header')`)
  await mouse('mouseMoved', from.x, from.y)
  await mouse('mousePressed', from.x, from.y)
  for (let step = 1; step <= DRAG_STEPS; step += 1) {
    await mouse('mouseMoved', from.x + ((to.x - from.x) * step) / DRAG_STEPS, from.y + ((to.y - from.y) * step) / DRAG_STEPS, { buttons: 1 })
  }
  await sleep(SETTLE_MS)
  const during = await evaluate(`({ preview: Boolean(document.querySelector('[data-testid=agent-section-${id}] [data-testid=agent-drop-preview]')), ghost: Boolean(document.querySelector('body > div[aria-hidden=true].fixed')) })`)
  check('durante o arrasto aparece a prévia na seção de destino e o fantasma do cartão', during.preview && during.ghost, during)
  await screenshot('agentes-arrastando')
  await mouse('mouseReleased', to.x, to.y)
  await sleep(SETTLE_MS)
  check('soltar move o agente para a seção', (await evaluate(SECTION_OF_CARD(CUSTOM_NAME))) === id, await evaluate(SECTION_OF_CARD(CUSTOM_NAME)))
  check('o clique que encerra o arrasto não troca o agente da ficha', (await sheetName()) === before, { before, after: await sheetName() })
  check('a prévia e o fantasma somem ao soltar', !(await evaluate(`Boolean(document.querySelector('[data-testid=agent-drop-preview]'))`)))
}

async function checkSheetAutosave(agentId) {
  await clickElement(CARD(CUSTOM_NAME))
  await sleep(SETTLE_MS)
  check('clicar no cartão abre a ficha do agente', (await sheetName()) === CUSTOM_NAME, await sheetName())
  await clickElement(`${SHEET}.querySelectorAll('input')[1]`)
  await typeText(CUSTOM_TITLE)
  await sleep(AUTOSAVE_WAIT_MS)
  const saved = await evaluate(`${ROSTER_JS}.agents.find((agent) => agent.id === ${JSON.stringify(agentId)})?.title ?? null`)
  check('o título digitado na ficha grava sozinho', saved === CUSTOM_TITLE, saved)
  check('o cartão da lista mostra o novo título', await evaluate(`${CARD(CUSTOM_NAME)}?.textContent.includes(${JSON.stringify(CUSTOM_TITLE)}) ?? false`))
  await clickElement(`document.querySelector('[data-testid=agent-more-options-toggle]')`)
  await sleep(SETTLE_MS)
  const selectedSection = await evaluate(`document.querySelector('[data-testid=agent-section-select] select, select[data-testid=agent-section-select]')?.selectedOptions[0]?.textContent.trim() ?? document.querySelector('[data-testid=agent-section-select]')?.textContent.trim() ?? null`)
  check('"mais opções" mostra a seção do agente na ficha', selectedSection?.includes(SECTION_RENAMED) ?? false, selectedSection)
}

async function checkFollowTier(agentId) {
  const select = `document.querySelector('[data-testid=agent-follow-tier-select] select')`
  const follow = `document.querySelector('[data-testid=agent-follow-global]')`
  const stored = () => evaluate(`(() => { const a = ${ROSTER_JS}.agents.find((agent) => agent.id === ${JSON.stringify(agentId)}); return { follow: a.followDefaultLlm, tier: a.modelTier ?? null } })()`)
  const options = await evaluate(`[...${select}.options].map((option) => option.value)`)
  check('quem segue o provedor principal só tem níveis reais para escolher', options.join() === 'basic,intermediate,advanced' && (await evaluate(`${select}.value`)) === 'basic', options)
  await evaluate(`(() => { const s = ${select}; s.value = 'advanced'; s.dispatchEvent(new Event('change', { bubbles: true })) })()`)
  check('trocar o nível na ficha grava no agente', await waitUntil(async () => (await stored()).tier === 'advanced', ROSTER_TIMEOUT_MS), await stored())
  await screenshot('agentes-nivel')

  await evaluate(`(async () => {
    const roster = ${ROSTER_JS}
    const { id, builtin, extraInstructions, ...profile } = roster.agents.find((agent) => agent.id === ${JSON.stringify(agentId)})
    await roster.update(id, { ...profile, cli: 'claude', model: 'opus', modelTier: null, followDefaultLlm: false })
  })()`)
  await sleep(SETTLE_MS)
  check('com modelo próprio a ficha não pede nível', !(await exists(select)) && (await stored()).tier === null, await stored())
  await clickElement(follow)
  await waitUntil(async () => (await stored()).follow, ROSTER_TIMEOUT_MS)
  check('voltar a seguir o provedor principal já grava um nível', (await stored()).tier === 'intermediate' && (await evaluate(`${select}?.value ?? null`)) === 'intermediate', await stored())
}

async function checkNewAgentTier() {
  const tier = `document.querySelector('[data-testid=new-agent-follow-tier] select')`
  await clickElement(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(await translate('agents.newAgent'))})`)
  await sleep(SETTLE_MS)
  check('o diálogo de novo agente pede o nível ao seguir o provedor principal', (await evaluate(`${tier}?.value ?? null`)) === 'intermediate')
  await screenshot('agentes-novo-nivel')
  await pressEscape()
}

async function checkModelPicker() {
  const dialog = `document.querySelector('[data-testid=model-selector-dialog]')`
  const label = await translate('agents.panel.modelLabel')
  const row = `[...${SHEET}.querySelectorAll('button')].find((b) => b.textContent.includes(${JSON.stringify(label)}))`
  await clickElement(row)
  await sleep(SETTLE_MS * 2)
  check('a linha "modelo" abre o seletor com a busca em foco', (await exists(dialog)) && (await evaluate(`document.activeElement?.dataset.testid === 'model-selector-search'`)))
  // Abrir o seletor dispara a descoberta de modelos: o provedor fica "verificando" até ela terminar.
  const statusSettled = await waitUntil(
    () => evaluate(`!Object.values(${PROVIDERS_JS}.checkingStatus).some(Boolean) && !Object.values(${PROVIDERS_JS}.discovering).some(Boolean)`),
    STATUS_TIMEOUT_MS,
  )
  // O provedor aberto de início pode não ter modelos nesta máquina; abre um que tenha, como o usuário faria.
  const withModels = await evaluate(`${PROVIDERS_JS}.providers.find((p) => p.installed && (p.models?.length ?? 0) > 0)?.id ?? null`)
  if (withModels) {
    await clickElement(`document.querySelector('[data-testid=provider-rail-item-${withModels}]')`)
    await sleep(SETTLE_MS)
  }
  const rails = await evaluate(`document.querySelectorAll('[data-testid^=provider-rail-item-]').length`)
  const options = await evaluate(`document.querySelectorAll('[data-testid=model-selector-option]').length`)
  // Sem o CLI instalado na máquina do teste, o provedor aberto mostra o convite para conectar em vez dos modelos.
  const actionable = await exists(`document.querySelector('[data-testid=provider-actionable-state]')`)
  info('provedor aberto no seletor', await evaluate(`(() => { const active = document.querySelector('[data-testid^=provider-rail-item-][aria-current=true], [data-testid^=provider-rail-item-][aria-selected=true], [data-testid^=provider-rail-item-][aria-pressed=true]'); return { rail: active?.dataset.testid ?? null, empty: Boolean(document.querySelector('[data-testid=model-selector-empty]')), text: document.querySelector('[data-testid=model-selector-search]')?.closest('[role=dialog]')?.innerText.replace(/\\s+/g, ' ').slice(0, 300) ?? null } })()`))
  info('modelos no store por provedor', await evaluate(`${PROVIDERS_JS}.providers.map((p) => ({ id: p.id, installed: p.installed, status: p.connectionStatus, models: p.models?.length ?? 0, tiers: Object.values(p.tiers ?? {}).filter(Boolean).length }))`))
  info('busca do seletor', await evaluate(`document.querySelector('[data-testid=model-selector-search]')?.value ?? null`))
  const pickerLabel = 'o seletor lista provedores no trilho e, no provedor aberto, modelos ou o convite para conectar'
  if (!statusSettled && options === 0 && !actionable) unverified(pickerLabel, 'a checagem e a descoberta de modelos dos provedores não terminaram a tempo')
  else check(pickerLabel, rails > 0 && (options > 0 || actionable), { rails, options, actionable })
  await screenshot('agentes-seletor-modelo')
  const highlightedBefore = await evaluate(`[...document.querySelectorAll('[data-testid=model-selector-option]')].findIndex((o) => o.classList.contains('bg-surface-2'))`)
  await pressKey('ArrowDown', 'ArrowDown', 40)
  const highlightedAfter = await evaluate(`[...document.querySelectorAll('[data-testid=model-selector-option]')].findIndex((o) => o.classList.contains('bg-surface-2'))`)
  info('destaque do teclado', { highlightedBefore, highlightedAfter })
  if (options < 2) unverified('a seta para baixo move o destaque para outro modelo', `o provedor aberto lista ${options} modelo(s)`)
  else check('a seta para baixo move o destaque para outro modelo', highlightedAfter !== highlightedBefore, { highlightedBefore, highlightedAfter })
  await typeText('zz-nenhum-modelo-zz')
  check('a busca sem resultado mostra o aviso de vazio', await exists(`document.querySelector('[data-testid=model-selector-empty]')`))
  await applyLanguage(evaluate, 'en-US')
  await sleep(SETTLE_MS)
  const empty = await evaluate(`document.querySelector('[data-testid=model-selector-empty]')?.textContent.trim() ?? null`)
  check('o seletor troca de idioma aberto', empty === (await translate('providers.picker.emptySearch')), empty)
  await applyLanguage(evaluate, 'pt-BR')
  await sleep(SETTLE_MS)
  await pressEscape()
  check('Esc fecha o seletor e devolve o foco à linha do modelo', !(await exists(dialog)) && (await activeText()).includes(label), await activeText())
}

async function checkSubpanelFocus() {
  const label = await translate('agents.panel.instructionsLabel')
  await clickElement(`[...${SHEET}.querySelectorAll('button')].find((b) => b.textContent.includes(${JSON.stringify(label)}))`)
  await sleep(SETTLE_MS)
  const close = `document.querySelector('[data-testid=agent-subpanel-close]')`
  check('a linha de instruções abre o subpainel', await exists(close))
  await clickElement(close)
  await sleep(SETTLE_MS)
  check('fechar o subpainel devolve o foco à linha que o abriu', (await activeText()).includes(label), await activeText())
}

async function checkAdvancedModal() {
  const modal = `document.querySelector('[data-testid=agent-advanced-modal]')`
  await dismissCornerOverlays(evaluate)
  await sleep(SETTLE_MS)
  info('alvo do clique em avançado', await evaluate(`(() => { const t = document.querySelector('[data-testid=agent-advanced-toggle]'); if (!t) return null; const b = t.getBoundingClientRect(); const hit = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2); return { rect: [Math.round(b.left), Math.round(b.top), Math.round(b.width), Math.round(b.height)], viewport: [innerWidth, innerHeight], hit: hit?.closest('[data-testid]')?.dataset.testid ?? hit?.tagName ?? null } })()`))
  await clickElement(`document.querySelector('[data-testid=agent-advanced-toggle]')`)
  await sleep(SETTLE_MS)
  const heading = await translate('agents.panel.rulesAndNotify', { rules: await translate('agents.sectionRules'), notify: await translate('agents.sectionNotify') })
  const headings = await evaluate(`[...(${modal}?.querySelectorAll('h3') ?? [])].map((h) => h.textContent.trim())`)
  check('a janela avançada abre com as quatro seções', headings.length === 4 && headings.includes(heading), { headings, heading })
  await screenshot('agentes-avancado')
  const openBeforeEscape = await exists(modal)
  await pressEscape()
  await sleep(SETTLE_MS)
  check('Esc fecha a janela avançada', openBeforeEscape && !(await exists(modal)), { openBeforeEscape })
  await clickElement(`document.querySelector('[data-testid=agent-advanced-toggle]')`)
  await sleep(SETTLE_MS)
  const openBeforeClick = await exists(modal)
  await mouse('mouseMoved', 8, 8)
  await mouse('mousePressed', 8, 8)
  await mouse('mouseReleased', 8, 8)
  await sleep(SETTLE_MS)
  check('clicar fora fecha a janela avançada', openBeforeClick && !(await exists(modal)), { openBeforeClick })
}

async function checkLiveLanguage() {
  const chips = () => evaluate(`[...document.querySelectorAll('[data-testid^=agents-domain-chip-] span:first-child')].map((span) => span.textContent.trim())`)
  const portuguese = await chips()
  await applyLanguage(evaluate, 'en-US')
  await sleep(SETTLE_MS)
  const english = await chips()
  const expected = await translate('agents.panel.filterAll')
  check('os filtros trocam para inglês sem recarregar', english[0] === expected && english[0] !== portuguese[0], { portuguese, english })
  await clickElement(`document.querySelector('[data-testid=agent-advanced-toggle]')`)
  await sleep(SETTLE_MS)
  const heading = await translate('agents.panel.rulesAndNotify', { rules: await translate('agents.sectionRules'), notify: await translate('agents.sectionNotify') })
  check('a janela avançada também troca de idioma', await evaluate(`[...document.querySelectorAll('[data-testid=agent-advanced-modal] h3')].some((h) => h.textContent.trim() === ${JSON.stringify(heading)})`), heading)
  await screenshot('agentes-en-us')
  await pressEscape()
  await applyLanguage(evaluate, 'pt-BR')
  await sleep(SETTLE_MS)
}

await cdp.connect()
await cdp.waitForAppMount()
await viewport(1600, 1000)
await sleep(SETTLE_MS)
await applyLanguage(evaluate, 'pt-BR')
await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
// Sem projeto selecionado o app volta da página Agentes para o Work.
await selectBaseProject(evaluate, { composer: false })
await dismissCornerOverlays(evaluate)
await navigate('agentes')
await sleep(SETTLE_MS * 2)
// A página abre em Fluxos; o painel testado é a aba Agentes.
const agentsTab = `[...document.querySelectorAll('button')].find((b) => b.textContent.trim().startsWith(${JSON.stringify(`${await translate('agents.tabAgents')} (`)}))`
await waitUntil(() => exists(agentsTab), ROSTER_TIMEOUT_MS)
await clickElement(agentsTab)
await sleep(SETTLE_MS)
const agentId = await createCustomAgent()
await sleep(SETTLE_MS)
await waitUntil(() => evaluate(`Boolean(${LIST})`), 5000)
info('seções carregadas', await evaluate(`(() => { const s = ${GLOBALS_JS}.$pinia._s.get('agentSections'); return s ? { count: s.sections?.length } : 'sem store agentSections' })()`))
check('a lista vem dividida em seções, com a seção Vokia', await evaluate(`Boolean(${LIST})`))
await screenshot('agentes-inicial')
await checkDomainFiltersAndSearch()
const sectionId = await checkCreateSection()
await checkRenameSection(sectionId)
await checkVokiaTeam(sectionId)
await checkDragBetweenSections(sectionId)
await checkSheetAutosave(agentId)
await checkFollowTier(agentId)
await checkNewAgentTier()
await checkModelPicker()
await checkSubpanelFocus()
await checkAdvancedModal()
await checkLiveLanguage()
const errors = await evaluate('window.__errs')
check('sem exceções não tratadas no WebView', errors.length === 0, errors)

cdp.close()
process.exit(run.report())

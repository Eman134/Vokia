// E2E do modal de pedido de plano (PlanDialog). Uso (via plano-pedido-rodar.sh): node e2e/plano-pedido.cdp.mjs <pre|run|post|report> unica
// Roda no app Tauri de verdade com o CLI falso: o pedido sai por send_request real e a nota é gravada no SQLite real.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { spawnSync } from 'node:child_process'
import { BASE_PROJECT_FOLDER, createCdp, selectBaseProject, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { pageMountModal, pageUnmountModal } from './backlog-montagem.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-plano-pedido'
const OUT_DIR = process.env.PERSIST_OUT_DIR
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const SETTLE_MS = 250
const POLL_MS = 200
const WAIT_TIMEOUT_MS = 30000
const SLOW_REPLY_MS = 2500
const NOTE = 'Reaproveite o fluxo do cartão.\nNão mexa no schema de pedidos.'
const NOTE_PREFIX = 'Instruções do usuário (têm prioridade sobre o resto):'
const PROPOSAL = '#plano-pronto\n#estimativa ~1 dia\n#lote 1|Modelo de cobrança|base|tabela; estados\n#lote 2|Tela de QR|tela|componente\n#risco o banco pode atrasar\nResumo curto do plano.'
const DIALOG = `window.__pp.host.querySelector('[role="dialog"][aria-modal="true"]')`
const PANEL = `window.__pp.host.querySelector('[data-testid="plan-panel"]')`
const POPOVER = `${DIALOG}?.querySelector('[role="dialog"]:not([aria-modal])')`
const AGENT_SLOT = `window.__pp.host.querySelector('[data-testid="plan-agent-slot"] button')`
const DEPTH_SLOT = `window.__pp.host.querySelector('[data-testid="plan-depth-slot"] button')`
const NOTE_FIELD = `window.__pp.host.querySelector('[data-testid="plan-note"]')`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: 'plano-pedido',
  resultPath: 'e2e/RESULTADO-plano-pedido.md',
  title: 'Modal de pedido de plano (frase com lacunas e nota salva)',
  scriptName: 'plano-pedido.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/plano-pedido-rodar.sh',
})
const { check } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, clickElement, send, invoke } = cdp
const pageRun = (fn, ...args) => evaluate(`(${fn.toString()})(...${JSON.stringify(args)})`)
const json = (expression) => evaluate(`JSON.parse(JSON.stringify(${expression}))`)
const textOf = (expression) => evaluate(`${expression}?.innerText.replace(/\\s+/g, ' ').trim() ?? null`)
const BUTTON = (root, text) => `[...(${root}?.querySelectorAll('button') ?? [])].find((b) => b.textContent.replace(/\\s+/g, ' ').trim() === ${JSON.stringify(text)})`
const dialogTitle = () => textOf(`${DIALOG}?.querySelector('header b')`)
const AGENT_OPTION = (id) => `window.__pp.host.querySelector('[role="radio"][data-agent="${id}"]')`
const planOf = (id) => json(`window.__pp.plan.planOf(${JSON.stringify(id)})`)
const INTERPRETER_PREFIX = 'You extract a task definition'
const fakeCalls = () =>
  readFileSync(join(FAKE_DIR, 'fake-log.jsonl'), 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)).filter((call) => !call.role.startsWith(INTERPRETER_PREFIX))

const item = (id, title) => ({ id, title, type: 'task', state: 'vazio', tags: [], who: 'voce', by: 'voce', origin: 'usuario', branch: null, worktreePath: null })
const ITEMS = [item('PP-A', 'Checkout com Pix'), item('PP-B', 'Recibo por e-mail'), item('PP-C', 'Ocupado'), item('PP-D', 'Bloqueado')]

// Funções de página: montam o PlanDialog com o pinia do próprio app. Não podem usar constantes do Node.
async function pageMountDialog() {
  const vueUrl = performance.getEntriesByType('resource').map((entry) => entry.name).find((name) => name.includes('/node_modules/.vite/deps/vue.js'))
  const vue = await import(vueUrl)
  const { default: PlanDialog } = await import('/src/features/backlog/PlanDialog.vue')
  const { useBacklog } = await import('/src/features/backlog/useBacklog.ts')
  const { useItemPlan } = await import('/src/features/backlog/useItemPlan.ts')
  const pinia = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia
  const host = document.createElement('div')
  document.body.append(host)
  const app = vue.createApp({ render: () => vue.h(PlanDialog) })
  app.use(pinia)
  app.mount(host)
  const stores = pinia._s
  const split = ['connection', 'feed', 'requests'].map((id) => stores.get(id)).filter(Boolean)
  const team = new Proxy({}, { get: (_, prop) => split.find((store) => prop in store)?.[prop] })
  window.__pp = { app, host, backlog: useBacklog(pinia), plan: useItemPlan(pinia), team, projects: stores.get('projects') }
}

function pageUnmountDialog() {
  if (window.__pp === undefined) return
  window.__pp.plan.closeDialog()
  window.__pp.app.unmount()
  window.__pp.host.remove()
  delete window.__pp
}

function pageTypeNote(text) {
  const field = window.__pp.host.querySelector('[data-testid="plan-note"]')
  field.value = text
  field.dispatchEvent(new Event('input', { bubbles: true }))
}

function pageKey(selector, key, ctrlKey) {
  const target = selector === null ? document.activeElement : window.__pp.host.querySelector(selector)
  target.dispatchEvent(new KeyboardEvent('keydown', { key, ctrlKey, bubbles: true, cancelable: true }))
}

function pageScrollState() {
  const dialog = window.__pp.host.querySelector('[role="dialog"][aria-modal="true"]')
  const popover = dialog.querySelector('[role="dialog"]:not([aria-modal])')
  const box = popover?.getBoundingClientRect()
  return {
    dialogScrolls: dialog.scrollHeight > dialog.clientHeight,
    position: popover ? getComputedStyle(popover).position : null,
    insideViewport: box ? box.top >= 0 && box.bottom <= window.innerHeight && box.left >= 0 && box.right <= window.innerWidth : false,
  }
}

function resetFake(config) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(join(FAKE_DIR, 'fake-log.jsonl'), '')
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify(config))
}

async function waitUntil(expressionJs, description) {
  const deadline = Date.now() + WAIT_TIMEOUT_MS
  while (Date.now() < deadline) {
    if (await evaluate(expressionJs)) return
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description}`)
}

async function openDialog(id, tab = 'pedir') {
  await evaluate('window.__pp.plan.closeDialog()')
  await sleep(60)
  await evaluate(`window.__pp.plan.openDialog(${JSON.stringify(id)}, ${JSON.stringify(tab)})`)
  await sleep(SETTLE_MS)
}

async function screenshot(name) {
  const shot = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(shot.data, 'base64'))
}

async function projectId() {
  return evaluate('window.__pp.projects.selected.id')
}

async function storedNote(id) {
  const listed = await invoke('list_backlog', { projectId: await projectId() })
  return listed.ok?.items.find((current) => current.id === id)?.planNote ?? null
}

async function quiesce() {
  await waitUntil('window.__pp.team.thinkingAgent === undefined', 'agentes ociosos')
  await sleep(SLOW_REPLY_MS + 1500)
  await waitUntil('window.__pp.team.thinkingAgent === undefined', 'agentes ociosos de novo')
}

async function seed() {
  const id = await projectId()
  for (const current of ITEMS) {
    const saved = await invoke('save_backlog_item', { projectId: id, item: current })
    if (saved.err !== undefined) throw new Error(`save_backlog_item falhou: ${JSON.stringify(saved.err)}`)
  }
  await evaluate(`window.__pp.backlog.load(${id})`)
  await waitUntil(`window.__pp.backlog.items.some((current) => current.id === 'PP-D')`, 'itens carregados')
}

async function vincularVazio() {
  await openDialog('PP-A', 'vincular')
  const text = await textOf(PANEL)
  check('Vincular sem planos mostra "Nenhum plano para vincular ainda." e uma ação', text.includes('Nenhum plano para vincular ainda.') && text.includes('Pedir um plano'), text)
  check('o modal de vincular não mostra o pedido (modais separados, sem abas)', !text.includes('Peça a') && (await evaluate('window.__pp.host.querySelector(\x27[role="tablist"]\x27)')) === null, text)
  check('título do modal de vincular: "Vincular plano a <título>"', (await dialogTitle()) === 'Vincular plano a Checkout com Pix', await dialogTitle())
  await clickElement(BUTTON(PANEL, 'Pedir um plano'))
  await sleep(SETTLE_MS)
  check('"Pedir um plano" troca para o modal de pedir', (await dialogTitle()) === 'Pedir plano para Checkout com Pix' && (await textOf(PANEL)).includes('Peça a'), await dialogTitle())
}

async function frasePadrao() {
  await openDialog('PP-A')
  const header = await textOf(`${DIALOG}.querySelector('header')`)
  check('cabeçalho "Pedir plano para <título>" com o id à parte, sem " · "', header.includes('Pedir plano para Checkout com Pix') && header.includes('PP-A') && !header.includes(' · '), header)
  check('o modal de pedir não tem abas nem a lista de vincular', (await evaluate('window.__pp.host.querySelector(\x27[role="tablist"]\x27)')) === null && (await evaluate(`${PANEL}.querySelector('input[type="search"]')`)) === null)
  const sentence = await textOf(`window.__pp.host.querySelector('[data-testid="plan-sentence"]')`)
  check('a frase vem pronta: "Peça a Ember um plano completo."', /Peça a Ember um plano completo\s?\./.test(sentence), sentence)
  check('a lacuna do agente mostra o retrato ao lado do nome', (await evaluate(`${AGENT_SLOT}.querySelector('svg[role="img"]') !== null`)) === true)
  check('o painel no modal não tem borda própria (sem caixa dentro de caixa)', (await evaluate(`${PANEL}.classList.contains('border')`)) === false)
  check('a nota começa vazia num item sem nota salva', (await evaluate(`${NOTE_FIELD}.value`)) === '')
  check('o botão "Pedir plano" está habilitado e sem motivo de bloqueio', (await evaluate(`${BUTTON(PANEL, 'Pedir plano')}.disabled`)) === false && (await evaluate(`${PANEL}.querySelector('[role="status"]')`)) === null)
  await screenshot('pedir-claro')
}

async function lacunaDoAgente() {
  await clickElement(AGENT_SLOT)
  await sleep(SETTLE_MS)
  const state = await pageRun(pageScrollState)
  check('o elenco abre por cima do modal (position fixed), dentro da janela e sem rolagem no diálogo', state.position === 'fixed' && state.insideViewport && !state.dialogScrolls, state)
  check('a lacuna aberta tem aria-expanded=true', (await evaluate(`${AGENT_SLOT}.getAttribute('aria-expanded')`)) === 'true')
  const recommended = await textOf(AGENT_OPTION('ember'))
  check('Ember aparece como recomendado e marcado', recommended.includes('recomendado') && (await evaluate(`${AGENT_OPTION('ember')}.getAttribute('aria-checked')`)) === 'true', recommended)
  await screenshot('elenco-aberto')
  await pageRun(pageKey, null, 'Escape', false)
  await sleep(SETTLE_MS)
  check('Escape fecha só o popover: o modal continua aberto', (await evaluate(`${POPOVER} === null`)) && (await evaluate('window.__pp.plan.dialogItemId')) === 'PP-A')
  check('o foco volta para a lacuna do agente', (await evaluate(`document.activeElement === ${AGENT_SLOT}`)) === true)
  await clickElement(AGENT_SLOT)
  await sleep(SETTLE_MS)
  await clickElement(`${DIALOG}.querySelector('header')`)
  await sleep(SETTLE_MS)
  check('clique fora do popover fecha o popover', (await evaluate(`${POPOVER} === null`)) === true)
  await clickElement(AGENT_SLOT)
  await sleep(SETTLE_MS)
  await clickElement(AGENT_OPTION('vexa'))
  await sleep(SETTLE_MS)
  const sentence = await textOf(`window.__pp.host.querySelector('[data-testid="plan-sentence"]')`)
  check('escolher Vexa fecha o elenco e troca a lacuna', (await evaluate(`${POPOVER} === null`)) && sentence.includes('Peça a Vexa'), sentence)
  check('o rótulo da nota acompanha o agente: "e diga a Vexa:"', (await textOf(PANEL)).includes('e diga a Vexa:'))
}

async function lacunaDaProfundidade() {
  await clickElement(DEPTH_SLOT)
  await sleep(SETTLE_MS)
  const cards = await textOf(POPOVER)
  check('as fichas dizem o efeito de cada profundidade, sem " · "', cards.includes('Um lote, sem pesquisa') && cards.includes('Lê o código e a memória') && !cards.includes(' · '), cards)
  await clickElement(`window.__pp.host.querySelector('[role="radio"][data-depth="rapido"]')`)
  await sleep(SETTLE_MS)
  check('escolher Rápido fecha as fichas e a lacuna diz "rápido"', (await evaluate(`${POPOVER} === null`)) && (await textOf(DEPTH_SLOT)) === 'rápido')
}

async function pedirComNota() {
  resetFake({ delayMs: SLOW_REPLY_MS, script: [PROPOSAL] })
  await pageRun(pageTypeNote, NOTE)
  await pageRun(pageKey, '[data-testid="plan-note"]', 'Enter', true)
  await waitUntil(`window.__pp.plan.planOf('PP-A').state === 'gerando'`, 'gerando depois do Ctrl+Enter')
  const draft = await textOf(`window.__pp.host.querySelector('[data-testid="plan-draft"]')`)
  check('Ctrl+Enter na nota pede o plano e o modal mostra "Vexa está escrevendo o plano"', draft?.includes('Vexa está escrevendo o plano'), draft)
  check('o estado escrevendo não inventa progresso (sem ✓ nem lista de etapas fixas)', !(await textOf(PANEL)).includes('✓') && !(await textOf(PANEL)).includes('Ler memória e o grafo do código'))
  await screenshot('escrevendo-claro')
  await waitUntil(`window.__pp.plan.planOf('PP-A').state === 'proposto'`, 'proposta').catch(async (error) => {
    const feedTail = await json('window.__pp.team.feed.slice(-6).map((e) => ({ type: e.type, from: e.from, to: e.to, text: String(e.text ?? e.message ?? "").slice(0, 120) }))')
    check('diagnóstico: proposta não chegou', false, { plan: await planOf('PP-A'), feedTail, calls: fakeCalls().map((call) => ({ role: call.role.slice(0, 20), reply: String(call.reply).slice(0, 80), injected: call.injected })) })
    throw error
  })
  const calls = fakeCalls()
  const message = calls[0]?.message ?? ''
  check('o pedido real foi para a Vexa, com profundidade rápida e a nota como instrução do usuário', calls.length === 1 && calls[0].role.includes('You are Vexa') && message.includes('Seja rápido') && message.includes(`${NOTE_PREFIX}\n${NOTE}`), message.slice(-500))
  check('a instrução final segue como último parágrafo do prompt', message.split('\n\n').at(-1).startsWith('Quando terminar'), message.slice(-200))
  await waitUntil(`window.__pp.backlog.items.find((current) => current.id === 'PP-A')?.planNote !== undefined`, 'nota na store')
  await sleep(SETTLE_MS)
  check('a nota ficou salva no SQLite do item', (await storedNote('PP-A')) === NOTE, await storedNote('PP-A'))
  await waitUntil('window.__pp.team.thinkingAgent === undefined', 'fim do fluxo da Vexa')
}

async function propostaEAjuste() {
  const text = await textOf(PANEL)
  check('a proposta mostra os lotes, o risco e as ações', text.includes('Vexa propôs 2 lotes, ~1 dia') && text.includes('Modelo de cobrança') && text.includes('Risco: o banco pode atrasar') && text.includes('Aceitar e vincular'), text)
  await clickElement(BUTTON(PANEL, 'Ajustar'))
  await sleep(SETTLE_MS)
  const adjusting = await textOf(PANEL)
  check('Ajustar abre na margem e mostra a nota salva que vai junto', adjusting.includes('o que ajustar?') && adjusting.includes('Vai junto a nota salva: Reaproveite o fluxo do cartão.'), adjusting)
  await screenshot('proposta-ajuste-claro')
  await clickElement(BUTTON(PANEL, 'Ajustar'))
}

async function notaAoReabrir() {
  await evaluate(`window.__pp.plan.discard('PP-A')`)
  await evaluate('window.__pp.plan.closeDialog()')
  await evaluate(`window.__pp.backlog.load(${await projectId()})`)
  await waitUntil(`window.__pp.backlog.items.some((current) => current.id === 'PP-A')`, 'recarga do banco')
  await openDialog('PP-A')
  check('depois de recarregar do banco e reabrir, a nota volta preenchida', (await evaluate(`${NOTE_FIELD}.value`)) === NOTE, await evaluate(`${NOTE_FIELD}.value`))
}

async function aceitarEVincularPeloPreview() {
  resetFake({ delayMs: 400, script: [PROPOSAL] })
  await clickElement(BUTTON(PANEL, 'Pedir plano'))
  await waitUntil(`window.__pp.plan.planOf('PP-A').state === 'proposto'`, 'proposta para aceitar')
  await waitUntil('window.__pp.team.thinkingAgent === undefined', 'fim do fluxo')
  await clickElement(BUTTON(PANEL, 'Aceitar e vincular'))
  await sleep(SETTLE_MS)
  check('aceitar vincula o plano', (await planOf('PP-A')).state === 'vinculado')

  await openDialog('PP-B', 'vincular')
  await evaluate(`(() => { const field = ${PANEL}.querySelector('input[type="search"]'); field.value = 'zzz'; field.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await sleep(SETTLE_MS)
  check('a busca sem resultado avisa "Nenhum plano com esse nome."', (await textOf(PANEL)).includes('Nenhum plano com esse nome.'))
  await evaluate(`(() => { const field = ${PANEL}.querySelector('input[type="search"]'); field.value = 'pix'; field.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await sleep(SETTLE_MS)
  await clickElement(`${PANEL}.querySelector('[data-testid="plan-link-list"] button')`)
  await sleep(SETTLE_MS)
  const preview = await textOf(PANEL)
  check('o plano escolhido se abre com resumo e lotes antes de vincular', preview.includes('Resumo curto do plano.') && preview.includes('Tela de QR') && preview.includes('Vincular este plano'), preview)
  await screenshot('vincular-preview-claro')
  await clickElement(BUTTON(PANEL, 'Vincular este plano'))
  await sleep(SETTLE_MS)
  const linked = await planOf('PP-B')
  check('"Vincular este plano" vincula o item ao plano escolhido', linked.state === 'vinculado' && linked.plan.name === 'Checkout com Pix', linked)
}

async function agenteOcupadoEBloqueio() {
  resetFake({ delayMs: 15000 })
  const requested = evaluate(`window.__pp.plan.request('PP-C', 'vexa', 'rapido').then(() => 'resolvido', (error) => String(error))`)
  await sleep(SETTLE_MS * 4)
  check('diagnóstico: pedido direto à Vexa', true, { plan: await planOf('PP-C'), awaiting: await evaluate(`window.__pp.plan.isAgentAwaiting('vexa')`), thinking: await evaluate('window.__pp.team.thinkingAgent?.id ?? null'), calls: fakeCalls().length })
  await waitUntil(`window.__pp.plan.planOf('PP-C').state === 'gerando'`, 'Vexa ocupada').catch(async (error) => { throw new Error(`${error.message}: ${JSON.stringify(await planOf('PP-C'))} ${await Promise.race([requested, sleep(10).then(() => 'pendente')])}`) })
  await openDialog('PP-D')
  await clickElement(AGENT_SLOT)
  await sleep(SETTLE_MS)
  const busy = await json(`({ disabled: ${AGENT_OPTION('vexa')}.getAttribute('aria-disabled'), text: ${AGENT_OPTION('vexa')}.innerText })`)
  check('no elenco, Vexa aparece como "escrevendo outro plano" e indisponível', busy.disabled === 'true' && busy.text.includes('escrevendo outro plano'), busy)
  await clickElement(AGENT_OPTION('vexa'))
  await sleep(SETTLE_MS)
  check('clicar na Vexa ocupada não troca o agente', (await textOf(AGENT_SLOT)).includes('Ember'))
  await pageRun(pageKey, null, 'Escape', false)
  await sleep(SETTLE_MS)
  const reason = await textOf(`${PANEL}.querySelector('[role="status"]')`)
  const disabled = await evaluate(`${BUTTON(PANEL, 'Pedir plano')}.disabled`)
  check('com um agente respondendo, o botão desabilita e a linha diz o motivo', disabled === true && typeof reason === 'string' && reason.includes('Espere terminar'), { disabled, reason })
  await screenshot('bloqueado-claro')
  await evaluate(`window.__pp.plan.cancel('PP-C')`)
}

async function botoesDoModalDoItem() {
  await evaluate('window.__pp.plan.closeDialog()')
  await pageRun(pageMountModal)
  await evaluate(`window.__bk.backlog.open('PP-D')`)
  await sleep(SETTLE_MS)
  const aside = `window.__bk.host.querySelector('[data-testid="plan-panel"]')`
  const buttons = await json(`[...${aside}.querySelectorAll('button')].map((b) => ({ text: b.textContent.trim(), label: b.getAttribute('aria-label'), icon: b.querySelector('svg') !== null }))`)
  check('no modal do item, as ações são as do card: "Triar" com ícone e o botão de vincular com ícone', buttons.length === 2 && buttons[0].text === 'Triar' && buttons[0].icon && buttons[1].label === 'Vincular plano' && buttons[1].icon, buttons)
  check('o modal do item não tem mais a lista de rádios de vincular', (await evaluate(`${aside}.querySelectorAll('input[type="radio"]').length`)) === 0)
  await screenshot('modal-item-acoes-claro')
  await clickElement(`[...${aside}.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Vincular plano')`)
  await sleep(SETTLE_MS)
  check('o botão de vincular fecha o modal do item e abre o modal de vincular', (await evaluate('window.__bk.backlog.openId')) === null && (await evaluate('window.__pp.plan.dialogItemId')) === 'PP-D' && (await dialogTitle()) === 'Vincular plano a Bloqueado', await dialogTitle())
  await evaluate(`window.__bk.backlog.open('PP-D')`)
  await evaluate('window.__pp.plan.closeDialog()')
  await sleep(SETTLE_MS)
  await clickElement(`[...window.__bk.host.querySelector('[data-testid="plan-panel"]').querySelectorAll('button')].find((b) => b.textContent.trim() === 'Triar')`)
  await sleep(SETTLE_MS)
  check('"Triar" fecha o modal do item e abre o modal de pedir', (await evaluate('window.__bk.backlog.openId')) === null && (await dialogTitle()) === 'Pedir plano para Bloqueado', await dialogTitle())
  await evaluate('window.__pp.plan.closeDialog()')
  await pageRun(pageUnmountModal)
}

async function temaEscuro() {
  await evaluate(`document.documentElement.dataset.theme = 'dark'`)
  await openDialog('PP-D')
  await sleep(SETTLE_MS)
  await screenshot('pedir-escuro')
  await clickElement(AGENT_SLOT)
  await sleep(SETTLE_MS)
  await screenshot('elenco-escuro')
  await pageRun(pageKey, null, 'Escape', false)
  await evaluate(`document.documentElement.removeAttribute('data-theme')`)
  check('prints claro e escuro gerados', true)
}

const ITEM_BRANCH_PREFIX = 'vokia/PP-'
const GIT_IDENTITY = ['-c', 'user.name=Vokia E2E', '-c', 'user.email=e2e@vokia.invalid']

function git(...args) {
  const result = spawnSync('git', [...GIT_IDENTITY, ...args], { cwd: BASE_PROJECT_FOLDER, encoding: 'utf8' })
  if (result.status !== 0) throw new Error(`git ${args.join(' ')} falhou: ${result.stderr}`)
  return result.stdout
}

// O pedido de plano abre worktree: a pasta do projeto de base precisa ser um repositório com pelo menos um commit.
function ensureGitProject() {
  mkdirSync(BASE_PROJECT_FOLDER, { recursive: true })
  if (spawnSync('git', ['rev-parse', '--verify', 'HEAD'], { cwd: BASE_PROJECT_FOLDER }).status !== 0) {
    git('init', '-q')
    git('commit', '-q', '--allow-empty', '-m', 'base')
  }
  // Os worktrees ficam no app_data (zerado no pre), mas as branches vokia/PP-* de rodadas anteriores ficam no repo e travariam os mesmos ids.
  git('worktree', 'prune')
  const stale = git('branch', '--list', `${ITEM_BRANCH_PREFIX}*`, '--format=%(refname:short)').split('\n').filter(Boolean)
  if (stale.length) git('branch', '-D', ...stale)
}

async function main() {
  ensureGitProject()
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await selectBaseProject(evaluate)
    await evaluate(`document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('projects').load()`)
    await pageRun(pageMountDialog)
    await seed()
    const scenarios = [vincularVazio, frasePadrao, lacunaDoAgente, lacunaDaProfundidade, pedirComNota, propostaEAjuste, notaAoReabrir, aceitarEVincularPeloPreview, agenteOcupadoEBloqueio, botoesDoModalDoItem, temaEscuro]
    for (const scenario of scenarios) {
      await quiesce()
      try {
        await scenario()
      } catch (error) {
        check(`cenário ${scenario.name} roda até o fim`, false, String(error.stack ?? error))
      }
    }
    await pageRun(pageUnmountDialog)
  } finally {
    cdp.close()
  }
}

if (MODE === 'report') kit.report()
else if (MODE === 'restore') kit.restoreDirAcl()
else if (MODE === 'pre') kit.resetDataDir()
else if (MODE === 'post') {
  // sem pós-processamento
} else if (MODE === 'run') {
  main().catch((error) => {
    check('erro de execução', false, String(error.stack ?? error))
    process.exitCode = 1
  })
} else throw new Error(`modo desconhecido: ${MODE} ${PHASE}`)

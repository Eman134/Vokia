import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const CDP_PORT = process.env.PLANOS_CDP_PORT ?? '9347'
const APP_URL = process.env.PLANOS_APP_URL ?? 'http://localhost:4191/'
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-planos-40'
const RESULT_FILE = process.env.PLANOS_RESULT_FILE ?? 'e2e/RESULTADO-planos-40.md'
const VIEWPORTS = [
  { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false },
  { width: 1200, height: 780, deviceScaleFactor: 1, mobile: false },
]
const SETTLE_MS = 300
const READY_TIMEOUT_MS = 15000
const READY_POLL_MS = 200
const OVERFLOW_TOLERANCE_PX = 1
const SAMPLE_LABEL = 'dados de exemplo'
const LIST_WIDTH = 280
const BOTTOM_BAR_SPACE = 150
const STAGES_MAX_WIDTH = 260
const RAIL_PLAN = 'Plano'
const PROJECT = 'loja-online'
const NEW_PLAN = '+ Novo plano'
const LIST_SELECTOR = 'aside[aria-label="Planos"] button'

const GROUP_LABELS = ['POR FEATURE', 'POR BUG']
const LIST_ROWS = [
  { name: 'Cartão parcelado', meta: 'Ember · 3 lotes · 11 micro-tarefas', badge: 'executando', child: false },
  { name: 'PAY-13 · Parcelas e juros', meta: 'Léo · 1 lote · 4 micro-tarefas', badge: 'executando', child: true },
  { name: 'WEB-21 · Seletor de parcelas', meta: 'Vexa · rascunho do Vexa', badge: 'rascunho', child: true },
  { name: 'Pagamento via Pix', meta: 'Ember · 3 lotes · 12 micro-tarefas', badge: 'em revisão', child: false },
  { name: 'BUG-7 · Total arredondado errado', meta: 'Léo · 1 lote · 2 micro-tarefas', badge: 'concluído', child: false },
]
const STAGES = [
  ['✓', 'Brainstorm', 'feito'],
  ['✓', 'Especificação', 'feito'],
  ['✓', 'Plano', 'feito'],
  ['4', 'Execução em lotes', 'em andamento'],
  ['5', 'Verificação', ''],
  ['6', 'Entrega', ''],
]
const CARTAO_LOTS = [
  { name: 'Lote 1 · Base do cartão', meta: '4 de 4 micro-tarefas', note: 'você revisou às 10:42', badge: 'feito' },
  { name: 'Lote 2 · Parcelas no checkout', meta: '2 de 4 micro-tarefas', note: 'revisão no fim do lote', badge: 'em andamento' },
  { name: 'Lote 3 · Testes ponta a ponta', meta: '3 micro-tarefas', note: 'Sentry', badge: 'a fazer' },
]
const CARTAO_STEPS = [
  { icon: '✓', name: 'Escrever teste que falha: 12x com juros', tag: 'TDD', model: 'Haiku', who: 'Léo', badge: 'feito' },
  { icon: '✓', name: 'Implementar calcularParcelas()', tag: 'PAY-13', model: 'Sonnet', who: 'Léo', badge: 'feito' },
  { icon: '●', name: 'Seletor de parcelas com resumo', tag: 'WEB-21', model: 'Sonnet', who: 'Vexa', badge: 'em andamento' },
  { icon: '○', name: 'Mensagem para cartão recusado', tag: 'WEB-21', model: 'Haiku', who: 'Vexa', badge: 'a fazer' },
]
const CARTAO_CHECKS = ['npm test -- parcelas', 'npx playwright test checkout-cartao', 'npm run typecheck']
const CARTAO_SUBPLAN_TEXT = '↳ Sub-plano da task: PAY-13 · Parcelas e juros abrir'
const PAY13_STEPS = [
  { icon: '✓', name: 'Teste: 12x com 1,99% a.m.', tag: 'TDD', model: 'Haiku', who: 'Léo', badge: 'feito' },
  { icon: '✓', name: 'calcularParcelas() por bandeira', tag: 'src/pay', model: 'Sonnet', who: 'Léo', badge: 'feito' },
  { icon: '●', name: 'Arredondamento na última parcela', tag: 'RN-04', model: 'Haiku', who: 'Léo', badge: 'em andamento' },
  { icon: '○', name: 'Pedir revisão ao Sentry', tag: '', model: 'Sonnet', who: 'Léo', badge: 'a fazer' },
]
const PAY13_LOT = { name: 'Único lote', meta: '2 de 4 micro-tarefas', note: 'Léo', badge: 'em andamento' }
const PAY13_CHECK = 'npm test -- parcelas'
const PAY13_FILES = ['pay13/PLAN.md', 'pay13/progress.md', 'pay13/verification.md']
const CARTAO_FILES = ['PLAN.md', 'progress.md', 'verification.md']
const CARTAO_SUBTITLE = 'Plano de feature. Fica em arquivos no worktree, então o trabalho continua mesmo se a sessão cair.'
const PAY13_SUBTITLE = 'Sub-plano de uma task dentro de "Cartão parcelado". Fica em arquivos no worktree, então o trabalho continua mesmo se a sessão cair.'

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const results = []
const runtimeErrors = []
let send

function check(scenario, name, passed, detail = '') {
  results.push({ scenario, name, passed: Boolean(passed), detail })
}

async function connect() {
  const targets = await (await fetch(DEBUG_LIST_URL)).json()
  const target = targets.find((item) => item.type === 'page')
  if (!target) throw new Error(`nenhuma página no CDP ${DEBUG_LIST_URL}`)
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', () => reject(new Error('falha ao conectar no CDP')), { once: true })
  })
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    if (message.method === 'Runtime.exceptionThrown') {
      runtimeErrors.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text)
    }
    if (message.method === 'Runtime.consoleAPICalled' && message.params.type === 'error') {
      runtimeErrors.push(`console.error: ${message.params.args.map((arg) => arg.value ?? arg.description).join(' ')}`)
    }
  })
  return socket
}

function createClient(socket) {
  let nextId = 1
  const pending = new Map()
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    const waiter = pending.get(message.id)
    if (waiter === undefined) return
    pending.delete(message.id)
    if (message.error) waiter.reject(new Error(message.error.message))
    else waiter.resolve(message.result)
  })
  return (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId
      nextId += 1
      pending.set(id, { resolve, reject })
      socket.send(JSON.stringify({ id, method, params }))
    })
}

async function evaluate(expression) {
  const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
  return result.value
}

// Cada função de página é serializada e roda dentro do WebView: não pode usar constantes do Node.
const pageRun = (fn, ...args) => evaluate(`(${fn.toString()})(...${JSON.stringify(args)})`)

async function mouseClick(x, y) {
  const mouse = { x, y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await wait(SETTLE_MS)
}

function pageCenter(selector, text, index) {
  const matches = [...document.querySelectorAll(selector)].filter((item) => text === null || item.textContent.trim() === text || item.getAttribute('aria-label') === text)
  const element = matches[index]
  if (element === undefined) return null
  element.scrollIntoView({ block: 'center' })
  const box = element.getBoundingClientRect()
  return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
}

async function clickBy(selector, text = null, index = 0) {
  const center = await pageRun(pageCenter, selector, text, index)
  if (center === null) throw new Error(`elemento não encontrado: ${selector} "${text}"`)
  await mouseClick(center.x, center.y)
}

function pageReady() {
  return Boolean(document.querySelector('#app')?.__vue_app__) && document.querySelector('nav[aria-label="Workspace"]') !== null && document.querySelector('input[role="combobox"]') !== null
}

async function reloadApp() {
  await send('Page.navigate', { url: APP_URL })
  await wait(800)
  const deadline = Date.now() + READY_TIMEOUT_MS
  while (!(await pageRun(pageReady))) {
    if (Date.now() > deadline) throw new Error('app não ficou pronto')
    await wait(READY_POLL_MS)
  }
}

function pageOverflow() {
  const doc = document.documentElement
  const page = document.querySelector('h1')?.closest('section') ?? null
  return {
    docScrollWidth: doc.scrollWidth,
    innerWidth: window.innerWidth,
    pageScrollWidth: page?.scrollWidth ?? null,
    pageClientWidth: page?.clientWidth ?? null,
    pageFound: page !== null,
  }
}

function pageHeader() {
  const h1 = document.querySelector('h1')
  const header = h1?.closest('header')
  return {
    context: header?.querySelector('p')?.textContent.trim() ?? null,
    title: h1?.textContent.trim() ?? null,
    subtitle: h1?.nextElementSibling?.textContent.trim() ?? null,
    files: [...(header?.querySelectorAll('span.font-mono') ?? [])].map((item) => item.textContent.trim()),
    buttons: [...(header?.querySelectorAll('button') ?? [])].map((item) => ({ text: item.textContent.trim(), disabled: item.disabled, aria: item.getAttribute('aria-disabled') })),
  }
}

function pageList() {
  const aside = document.querySelector('aside[aria-label="Planos"]')
  if (!aside) return null
  const rows = [...aside.querySelectorAll('button')].map((button) => {
    const spans = [...button.querySelectorAll(':scope > span')]
    const text = spans.find((item) => item.className.includes('flex-col'))
    const lines = text ? [...text.querySelectorAll(':scope > span')].map((item) => item.textContent.trim()) : []
    return {
      name: lines[0] ?? null,
      meta: lines[1] ?? null,
      badge: button.lastElementChild?.textContent.trim() ?? null,
      child: spans.some((item) => item.className.includes('border-l')),
      pressed: button.getAttribute('aria-pressed'),
    }
  })
  return {
    width: Math.round(aside.getBoundingClientRect().width),
    groups: [...aside.querySelectorAll('p')].map((item) => item.textContent.trim()),
    title: aside.firstElementChild?.firstElementChild?.textContent.trim() ?? null,
    count: aside.firstElementChild?.lastElementChild?.textContent.trim() ?? null,
    rows,
  }
}

function pageDetail() {
  const stagesSection = document.querySelector('section[aria-label="Etapas"]')
  const stageBox = stagesSection?.getBoundingClientRect()
  const stages = [...(stagesSection?.querySelectorAll('li') ?? [])].map((item) => ({
    mark: item.firstElementChild.textContent.trim(),
    name: item.querySelector('b').textContent.trim(),
    sub: item.querySelector('b').nextElementSibling.textContent.trim(),
    current: item.className.includes('bg-surface-2'),
  }))
  const lotsRoot = stagesSection?.nextElementSibling
  const badgeOf = (element) => element.lastElementChild?.textContent.trim() ?? null
  const groups = [...(lotsRoot?.querySelectorAll(':scope > div') ?? [])].map((group) => {
    const [lot, ...rest] = [...group.children]
    const lotSpans = lot.querySelectorAll(':scope > span')
    const steps = rest.filter((item) => item.tagName !== 'BUTTON').map((step) => {
      const spans = [...step.querySelectorAll(':scope > span')]
      return { icon: spans[0].textContent.trim(), name: spans[1].textContent.trim(), tag: spans[2].textContent.trim(), model: spans[3].textContent.trim(), who: spans[4].textContent.trim(), badge: badgeOf(step) }
    })
    const sub = rest.find((item) => item.tagName === 'BUTTON')
    return {
      name: lot.querySelector('b').textContent.trim(),
      mark: lotSpans[0].textContent.trim(),
      meta: lotSpans[1].textContent.trim(),
      note: lotSpans[2].textContent.trim(),
      badge: badgeOf(lot),
      steps,
      sub: sub ? { text: [...sub.children].map((item) => item.textContent.trim()).join(' '), disabled: sub.disabled, aria: sub.getAttribute('aria-disabled') } : null,
    }
  })
  const criteria = lotsRoot?.querySelector(':scope > section') ?? null
  return {
    stagesWidth: stageBox ? Math.round(stageBox.width) : null,
    stagesVisible: stageBox ? stageBox.width > 0 && stageBox.height > 0 : false,
    stages,
    groups,
    criteriaTitle: criteria?.querySelector('b')?.textContent.trim() ?? null,
    criteriaCommands: criteria ? [...criteria.querySelectorAll(':scope > div > *')].map((item) => item.textContent.replace(/\s+/g, ' ').trim()) : [],
  }
}

function pageLayout() {
  const scroller = document.querySelector('h1').closest('section')
  scroller.scrollTop = scroller.scrollHeight
  const last = [...scroller.querySelectorAll('section')].pop()
  const result = {
    scrollable: scroller.scrollHeight > scroller.clientHeight,
    bottomGap: Math.round(scroller.getBoundingClientRect().bottom - last.getBoundingClientRect().bottom),
    paddingBottom: parseFloat(getComputedStyle(scroller).paddingBottom),
  }
  scroller.scrollTop = 0
  return result
}

function pageActions() {
  const root = document.querySelector('h1').closest('section')
  const text = root.textContent
  const forbidden = ['Aprovar e executar', 'Pedir ajuste', 'Ver ao vivo na conversa', 'Delegar um plano', 'Escopo', 'Quem escreve', 'Para qual item']
  return {
    enabledOutsideList: [...root.querySelectorAll('button')].filter((item) => !item.disabled && !item.closest('aside')).map((item) => item.textContent.trim()),
    forbiddenPresent: forbidden.filter((item) => text.includes(item)),
  }
}

async function checkNoHorizontalScroll(scenario) {
  const o = await pageRun(pageOverflow)
  check(scenario, 'sem rolagem horizontal (documento e coluna rolável da página)', o.pageFound && o.docScrollWidth <= o.innerWidth + OVERFLOW_TOLERANCE_PX && o.pageScrollWidth <= o.pageClientWidth + OVERFLOW_TOLERANCE_PX, o)
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
const hasCommands = (detail, commands) => same(detail.criteriaCommands.filter(Boolean).map((text) => commands.find((command) => text.includes(command))), commands)

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

function checkInitial(scenario, viewport, header, list, detail) {
  check(scenario, 'linha de contexto "loja-online · plano de feature · dados de exemplo" (marcador visível)', header.context === `${PROJECT} · plano de feature · ${SAMPLE_LABEL}`, header.context)
  check(scenario, 'título "Cartão parcelado" e subtítulo do plano de feature', header.title === 'Cartão parcelado' && header.subtitle === CARTAO_SUBTITLE, { title: header.title, subtitle: header.subtitle })
  check(scenario, 'arquivos PLAN.md, progress.md e verification.md no cabeçalho', same(header.files, CARTAO_FILES), header.files)
  check(scenario, '"+ Novo plano" visível, desabilitado e aria-disabled', header.buttons.length === 1 && header.buttons[0].text === NEW_PLAN && header.buttons[0].disabled && header.buttons[0].aria === 'true', header.buttons)
  check(scenario, `lista lateral de ${LIST_WIDTH}px, título "Planos do projeto" e contagem 5`, list?.width === LIST_WIDTH && list.title === 'Planos do projeto' && list.count === '5', { width: list?.width, title: list?.title, count: list?.count })
  check(scenario, 'grupos da lista: POR FEATURE e POR BUG', same(list?.groups, GROUP_LABELS), list?.groups)
  check(scenario, 'planos da lista com nome, meta, estado e sub-planos aninhados (ordem exata)', same(list?.rows.map(({ pressed, ...row }) => row), LIST_ROWS), list?.rows)
  check(scenario, 'só "Cartão parcelado" está selecionado (aria-pressed)', same(list?.rows.map((row) => row.pressed), ['true', 'false', 'false', 'false', 'false']), list?.rows.map((row) => row.pressed))
  check(scenario, 'seis estágios: três feitos, o 4 em andamento (destacado), 5 e 6 a fazer', same(detail.stages.map((s) => [s.mark, s.name, s.sub]), STAGES) && same(detail.stages.map((s) => s.current), [false, false, false, true, false, false]), detail.stages)
  check(scenario, 'três lotes com meta, nota e estado: feito, em andamento, a fazer', same(detail.groups.map(({ name, meta, note, badge }) => ({ name, meta, note, badge })), CARTAO_LOTS), detail.groups.map((g) => g.name))
  check(scenario, 'lote 1 concluído mostra ✓; lotes 2 e 3 sem ✓', same(detail.groups.map((g) => g.mark), ['✓', '', '']), detail.groups.map((g) => g.mark))
  check(scenario, 'só o lote 2 tem passos; são 4, com ícone, tag, modelo, quem e estado exatos', same(detail.groups.map((g) => g.steps.length), [0, 4, 0]) && same(detail.groups[1].steps, CARTAO_STEPS), detail.groups[1].steps)
  check(scenario, 'sub-plano "↳ Sub-plano da task: PAY-13 · Parcelas e juros abrir" desabilitado, só no lote 2', detail.groups[1].sub?.text === CARTAO_SUBPLAN_TEXT && detail.groups[1].sub.disabled && detail.groups[1].sub.aria === 'true' && detail.groups[0].sub === null && detail.groups[2].sub === null, detail.groups.map((g) => g.sub))
  check(scenario, 'critérios de verificação com os três comandos exatos, na ordem', detail.criteriaTitle === 'Critérios de verificação' && hasCommands(detail, CARTAO_CHECKS), { title: detail.criteriaTitle, commands: detail.criteriaCommands })
  check(scenario, `coluna de etapas visível em ${viewport.width} px e com no máximo ${STAGES_MAX_WIDTH}px`, detail.stagesVisible && detail.stagesWidth <= STAGES_MAX_WIDTH, { width: detail.stagesWidth })
}

async function scenarioPlans(viewport) {
  const scenario = `Planos ${viewport.width}x${viewport.height}`
  const tag = `${viewport.width}x${viewport.height}`
  await reloadApp()
  await clickBy('button[aria-label]', RAIL_PLAN)

  const header = await pageRun(pageHeader)
  const list = await pageRun(pageList)
  const initial = await pageRun(pageDetail)
  checkInitial(scenario, viewport, header, list, initial)
  await checkNoHorizontalScroll(scenario)
  const layout = await pageRun(pageLayout)
  check(scenario, `a página rola e o último bloco termina ${BOTTOM_BAR_SPACE}px acima da base (espaço da barra de ação)`, layout.scrollable && layout.paddingBottom === BOTTOM_BAR_SPACE && layout.bottomGap >= BOTTOM_BAR_SPACE - OVERFLOW_TOLERANCE_PX, layout)
  const actions = await pageRun(pageActions)
  check(scenario, 'nenhum botão habilitado fora da lista; sem "Aprovar e executar", "Pedir ajuste", "Ver ao vivo" nem painel de delegar', actions.enabledOutsideList.length === 0 && actions.forbiddenPresent.length === 0, actions)
  await screenshot(`plano-cartao-${tag}`)

  await clickBy('button', NEW_PLAN)
  await clickBy('section[aria-label="Etapas"] + div button')
  const afterDisabled = await pageRun(pageDetail)
  const headerAfterDisabled = await pageRun(pageHeader)
  check(scenario, 'clicar em "+ Novo plano" e em "abrir" (desabilitados) não muda a página', same(afterDisabled, initial) && same(headerAfterDisabled, header), headerAfterDisabled.title)

  await clickBy(LIST_SELECTOR, null, 1)
  const pay13Header = await pageRun(pageHeader)
  const pay13List = await pageRun(pageList)
  const pay13 = await pageRun(pageDetail)
  check(scenario, 'PAY-13: título, contexto "Cartão parcelado › PAY-13" e subtítulo de sub-plano', pay13Header.title === 'PAY-13 · Parcelas e juros' && pay13Header.context === `${PROJECT} · Cartão parcelado › PAY-13 · Parcelas e juros · ${SAMPLE_LABEL}` && pay13Header.subtitle === PAY13_SUBTITLE, pay13Header)
  check(scenario, 'PAY-13: arquivos do cabeçalho com prefixo pay13/', same(pay13Header.files, PAY13_FILES), pay13Header.files)
  check(scenario, 'PAY-13: aria-pressed só nele e a lista segue com os 5 planos', same(pay13List.rows.map((row) => row.pressed), ['false', 'true', 'false', 'false', 'false']), pay13List.rows.map((row) => row.pressed))
  check(scenario, 'PAY-13: um único lote "Único lote" com meta, nota, estado e os 4 passos exatos', pay13.groups.length === 1 && same({ name: pay13.groups[0].name, meta: pay13.groups[0].meta, note: pay13.groups[0].note, badge: pay13.groups[0].badge }, PAY13_LOT) && same(pay13.groups[0].steps, PAY13_STEPS), pay13.groups)
  check(scenario, 'PAY-13: sem sub-plano e sem lotes do Cartão (nenhum resíduo da seleção anterior)', pay13.groups[0].sub === null && !pay13.groups.some((group) => group.name.startsWith('Lote ')), pay13.groups.map((group) => group.name))
  check(scenario, 'PAY-13: critérios trocam para só "npm test -- parcelas"', hasCommands(pay13, [PAY13_CHECK]) && pay13.criteriaCommands.length === 1, pay13.criteriaCommands)
  check(scenario, 'PAY-13: estágio 4 de 6 em andamento', same(pay13.stages.map((s) => [s.mark, s.name, s.sub]), STAGES), pay13.stages)
  await checkNoHorizontalScroll(`${scenario} · PAY-13`)
  await screenshot(`plano-pay13-${tag}`)

  await clickBy(LIST_SELECTOR, null, 2)
  const web21Header = await pageRun(pageHeader)
  const web21 = await pageRun(pageDetail)
  check(scenario, 'WEB-21: estágio 3 em andamento e critério "npm test -- seletor" acompanham a seleção', web21Header.title === 'WEB-21 · Seletor de parcelas' && same(web21.stages.map((s) => s.current), [false, false, true, false, false, false]) && hasCommands(web21, ['npm test -- seletor']) && web21.criteriaCommands.length === 1, { title: web21Header.title, stages: web21.stages.map((s) => `${s.mark}:${s.sub}`), commands: web21.criteriaCommands })

  await clickBy(LIST_SELECTOR, null, 4)
  const bugHeader = await pageRun(pageHeader)
  const bug = await pageRun(pageDetail)
  check(scenario, 'BUG-7: contexto "plano de bug", estágio 6 em andamento e critério "npm test -- total"', bugHeader.title === 'BUG-7 · Total arredondado errado' && bugHeader.context === `${PROJECT} · plano de bug · ${SAMPLE_LABEL}` && same(bug.stages.map((s) => s.current), [false, false, false, false, false, true]) && hasCommands(bug, ['npm test -- total']), { context: bugHeader.context, stages: bug.stages.map((s) => s.mark), commands: bug.criteriaCommands })

  await clickBy(LIST_SELECTOR, null, 0)
  const backHeader = await pageRun(pageHeader)
  const back = await pageRun(pageDetail)
  check(scenario, 'voltar a "Cartão parcelado" restaura a visão inicial idêntica', same(backHeader, header) && same(back, initial), backHeader.title)
}

async function runScenario(scenario, fn) {
  try {
    await fn()
  } catch (error) {
    check(scenario, 'cenário roda até o fim', false, error.message)
  }
}

function report() {
  const failed = results.filter((item) => !item.passed)
  const lines = [
    '# RESULTADO · Etapa 40 · Página Planos',
    '',
    `Veredito: ${failed.length === 0 ? 'PASSOU' : 'FALHOU'} (${results.length - failed.length} de ${results.length} verificações)`,
    '',
    'Repetir (a partir de `desktop/`): `bash e2e/planos-rodar.sh`. Sobe o Vite de teste (mocks do Tauri) na 4191 e o Edge headless com CDP na 9347 e para só esses dois processos.',
    'Evidências: `e2e/evidencias-planos-40/` (capturas por viewport, `resultados.json`, `run.log`).',
    '',
    '| Resultado | Cenário | Verificação |',
    '|---|---|---|',
    ...results.map((item) => `| ${item.passed ? 'PASSOU' : 'FALHOU'} | ${item.scenario} | ${item.name} |`),
  ]
  if (failed.length > 0) {
    lines.push('', '## Falhas', '')
    for (const item of failed) lines.push(`- ${item.scenario} · ${item.name}: \`${JSON.stringify(item.detail).slice(0, 400)}\``)
  }
  writeFileSync(RESULT_FILE, `${lines.join('\n')}\n`)
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const socket = await connect()
  send = createClient(socket)
  try {
    await send('Runtime.enable')
    await send('Page.enable')
    for (const viewport of VIEWPORTS) {
      await send('Emulation.setDeviceMetricsOverride', viewport)
      await runScenario(`Planos ${viewport.width}x${viewport.height}`, () => scenarioPlans(viewport))
    }
    check('Console', 'nenhuma exceção nem console.error durante todo o roteiro', runtimeErrors.length === 0, runtimeErrors.slice(0, 5))
  } finally {
    await send('Emulation.clearDeviceMetricsOverride').catch(() => {})
    socket.close()
  }
  writeFileSync(join(OUT_DIR, 'resultados.json'), JSON.stringify({ checks: results, erros: runtimeErrors }, null, 2))
  report()
  for (const result of results) {
    console.log(`${result.passed ? 'PASSOU' : 'FALHOU'} | ${result.scenario} | ${result.name} | ${JSON.stringify(result.detail)}`)
  }
  const failed = results.filter((result) => !result.passed).length
  console.log(`RESUMO | ${results.length - failed} de ${results.length} PASSOU`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})

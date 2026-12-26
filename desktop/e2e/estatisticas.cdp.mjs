// E2E da página Estatísticas: gráficos, balões, filtros por esforço e tabelas com uso semeado no banco. Uso (via estatisticas-rodar.sh):
//   node e2e/estatisticas.cdp.mjs <pre|run|post|report> <fase>
// Fase única "graficos": o app cria o banco, o roteiro grava registros em usage_records e confere o que a página desenha em pt-BR e en-US.
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-estatisticas'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eestat'
const POLL_MS = 200
const WAIT_MS = 20000
const DAY_MS = 86_400_000
const FIBONACCI_LEVELS = 6
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
// Em modo composition o `$i18n` só expõe `locale`; a tradução sai do `$t` global.
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const ANALYTICS = STORE('usage-analytics')
const TOOLTIP_JS = `[...document.querySelectorAll('.pointer-events-none.absolute.z-20')]`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-estatisticas.md',
  title: 'Página Estatísticas · gráficos e tabelas',
  scriptName: 'estatisticas.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/estatisticas-rodar.sh',
})
const { check, resetDataDir, dbPath } = kit
const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, clickElement, send } = cdp

// Meio-dia local evita que o registro caia no dia vizinho quando o fuso da consulta é aplicado.
function localNoon(daysAgo) {
  const date = new Date()
  date.setHours(12, 0, 0, 0)
  return date.getTime() - daysAgo * DAY_MS
}

function localIsoDate(ms) {
  const date = new Date(ms)
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`
}

const shortLabel = (iso, locale) =>
  new Intl.DateTimeFormat(locale, { day: '2-digit', month: '2-digit', timeZone: 'UTC' }).format(new Date(`${iso}T12:00:00Z`))

// Dois provedores, dois agentes e dois cards em três dias; um registro sem preço para o aviso de "sem estimativa".
const RECORDS = [
  { daysAgo: 2, card: 'E-2', agent: 'vexa', provider: 'codex', model: 'gpt-5', input: 500, output: 200, cost: 0.1, duration: 20000 },
  { daysAgo: 1, card: 'E-1', agent: 'argo', provider: 'claude', model: 'claude-sonnet', input: 1500, output: 300, cost: 0.3, duration: 45000 },
  { daysAgo: 0, card: 'E-1', agent: 'argo', provider: 'claude', model: 'claude-sonnet', input: 1000, output: 500, cost: 0.5, duration: 60000 },
  { daysAgo: 0, card: 'E-2', agent: 'vexa', provider: 'codex', model: 'gpt-5', input: 2000, output: 800, cost: null, duration: 30000 },
]
const TOTAL_TOKENS = RECORDS.reduce((sum, row) => sum + row.input + row.output, 0)
const DAYS = [...new Set(RECORDS.map((row) => localIsoDate(localNoon(row.daysAgo))))].sort()

function seedUsage() {
  const db = new DatabaseSync(dbPath)
  try {
    const insert = db.prepare(
      `INSERT INTO usage_records (occurred_at, card_id, agent_id, provider_id, model, origin, input_tokens, output_tokens, cost_usd_estimated, duration_ms)
       VALUES (?, ?, ?, ?, ?, 'card', ?, ?, ?, ?)`,
    )
    for (const row of RECORDS) {
      insert.run(localNoon(row.daysAgo), row.card, row.agent, row.provider, row.model, row.input, row.output, row.cost, row.duration)
    }
  } finally {
    db.close()
  }
}

async function waitUntilTrue(read, description) {
  const deadline = Date.now() + WAIT_MS
  let last
  while (Date.now() < deadline) {
    last = await read()
    if (last) return last
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description} | último=${JSON.stringify(last)}`)
}

async function hover(elementJs) {
  const point = await evaluate(`(() => {
    const element = ${elementJs}
    if (!element) return null
    element.scrollIntoView({ block: 'center' })
    const box = element.getBoundingClientRect()
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
  })()`)
  if (point === null) throw new Error(`elemento não encontrado: ${elementJs}`)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
}

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

const chart = (labelKey) => `document.querySelector('[role="img"][aria-label="' + ${T_JS}('${labelKey}') + '"]')`
const stackedColumns = `[...${chart('usage.analytics.dailyStackedAria')}.children]`
const tooltipTexts = () => evaluate(`${TOOLTIP_JS}.map((element) => element.textContent.replace(/\\s+/g, ' ').trim())`)
const buttonByText = (text) => `[...document.querySelectorAll('button')].find((button) => button.textContent.trim() === ${JSON.stringify(text)})`
const translate = (key) => evaluate(`${T_JS}('${key}')`)

async function openStatistics() {
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await evaluate(`${STORE('navigation')}.goTo('estatisticas')`)
  await waitUntilTrue(() => evaluate(`Boolean(${ANALYTICS})`), 'página de estatísticas montada')
  await evaluate(`${ANALYTICS}.load()`)
  await waitUntilTrue(() => evaluate(`Boolean(${chart('usage.analytics.dailyStackedAria')})`), 'gráfico diário por provedor')
}

async function checkProviderChart() {
  const data = await evaluate(`JSON.parse(JSON.stringify(${ANALYTICS}.data.totals))`)
  check('backend agrega o uso semeado: total de tokens', data.totalTokens === TOTAL_TOKENS, data)
  const columns = await evaluate(`${stackedColumns}.map((day) => ({ label: day.querySelector('span').textContent.trim(), segments: day.querySelectorAll(':scope > div > div').length }))`)
  check('um dia por coluna, rotulado em pt-BR (dd/mm)', JSON.stringify(columns.map((day) => day.label)) === JSON.stringify(DAYS.map((iso) => shortLabel(iso, 'pt-BR'))), columns)
  check('segmentos por provedor: 1 + 1 + 2', JSON.stringify(columns.map((day) => day.segments)) === JSON.stringify([1, 1, 2]), columns)
  await hover(`${stackedColumns}.at(-1)`)
  const tips = await waitUntilTrue(async () => {
    const texts = await tooltipTexts()
    return texts.length > 0 ? texts : null
  }, 'balão do dia')
  check('balão do dia mostra a data e os dois provedores', tips[0].includes(DAYS.at(-1)) && /claude/i.test(tips[0]) && /codex/i.test(tips[0]), tips)
  await clickElement(buttonByText(await translate('usage.analytics.metricCost')))
  await hover(`${stackedColumns}.at(-1)`)
  const costTip = await waitUntilTrue(async () => (await tooltipTexts()).find((text) => text.includes('$')), 'balão em custo')
  check('métrica de custo troca os valores do balão para dólar', costTip.includes('$0.50'), costTip)
}

async function checkAgentPie() {
  const slices = await evaluate(`[...document.querySelectorAll('svg.-rotate-90 circle')].map((circle) => ({ stroke: circle.getAttribute('stroke'), computed: getComputedStyle(circle).stroke }))`)
  check('pizza com uma fatia por agente', slices.length === 2, slices)
  check('cores da pizza vêm dos tokens do tema e resolvem para uma cor', slices.every((slice) => slice.stroke.startsWith('var(--color-project-') && slice.computed && slice.computed !== 'none'), slices)
  const legend = await evaluate(`[...document.querySelectorAll('svg.-rotate-90')].map((svg) => [...svg.closest('section').querySelectorAll('li')].map((li) => li.textContent.replace(/\\s+/g, ' ').trim()))[0]`)
  const percents = legend.map((text) => Number(/([\d.]+)%$/.exec(text)?.[1] ?? 'NaN'))
  check('legenda soma 100% (48.5% + 51.5%)', Math.abs(percents.reduce((a, b) => a + b, 0) - 100) < 0.2 && percents.includes(48.5), legend)
}

async function checkLineChart() {
  const hitTargets = `[...${chart('usage.analytics.tokensLineAria')}.querySelectorAll('circle.cursor-pointer')]`
  check('linha do tempo com um ponto por dia', (await evaluate(`${hitTargets}.length`)) === DAYS.length)
  await hover(`${hitTargets}[0]`)
  const tip = await waitUntilTrue(async () => (await tooltipTexts()).find((text) => text.includes(DAYS[0])), 'balão da linha')
  check('balão da linha mostra a data do ponto', Boolean(tip), tip)
}

async function checkTasks() {
  const effortButtons = `[...${chart('usage.analytics.taskEffortChartAria')}.querySelectorAll('button')]`
  check('gráfico de esforço com os seis níveis de Fibonacci', (await evaluate(`${effortButtons}.length`)) === FIBONACCI_LEVELS)
  const taskRows = () => evaluate(`document.querySelectorAll('section:has([aria-label="' + ${T_JS}('usage.analytics.taskEffortChartAria') + '"]) tbody tr').length`)
  check('tabela de tarefas com os dois cards', (await taskRows()) === 2, await taskRows())
  const usedBucket = await evaluate(`${effortButtons}.findIndex((button) => !button.textContent.includes('—'))`)
  await clickElement(`${effortButtons}[${usedBucket}]`)
  const filtered = await taskRows()
  check('clicar num nível filtra a tabela por esforço', filtered >= 1 && filtered <= 2 && Boolean(await evaluate(buttonByText(await evaluate(`${T_JS}('usage.analytics.clearEffortFilter', { level: ${effortButtons}[${usedBucket}].querySelector('.font-mono').textContent.replace('Fib ', '') })`)))), filtered)
  await clickElement(buttonByText(await translate('usage.analytics.modeByTask')))
  const bars = await waitUntilTrue(() => evaluate(`${chart('usage.analytics.taskBarsAria')}?.children.length ?? 0`), 'barras por tarefa')
  check('modo por tarefa desenha uma barra por card', bars === 2, bars)
}

async function checkDetailTables() {
  await clickElement(buttonByText(await translate('usage.analytics.showDetails')))
  const titles = [await translate('usage.analytics.byAgentTitle'), await translate('usage.analytics.byModelTitle'), await translate('usage.analytics.dailyTableTitle')]
  const tables = await waitUntilTrue(() => evaluate(`${JSON.stringify(titles)}.map((title) => [...document.querySelectorAll('h2')].find((h2) => h2.textContent.trim() === title)?.closest('section')?.querySelectorAll('tbody tr').length ?? 0)`).then((rows) => (rows.every((count) => count > 0) ? rows : null)), 'tabelas detalhadas')
  check('tabelas por agente, modelo e dia: 2, 2 e 3 linhas', JSON.stringify(tables) === JSON.stringify([2, 2, 3]), tables)
}

async function checkEnglishLabels() {
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await waitUntilTrue(() => evaluate(`${I18N_JS}.locale === 'en-US'`), 'troca de idioma')
  await sleep(POLL_MS)
  const labels = await evaluate(`${stackedColumns}.map((day) => day.querySelector('span').textContent.trim())`)
  check('em en-US as datas curtas seguem mm/dd', JSON.stringify(labels) === JSON.stringify(DAYS.map((iso) => shortLabel(iso, 'en-US'))), labels)
  await screenshot('estatisticas-en-us')
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
}

const RUN = {
  async graficos() {
    seedUsage()
    await openStatistics()
    await checkProviderChart()
    await checkAgentPie()
    await checkLineChart()
    await checkTasks()
    await checkDetailTables()
    await screenshot('estatisticas-pt-br')
    await checkEnglishLabels()
  },
}

async function runPhase() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()

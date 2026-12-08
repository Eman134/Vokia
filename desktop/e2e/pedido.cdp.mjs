// E2E de interações de pedido (roteamento por nome/menção e delegação) com os cinco agentes, no app Tauri real com o CLI falso.
// Uso: bash e2e/time-dinamico-app.sh start && node e2e/time-dinamico-preparar.mjs && node e2e/pedido.cdp.mjs [saida]
// O CLI falso responde por script; respostas de modelo real (apresentação, delegação espontânea) não são exercitadas aqui.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createComposer, STORE } from './composer-comum.mjs'

const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-pedido'
const SETTLE_MS = 400
const DEFAULT_RECIPIENT = 'ember'
const CONVERSATIONS_PAGE = 'conversas'
const DELEGATION_LINE = /^\s*@(Ember|Vexa|Kairo|Sentry|Oracle)\s*:/im

const cdp = createCdp({ port: 9222, appUrlPrefix: 'http://localhost:1420' })
const composer = createComposer(cdp)
const { evaluate } = cdp
const results = []

function check(scenario, name, passed, detail = '') {
  results.push({ scenario, name, passed: Boolean(passed), detail })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${scenario} | ${name}${passed ? '' : ` | ${JSON.stringify(detail)}`}`)
}
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)

async function scenario(id, body) {
  console.log(`# ${id}`)
  try {
    await body()
  } catch (error) {
    check(id, `execução do cenário ${id}`, false, error.message)
  }
}

function expectRouted(id, typed, sent, to, name) {
  const caption = to === DEFAULT_RECIPIENT ? null : `Para ${name}`
  check(id, `"${typed}" vai a ${to} com o texto inteiro`, sent.request?.to === to && sent.request?.text === typed, sent.request)
  check(id, `"${typed}": legenda ${caption === null ? 'ausente (destinatário padrão)' : `"${caption}"`}`, sent.caption === caption, sent.caption)
  check(id, `"${typed}": ${to} responde ao usuário`, same(sent.arrows, [`user>${to}`, `${to}>user`]), sent.arrows)
}

async function routingCases(id, cases) {
  for (const [typed, to, name] of cases) expectRouted(id, typed, await composer.sendText(typed), to, name)
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  await cdp.connect()
  await cdp.waitForAppMount()
  await composer.installRequestLog()
  await evaluate(`${STORE('navigation')}.goTo('${CONVERSATIONS_PAGE}')`)
  await sleep(SETTLE_MS)

  await scenario('1', () => routingCases('1', [['Oi', 'ember', 'Ember']]))
  await scenario('2', () => routingCases('2', [['@vexa Oi', 'vexa', 'Vexa'], ['@VEXA oi', 'vexa', 'Vexa']]))
  await scenario('3', () => routingCases('3', [['Oi Vexa', 'vexa', 'Vexa'], ['oi vexa', 'vexa', 'Vexa']]))
  await scenario('4', () => routingCases('4', [['@ember oi', 'ember', 'Ember'], ['@Ember oi', 'ember', 'Ember']]))
  await scenario('5', () => routingCases('5', [['@kairo faça X', 'kairo', 'Kairo'], ['Oi Sentry', 'sentry', 'Sentry'], ['oi sentry', 'sentry', 'Sentry'], ['@SENTRY revise', 'sentry', 'Sentry'], ['@oracle pesquise', 'oracle', 'Oracle'], ['oi oracle', 'oracle', 'Oracle']]))
  await scenario('6', async () => {
    await routingCases('6', [['oi Sentryal', 'ember', 'Ember'], ['oi Oraclex', 'ember', 'Ember']])
  })
  await scenario('7', () => routingCases('7', [['Peça a @ember pra falar com Vexa', 'ember', 'Ember'], ['Vexa, fale com a Kairo', 'vexa', 'Vexa']]))
  await scenario('8', async () => {
    await composer.resetFeed()
    await evaluate(`${STORE('team')}.send('peça ao oracle: diga oi', 'ember')`)
    await sleep(SETTLE_MS * 3)
    await composer.waitIdle()
    await sleep(SETTLE_MS)
    const arrows = await composer.feedArrows()
    const texts = await composer.feedTexts()
    check('8', 'delegação Ember→Oracle: user>ember, ember>oracle, oracle>ember, ember>user', same(arrows, ['user>ember', 'ember>oracle', 'oracle>ember', 'ember>user']), arrows)
    check('8', 'linha "@Nome:" nunca aparece em texto visível de agente', !texts.some((text) => DELEGATION_LINE.test(text)), texts)
  })
  check('fim', 'nenhum erro não tratado durante o roteiro', (await composer.errors()).length === 0, await composer.errors())
  cdp.close()
  writeFileSync(join(OUT_DIR, 'resultados.json'), JSON.stringify(results, null, 2))
  const failed = results.filter((result) => !result.passed)
  console.log(`RESUMO | ${results.length - failed.length} de ${results.length} PASSOU`)
  process.exitCode = failed.length === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})

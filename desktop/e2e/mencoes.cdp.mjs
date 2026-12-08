// E2E de menções inline na barra de ação (cinco agentes), no app Tauri real com o CLI falso.
// Uso: bash e2e/time-dinamico-app.sh start && node e2e/time-dinamico-preparar.mjs && node e2e/mencoes.cdp.mjs [saida]
// Cenário 9 cobre o destaque da menção ao editar o nome (maiúscula e acento).
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createComposer, STORE } from './composer-comum.mjs'
import { TEAM_NAMES } from './time-fixture.mjs'

const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-mencoes'
const SETTLE_MS = 400
const CARD_VEXA_EL = `[...document.querySelectorAll('aside button')].find((button) => button.textContent.includes('Vexa'))`
const CONVERSATIONS_PAGE = 'conversas'

const cdp = createCdp({ port: 9222, appUrlPrefix: 'http://localhost:1420' })
const composer = createComposer(cdp)
const { evaluate, clickElement } = cdp
const results = []

function check(scenario, name, passed, detail = '') {
  results.push({ scenario, name, passed: Boolean(passed), detail })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${scenario} | ${name}${passed ? '' : ` | ${JSON.stringify(detail)}`}`)
}
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)

async function scenario(id, title, body) {
  console.log(`# ${id} ${title}`)
  try {
    await body()
  } catch (error) {
    check(id, `execução do cenário ${id}`, false, error.message)
  }
}

async function typeFresh(text) {
  await composer.focus()
  await composer.clear()
  await composer.type(text)
}

async function menuScenario() {
  await typeFresh('@')
  check('1', '@ no início abre a lista com os cinco agentes na ordem', same(await composer.menuNames(), TEAM_NAMES), await composer.menuNames())
  check('1', 'primeiro agente vem destacado', (await composer.selectedName()) === 'Ember', await composer.selectedName())
  await composer.press('ArrowDown')
  check('1', 'seta para baixo destaca Vexa', (await composer.selectedName()) === 'Vexa', await composer.selectedName())
  await composer.press('ArrowUp')
  check('1', 'seta para cima volta a Ember', (await composer.selectedName()) === 'Ember', await composer.selectedName())
  await composer.press('Escape')
  const closed = await composer.field()
  check('1', 'Esc fecha a lista e mantém o "@"', closed.expanded === 'false' && closed.value === '@', closed)
  for (const [typed, expected] of [['@d', ['Vexa']], ['@DA', ['Vexa']], ['@t', ['Sentry']], ['@sentry', ['Sentry']], ['@té', ['Sentry']], ['@n', ['Kairo']], ['@r', ['Oracle']], ['@i', ['Ember']]]) {
    await typeFresh(typed)
    check('1', `filtro "${typed}" mostra ${expected.join(',')}`, same(await composer.menuNames(), expected), await composer.menuNames())
  }
  await typeFresh('@x')
  check('1', '"@x" mostra "Nenhum agente"', await composer.noAgentMenu())
  await composer.clear()
}

async function enterScenario() {
  const before = (await composer.sentRequests()).length
  await typeFresh('@x')
  await composer.press('Enter')
  check('2', 'Enter com "@x" (sem agente) não envia e mantém o texto', (await composer.sentRequests()).length === before && (await composer.field()).value === '@x', await composer.field())
  await typeFresh('@d')
  await composer.press('Enter')
  const field = await composer.field()
  check('2', 'Enter com "@d" escolhe Vexa: texto "@Vexa ", destaque e nada enviado', field.value === '@Vexa ' && same(await composer.highlighted(), ['@Vexa']) && (await composer.sentRequests()).length === before, { field, highlighted: await composer.highlighted() })
  await composer.clear()
}

async function midTextScenario() {
  await typeFresh('oi @d')
  check('3', '"@" depois de espaço, no meio do texto, abre a lista com Vexa', same(await composer.menuNames(), ['Vexa']), await composer.menuNames())
  await composer.press('Enter')
  const field = await composer.field()
  check('3', 'escolher troca só o trecho "@d": texto "oi @Vexa "', field.value === 'oi @Vexa ', field)
  await composer.clear()
}

async function sendScenarios() {
  await typeFresh('@d')
  await composer.press('Enter')
  await composer.type('Oi')
  await composer.press('Enter')
  await composer.waitReply('vexa')
  await composer.waitIdle()
  const request = (await composer.sentRequests()).at(-1)
  check('4', 'menção escolhida no menu envia ao Vexa com o texto "@Vexa Oi"', request?.to === 'vexa' && request?.text === '@Vexa Oi', request)
  check('4', 'bolha do usuário mostra "Para Vexa"', (await composer.lastCaption()) === 'Para Vexa', await composer.lastCaption())
  check('4', 'o campo esvazia depois do envio', (await composer.field()).value === '', await composer.field())

  const plain = await composer.sendText('Oi sem menção')
  check('5', 'sem menção o pedido vai à Ember (to=ember) e sem legenda "Para"', plain.request?.to === 'ember' && plain.request?.text === 'Oi sem menção' && plain.caption === null, { request: plain.request, caption: plain.caption })
  check('5', 'feed: user>ember e ember>user', same(plain.arrows, ['user>ember', 'ember>user']), plain.arrows)

  for (const [typed, to, name] of [['@kairo faça X', 'kairo', 'Kairo'], ['@sentry revise Y', 'sentry', 'Sentry'], ['@Sentry revise Z', 'sentry', 'Sentry'], ['@oracle pesquise W', 'oracle', 'Oracle']]) {
    const sent = await composer.sendText(typed)
    check('6', `"${typed}" digitado à mão entrega a ${to} e a legenda é "Para ${name}"`, sent.request?.to === to && sent.request?.text === typed && sent.caption === `Para ${name}`, { request: sent.request, caption: sent.caption })
    check('6', `"${typed}": ${to} responde ao usuário`, same(sent.arrows, [`user>${to}`, `${to}>user`]), sent.arrows)
  }
}

async function pickSentryScenario() {
  await typeFresh('@t')
  await composer.press('Enter')
  check('7', 'escolher Sentry no menu insere "@Sentry " com destaque', (await composer.field()).value === '@Sentry ' && same(await composer.highlighted(), ['@Sentry']), { field: await composer.field(), highlighted: await composer.highlighted() })
  await composer.type('revise')
  await composer.press('Enter')
  await composer.waitReply('sentry')
  await composer.waitIdle()
  const request = (await composer.sentRequests()).at(-1)
  check('7', 'pedido vai ao Sentry com texto "@Sentry revise"', request?.to === 'sentry' && request?.text === '@Sentry revise', request)
}

async function cardScenario() {
  await composer.clear()
  await clickElement(CARD_VEXA_EL)
  await sleep(SETTLE_MS)
  const field = await composer.field()
  check('8', 'clicar no cartão do Vexa insere "@Vexa " e destaca', field.value === '@Vexa ' && same(await composer.highlighted(), ['@Vexa']), { field, highlighted: await composer.highlighted() })
  await composer.clear()
}

async function accentHighlightScenario() {
  await typeFresh('@d')
  await composer.press('Enter')
  await composer.replaceRange(1, 2, 'd')
  check('9', 'Vexa confirmado e editado para "@vexa ": destaque continua (casa sem diferenciar maiúscula)', same(await composer.highlighted(), ['@vexa']), { value: (await composer.field()).value, highlighted: await composer.highlighted() })
  await typeFresh('@t')
  await composer.press('Enter')
  await composer.replaceRange(2, 3, 'e')
  const field = await composer.field()
  check('9', 'Sentry confirmado e editado para "@Sentry ": destaque continua (nomes casam sem acento, como no envio e no menu)', field.value === '@Sentry ' && same(await composer.highlighted(), ['@Sentry']), { value: field.value, highlighted: await composer.highlighted() })
  await composer.clear()
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  await cdp.connect()
  await cdp.waitForAppMount()
  await composer.installRequestLog()
  await evaluate(`${STORE('navigation')}.goTo('${CONVERSATIONS_PAGE}')`)
  await sleep(SETTLE_MS)
  await scenario('1', 'menu do @: abrir, setas, Esc, filtros e "Nenhum agente"', menuScenario)
  await scenario('2', 'Enter com a lista aberta escolhe e não envia', enterScenario)
  await scenario('3', '@ no meio do texto abre a lista', midTextScenario)
  await scenario('4-6', 'envio com menção escolhida, sem menção e digitada à mão', sendScenarios)
  await scenario('7', 'escolher Sentry (nome com acento) e enviar', pickSentryScenario)
  await scenario('8', 'clique no cartão do agente', cardScenario)
  await scenario('9', 'destaque da menção ao editar o nome (maiúscula e acento)', accentHighlightScenario)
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

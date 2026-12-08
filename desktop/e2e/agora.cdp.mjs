// E2E da Etapa 19 (aba "Acontecendo agora"). Uso: bash e2e/painel-rodar.sh agora [sem-acao]
// Os pedidos vão ao backend real com o CLI falso; o efeito é lido na fila e no feed do app e no log do CLI falso, sem trocar
// o invoke (somente leitura). Com E2E_SEM_ACAO=1 o clique em Retomar não acontece e as verificações de efeito precisam falhar.
import { writeFileSync } from 'node:fs'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const CDP_PORT = process.env.AGORA_CDP_PORT
const APP_URL_PREFIX = process.env.AGORA_APP_URL
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const NO_ACTION = process.env.E2E_SEM_ACAO === '1'
const RESULT_PATH = NO_ACTION ? 'e2e/RESULTADO-agora-sem-acao.md' : 'e2e/RESULTADO-agora.md'
const SETTLE_MS = 400
const PAUSED_IDLE_MS = 1500
const FAKE_DELAY_MS = 1500
const SEND_TIMEOUT_MS = 20000
const FIRST_REQUEST = 'primeiro pedido'
const SECOND_REQUEST = 'segundo pedido'
const PANEL_BUTTON = (label) => `[...document.querySelectorAll('[data-testid="decision-panel"] button')].find((b) => b.textContent.trim().startsWith(${JSON.stringify(label)}))`
const PANEL_TEXT = `document.querySelector('[data-testid="decision-panel"]')?.innerText ?? ''`

const NOW_ROW_IDS = `[...document.querySelectorAll('[data-testid^="now-row-"]')].map((row) => row.dataset.testid).sort()`
const NOW_EMPTY_VISIBLE = `Boolean(document.querySelector('[data-testid="now-empty"]'))`
const sameList = (left, right) => JSON.stringify(left) === JSON.stringify([...right].sort())

const rows = []
const check = (name, ok, detail = '') => {
  rows.push({ name, ok, detail })
  console.log(`${ok ? 'PASSOU' : 'FALHOU'} · ${name}${detail ? ` · ${detail}` : ''}`)
}

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, clickElement } = cdp
const fake = fakeCli(FAKE_DIR)

const queueTexts = () => evaluate(`${STORE('team')}.queue.map((request) => request.text)`)
const vexaReplies = () => evaluate(`${STORE('team')}.feed.filter((e) => e.type === 'message' && e.from === 'vexa' && e.to === 'user').map((e) => e.text)`)
const pauseButtonText = () => evaluate(`document.querySelector('[data-testid="agent-now-pause"]')?.innerText.trim() ?? null`)

await cdp.connect()
await cdp.waitForAppMount()
await selectBaseProject(evaluate)

fake.reset({ delayMs: FAKE_DELAY_MS })
await evaluate(`(() => {
  const team = ${STORE('team')}
  team.feed = []
  team.queue = []
  team.states.vexa = 'idle'
  team.states.ember = 'idle'
  ${STORE('agentControl')}.paused.clear()
})()`)

await evaluate(`${STORE('decisions')}.setOpen(true)`)
await clickElement(`${PANEL_BUTTON('Acontecendo agora')}`)
await sleep(SETTLE_MS)
const todos = await evaluate(PANEL_TEXT)
check('subaba Todos lista Ember e Vexa', todos.includes('Ember') && todos.includes('Vexa'))
check('sem agente trabalhando: Todos mostra "now-empty" e nenhuma linha now-row-*', (await evaluate(NOW_EMPTY_VISIBLE)) === true && (await evaluate(NOW_ROW_IDS)).length === 0, await evaluate(NOW_ROW_IDS))

await evaluate(`${STORE('team')}.states.vexa = 'thinking'`)
await sleep(SETTLE_MS)
check('aba mostra o número de agentes não ociosos', (await evaluate(`${PANEL_BUTTON('Acontecendo agora')}.innerText`)).includes('1'))
check('com só o Vexa trabalhando: Todos tem a linha now-row-vexa, não tem now-row-ember e some o "now-empty"', sameList(await evaluate(NOW_ROW_IDS), ['now-row-vexa']) && (await evaluate(NOW_EMPTY_VISIBLE)) === false, await evaluate(NOW_ROW_IDS))
await evaluate(`${STORE('team')}.states.ember = 'thinking'`)
await sleep(SETTLE_MS)
check('com Ember e Vexa trabalhando: Todos tem as duas linhas', sameList(await evaluate(NOW_ROW_IDS), ['now-row-vexa', 'now-row-ember']), await evaluate(NOW_ROW_IDS))
await evaluate(`${STORE('team')}.states.ember = 'idle'`)
await sleep(SETTLE_MS)
check('a Ember volta a ocioso: a linha dela sai e a do Vexa fica', sameList(await evaluate(NOW_ROW_IDS), ['now-row-vexa']), await evaluate(NOW_ROW_IDS))

await clickElement(`document.querySelector('[data-testid="now-subtab-vexa"]')`)
await sleep(SETTLE_MS)
await clickElement(`document.querySelector('[data-testid="agent-now-pause"]')`)
await sleep(SETTLE_MS)
check('Pausar muda o estado para pausado, o passo e o botão', (await evaluate(`document.querySelector('[data-testid="agent-now-status"]').innerText`)) === 'pausado'
  && (await evaluate(`document.querySelector('[data-testid="agent-now-step"]').innerText`)) === 'pausado por você'
  && (await pauseButtonText()) === 'Retomar')

await clickElement(`document.querySelector('[data-testid="now-subtab-ember"]')`)
await clickElement(`document.querySelector('[data-testid="now-subtab-vexa"]')`)
check('pausado sobrevive à troca de subaba', (await evaluate(`document.querySelector('[data-testid="agent-now-status"]').innerText`)) === 'pausado')

await evaluate(`(async () => { const team = ${STORE('team')}; await team.send(${JSON.stringify(FIRST_REQUEST)}, 'vexa'); await team.send(${JSON.stringify(SECOND_REQUEST)}, 'vexa') })()`)
await sleep(SETTLE_MS)
const queued = await evaluate(`[...document.querySelectorAll('[data-testid="agent-now-queued"]')].map((li) => li.innerText.replace(/\\s+/g, ' '))`)
check('fila do Vexa mostra posição, texto e "você"', queued.length === 2 && queued[0].includes('1') && queued[0].includes(FIRST_REQUEST) && queued[0].includes('você'), JSON.stringify(queued))
await sleep(PAUSED_IDLE_MS)
check('pedido a agente pausado não vai ao backend: fica na fila e o CLI não recebe chamada', fake.agentCalls().length === 0 && JSON.stringify(await queueTexts()) === JSON.stringify([FIRST_REQUEST, SECOND_REQUEST]), `chamadas=${fake.agentCalls().length} fila=${JSON.stringify(await queueTexts())}`)

if (!NO_ACTION) await clickElement(`document.querySelector('[data-testid="agent-now-pause"]')`)
await sleep(SETTLE_MS)
const afterResume = { queue: await queueTexts(), button: await pauseButtonText() }
check('Retomar volta o botão a Pausar', afterResume.button === 'Pausar', String(afterResume.button))
const firstSent = await waitUntil(() => fake.agentCalls().length >= 1 || null, SEND_TIMEOUT_MS)
check('Retomar envia o primeiro da fila: ele sai da fila, o segundo espera e o CLI recebe o primeiro', firstSent !== null && JSON.stringify(afterResume.queue) === JSON.stringify([SECOND_REQUEST]) && fake.agentCalls()[0].message.includes(FIRST_REQUEST), JSON.stringify({ afterResume, chamadas: fake.agentCalls().length }))

const drained = await waitUntil(async () => ((await queueTexts()).length === 0 && fake.agentCalls().length >= 2 ? true : null), SEND_TIMEOUT_MS)
await waitUntil(async () => ((await vexaReplies()).length >= 2 ? true : null), SEND_TIMEOUT_MS)
const calls = fake.agentCalls()
const replies = await vexaReplies()
check('o segundo sai depois do primeiro, a fila esvazia e cada resposta aparece uma vez no feed', drained === true && calls.length === 2 && calls[1].message.includes(SECOND_REQUEST) && replies.filter((text) => text.includes(FIRST_REQUEST)).length === 1 && replies.filter((text) => text.includes(SECOND_REQUEST)).length === 1, JSON.stringify({ chamadas: calls.length, respostas: replies }))

await evaluate(`${STORE('team')}.states.vexa = 'idle'`)
await clickElement(`document.querySelector('[data-testid="now-subtab-todos"]')`)
await sleep(SETTLE_MS)
check('todos ociosos de novo: Todos volta a "now-empty" sem linhas', (await evaluate(NOW_EMPTY_VISIBLE)) === true && (await evaluate(NOW_ROW_IDS)).length === 0, await evaluate(NOW_ROW_IDS))
await clickElement(`document.querySelector('[data-testid="now-subtab-vexa"]')`)
await sleep(SETTLE_MS)
await clickElement(`${PANEL_BUTTON('Abrir conversa')}`)
await sleep(SETTLE_MS)
const closed = await evaluate(`Boolean(document.querySelector('[data-testid="decision-panel"]'))`)
const draft = await evaluate(`document.querySelector('form input[role="combobox"]').value`)
check('Abrir conversa fecha o painel e põe @Vexa no campo', closed === false && draft.includes('@Vexa'), draft)

const lines = rows.map((row) => `| ${row.ok ? 'PASSOU' : 'FALHOU'} | ${row.name} | ${row.detail.replaceAll('|', '/')} |`)
writeFileSync(RESULT_PATH, ['# RESULTADO · Etapa 19 · Acontecendo agora', '', '| Estado | Critério | Detalhe |', '|---|---|---|', ...lines, ''].join('\n'))
cdp.close()
process.exit(rows.every((row) => row.ok) ? 0 : 1)

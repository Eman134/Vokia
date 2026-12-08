// E2E da Etapa 17 (painel de decisões). Uso: bash e2e/painel-rodar.sh decisoes [sem-acao]
// O cartão nasce do fluxo real (pedido -> CLI falso -> #decisao -> backend -> evento). Os efeitos são lidos no log do CLI
// falso e no feed do app, sem trocar o invoke (que é somente leitura). Com E2E_SEM_ACAO=1 o clique que envia não acontece
// e as verificações de efeito precisam falhar.
import { writeFileSync } from 'node:fs'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const CDP_PORT = process.env.DECISOES_CDP_PORT
const APP_URL_PREFIX = process.env.DECISOES_APP_URL
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const NO_ACTION = process.env.E2E_SEM_ACAO === '1'
const RESULT_PATH = NO_ACTION ? 'e2e/RESULTADO-decisoes-sem-acao.md' : 'e2e/RESULTADO-decisoes.md'
const UNDO_WINDOW_MS = 8000
const MARGIN_MS = 1500
const UNDO_TOLERANCE_MS = 500
const SEND_TIMEOUT_MS = UNDO_WINDOW_MS + 6000
const UI_TIMEOUT_MS = 5000
const UNKNOWN_DECISION_MESSAGE = 'Esta decisão não existe mais.'
const UNKNOWN_DECISION_ID = 987654
const DECISION_TITLE = 'Adotar qrcode'
const DECISION_REPLY = `Preciso de você.\n#decisao aprovacao|${DECISION_TITLE}|usar a biblioteca qrcode|`
const FOLLOW_UP_REPLY = 'Seguimos com qrcode.'
const BUTTON = (label) => `[...document.querySelectorAll('[data-testid="decision-panel"] button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`
const PANEL_OPEN = `Boolean(document.querySelector('[data-testid="decision-panel"]'))`

const rows = []
const check = (name, ok, detail = '') => {
  rows.push({ name, ok, detail })
  console.log(`${ok ? 'PASSOU' : 'FALHOU'} · ${name}${detail ? ` · ${detail}` : ''}`)
}

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke, send, clickElement } = cdp
const fake = fakeCli(FAKE_DIR)

const decisionEvent = (id, kind, title, options = []) => ({ type: 'decision', id, agent: 'vexa', kind, title, detail: 'detalhe', options })
const feedDecision = (event) => evaluate(`${STORE('decisions')}.apply(${JSON.stringify(event)})`)
const pendingCount = () => evaluate(`${STORE('decisions')}.pendingCount`)
const repliesInFeed = () => evaluate(`${STORE('team')}.feed.filter((e) => e.type === 'message' && e.from === 'vexa' && e.to === 'user' && e.text === ${JSON.stringify(FOLLOW_UP_REPLY)}).length`)
const keyJ = (type) => send('Input.dispatchKeyEvent', { type, key: 'j', code: 'KeyJ', modifiers: 2, windowsVirtualKeyCode: 74 })
const panelOpen = () => evaluate(PANEL_OPEN)
// Passar o mouse sobre a barra muda o layout (o botão se desloca): por isso hover primeiro, esperar assentar e só então clicar.
const HOVER_SETTLE_MS = 400
const hoverPill = async () => {
  const center = `(() => { const el = document.querySelector('form:has(input[role="combobox"])'); if (!el) return null; const box = el.getBoundingClientRect(); return { x: box.left + box.width / 2, y: box.top + box.height / 2 } })()`
  const point = await waitUntil(() => evaluate(center), UI_TIMEOUT_MS)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
  await sleep(HOVER_SETTLE_MS)
}
const click = async (selectorJs) => {
  const center = `(() => { const el = ${selectorJs}; if (!el) return null; const box = el.getBoundingClientRect(); return { x: box.left + box.width / 2, y: box.top + box.height / 2 } })()`
  const point = await waitUntil(() => evaluate(center), UI_TIMEOUT_MS)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
  await sleep(HOVER_SETTLE_MS)
  await clickElement(selectorJs)
}

await cdp.connect()
await cdp.waitForAppMount()
await selectBaseProject(evaluate)

fake.reset({ script: [DECISION_REPLY, FOLLOW_UP_REPLY] })
await waitUntil(() => evaluate(`Boolean(${STORE('decisions')})`), UI_TIMEOUT_MS * 3)
await evaluate(`(() => { const team = ${STORE('team')}; team.feed = []; team.queue = []; const decisions = ${STORE('decisions')}; decisions.stop(); decisions.pending = []; decisions.resolved = []; decisions.setOpen(false) })()`)

// O botão Decisões só existe com a barra expandida (showDecisionsButton, ActionBar.vue:177): o mouse sobre a pílula expande antes do clique.
await hoverPill()
await click(`document.querySelector('[data-testid="decisions-button"]')`)
check('clique em Decisões abre o painel', (await waitUntil(panelOpen, UI_TIMEOUT_MS)) === true, `store.open=${await evaluate(`${STORE('decisions')}.open`)}`)
check('balão some com o painel aberto', (await evaluate(`${STORE('balloons')}.panelOpen`)) === true)
check('sem pendentes mostra o vazio', (await waitUntil(() => evaluate(`document.body.innerText.includes('Nada esperando você')`), UI_TIMEOUT_MS)) === true)

await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
check('Esc fecha o painel', (await waitUntil(async () => !(await panelOpen()), UI_TIMEOUT_MS)) === true)
await keyJ('keyDown')
await keyJ('keyUp')
check('Ctrl+J abre o painel', (await waitUntil(panelOpen, UI_TIMEOUT_MS)) === true)

await evaluate(`${STORE('team')}.send('preciso de uma decisão', 'vexa')`)
const decisionId = await waitUntil(() => evaluate(`${STORE('decisions')}.pending[0]?.id ?? null`), UI_TIMEOUT_MS * 3)
const cardSelector = `document.querySelector('[data-testid="decision-card-decisao-${decisionId}"]')`
const cardText = decisionId === null ? null : await waitUntil(() => evaluate(`${cardSelector}?.innerText ?? null`), UI_TIMEOUT_MS)
check('pedido real gera um cartão com o id do backend', cardText !== null && cardText.includes(DECISION_TITLE) && (await pendingCount()) === 1 && fake.agentCalls().length === 1, `id=${decisionId} chamadas=${fake.agentCalls().length}`)

await click(BUTTON('Aprovar'))
const resolvedShown = await waitUntil(() => evaluate(`document.body.innerText.includes('Vexa pode seguir: ${DECISION_TITLE}') && Boolean(${BUTTON('Desfazer')})`), UI_TIMEOUT_MS)
check('Aprovar tira o cartão, cai o contador e mostra Desfazer', resolvedShown === true && (await pendingCount()) === 0 && (await evaluate(`${cardSelector} === null`)) === true)

await click(BUTTON('Desfazer'))
const cardBack = await waitUntil(() => evaluate(`${cardSelector}?.innerText ?? null`), UI_TIMEOUT_MS)
check('Desfazer devolve o cartão com o mesmo id', cardBack !== null && cardBack.includes(DECISION_TITLE) && (await pendingCount()) === 1)
await sleep(UNDO_WINDOW_MS + MARGIN_MS)
check('Desfazer não enviou nada: nenhuma chamada nova ao agente e nenhuma resposta no feed', fake.agentCalls().length === 1 && (await repliesInFeed()) === 0, `chamadas=${fake.agentCalls().length} respostas=${await repliesInFeed()}`)

if (!NO_ACTION) await click(BUTTON('Aprovar'))
const approvedAt = Date.now()
const delivered = await waitUntil(() => fake.agentCalls().length >= 2 || null, SEND_TIMEOUT_MS)
const elapsed = Date.now() - approvedAt
const calls = fake.agentCalls()
check('sem desfazer, a resposta chega ao agente só depois da janela de 8 s', delivered !== null && elapsed >= UNDO_WINDOW_MS - UNDO_TOLERANCE_MS, `chegou=${delivered !== null} em ${elapsed} ms`)
check('a resposta enviada carrega o título da decisão e "Aprovado"', calls.length >= 2 && calls[1].message.includes(`Decisão "${DECISION_TITLE}"`) && calls[1].message.includes('Aprovado'), calls[1] ? calls[1].message.slice(-120) : 'sem segunda chamada')
await waitUntil(async () => (await repliesInFeed()) >= 1, UI_TIMEOUT_MS * 2)
await sleep(MARGIN_MS)
check('a resposta do agente aparece uma vez no feed e houve uma só chamada', (await repliesInFeed()) === 1 && fake.agentCalls().length === 2, `respostas=${await repliesInFeed()} chamadas=${fake.agentCalls().length}`)

await evaluate(`${STORE('decisions')}.undo(${decisionId})`)
await sleep(MARGIN_MS)
check('Desfazer repetido depois do envio não cria outra resposta nem devolve o cartão', fake.agentCalls().length === 2 && (await repliesInFeed()) === 1 && (await pendingCount()) === 0)

const consumed = await invoke('answer_decision', { id: decisionId, answer: 'x' })
check('answer_decision com o id real já respondido devolve erro específico', consumed.err === UNKNOWN_DECISION_MESSAGE, JSON.stringify(consumed))
const unknown = await invoke('answer_decision', { id: UNKNOWN_DECISION_ID, answer: 'x' })
check('answer_decision com id inexistente devolve erro específico', unknown.err === UNKNOWN_DECISION_MESSAGE, JSON.stringify(unknown))

await feedDecision(decisionEvent(101, 'aprovacao', 'Adotar qrcode'))
await feedDecision(decisionEvent(102, 'escolha', 'Biblioteca de QR', ['qrcode', 'qr-image']))
await feedDecision(decisionEvent(103, 'pergunta', 'Qual porta', ['3000']))
await feedDecision(decisionEvent(104, 'revisao', 'Lote de arquivos'))
await sleep(300)
const cards = await evaluate(`document.querySelectorAll('[data-testid^="decision-card-"]').length`)
check('quatro pendentes (evento injetado): contador igual ao número de cartões', cards === 4 && (await pendingCount()) === 4, `cartões=${cards}`)
check('status da barra vira "Precisa de você"', (await evaluate(`document.body.innerText.includes('Precisa de você')`)) === true)
check('Escolher mostra a dica até marcar uma opção', (await evaluate(`document.querySelector('[data-testid="decision-card-decisao-102"]').innerText.includes('escolha uma opção')`)) === true)

const input = await evaluate(`(() => { const i = document.querySelector('form input[role="combobox"]'); i.focus(); return Boolean(i) })()`)
await keyJ('keyDown')
await keyJ('keyUp')
check('Ctrl+J com o campo em foco não digita "j"', input === true && (await evaluate(`document.querySelector('form input[role="combobox"]').value`)) === '')

const lines = rows.map((row) => `| ${row.ok ? 'PASSOU' : 'FALHOU'} | ${row.name} | ${row.detail.replaceAll('|', '/')} |`)
writeFileSync(RESULT_PATH, ['# RESULTADO · Etapa 17 · Painel de decisões', '', '| Estado | Critério | Detalhe |', '|---|---|---|', ...lines, ''].join('\n'))
cdp.close()
process.exit(rows.every((row) => row.ok) ? 0 : 1)

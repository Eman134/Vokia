// Capturas de tela do app Tauri real com o CLI falso. Uso (via visual-rodar.sh): node e2e/visual.cdp.mjs <pre|run|post|report> <fake>
// Não afirma nada: só fotografa os estados pedidos para conferência visual (relatório em e2e/RESULTADO-visual.md).
import { mkdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { createCdp, sleep, waitUntil, selectBaseProject } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-visual'
const SHOTS_DIR = resolve('e2e/evidencias-visual')
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2evisual'
const FAKE_CONFIG = join(OUT_DIR, 'fake', 'fake-config.json')

const SETTLE_MS = 450
const TYPE_MS = 120
const UI_TIMEOUT_MS = 8000
const TURN_TIMEOUT_MS = 90000
const SENDING_POLL_MS = 25
const SENDING_HOLD_MS = 2500
const THINKING_SHOT_AFTER_MS = 3200
const SHOT_SUFFIX = '-final'
const NAME = 'Léo'
const PICK_LABEL = 'Estrela'
const RAIL_WIDTHS = [1280, 1024]
const THEMES = [['claro', 'light'], ['escuro', 'dark']]
const CONVERSATION_VIEWPORT = { width: 1280, height: 800 }

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: join(OUT_DIR, 'RESULTADO-visual.md'),
  title: 'Capturas de tela (conferência visual)',
  scriptName: 'visual.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/visual-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, clickElement, waitForAppMount } = cdp
const TEAM = STORE('team')
const PROJECTS = STORE('projects')
const NAVIGATION = STORE('navigation')
const RAIL = STORE('rail')

const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(expression)) ? true : null), timeout)
const buttonJs = (text) => `[...document.querySelectorAll('button')].find((button) => button.textContent.trim().startsWith(${JSON.stringify(text)}))`
const click = async (text) => {
  await clickElement(buttonJs(text))
  await sleep(SETTLE_MS)
}
const NAME_INPUT = `document.querySelector('input[aria-label="Seu nome"]')`
const stateOfEmber = () => evaluate(`${TEAM}.states['ember'] ?? 'idle'`)
const viewport = (size) => send('Emulation.setDeviceMetricsOverride', { ...size, deviceScaleFactor: 1, mobile: false })
const resetFake = (config = {}) => writeFileSync(FAKE_CONFIG, JSON.stringify(config))

async function shot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  const path = join(SHOTS_DIR, name.replace('.png', `${SHOT_SUFFIX}.png`))
  writeFileSync(path, Buffer.from(data, 'base64'))
  check(`captura salva: ${path}`, true, path)
}

async function sendRequest(text) {
  const args = JSON.stringify({ text, to: 'ember', projectId: await evaluate(`${PROJECTS}.selected.id`) })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)
}

const waitIdle = () => waitFor(`Object.values(${TEAM}.states).every((state) => state === 'idle')`, TURN_TIMEOUT_MS)

async function checkFlowBar(expected) {
  const shown = await evaluate(`document.body.textContent.match(/Etapa [0-9]+ de [0-9]+/)?.[0] ?? null`)
  check(`barra de fluxo do onboarding mostra "${expected}"`, shown === expected, shown)
}

const NEAR_MASCOT_MAX_GAP_PX = 60
const ARROW_MAX_GAP_PX = 40
const HOVER_ATTEMPTS = 3
const LINE_MAX_HEIGHT_PX = 40
// A foto selecionada flutua 3px (icon-bob): a fileira pode variar esse tanto.
const BOB_AMPLITUDE_PX = 4
const CENTER_TOLERANCE_PX = 2

async function checkNameLayout() {
  const m = await evaluate(`(() => { const box = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom } }; const main = document.querySelector('main'); const input = ${NAME_INPUT}; const cs = getComputedStyle(input); return { input: box(input), mascot: box(main.querySelector('svg')), inner: innerWidth, align: cs.textAlign, border: [cs.borderTopWidth, cs.borderBottomWidth], bg: cs.backgroundColor } })()`)
  const centered = Math.abs((m.input.left + m.input.right) / 2 - m.inner / 2) <= CENTER_TOLERANCE_PX && m.align === 'center'
  const gap = m.input.top - m.mascot.bottom
  check('nome: caixa de texto centralizada na janela (campo e texto), só linha inferior e fundo transparente (minimalista)', centered && m.border[0] === '0px' && m.border[1] !== '0px' && m.bg === 'rgba(0, 0, 0, 0)', m)
  check(`nome: o mascote fica perto do campo (0 ≤ espaço ≤ ${NEAR_MASCOT_MAX_GAP_PX}px) e sem sobrepor`, gap >= 0 && gap <= NEAR_MASCOT_MAX_GAP_PX, { gap })
}

async function checkPhotoLayout() {
  await send('Emulation.setEmulatedMedia', { media: '', features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }] })
  await sleep(SETTLE_MS * 2)
  const m = await evaluate(`(() => { const group = document.querySelector('[role="group"][aria-label="Sua foto"]'); const buttons = [...group.querySelectorAll('button')]; const r = (el) => el.getBoundingClientRect(); const lefts = buttons.map((b) => r(b).left); const rights = buttons.map((b) => r(b).right); return { count: buttons.length, rowCenter: (Math.min(...lefts) + Math.max(...rights)) / 2, inner: innerWidth, tops: [...new Set(buttons.map((b) => Math.round(r(b).top)))], animations: [...new Set(buttons.map((b) => getComputedStyle(b).animationName))], reducedMotion: matchMedia('(prefers-reduced-motion: reduce)').matches } })()`)
  check('foto: 8 ícones numa fileira centralizada na janela', m.count === 8 && Math.max(...m.tops) - Math.min(...m.tops) <= BOB_AMPLITUDE_PX && Math.abs(m.rowCenter - m.inner / 2) <= CENTER_TOLERANCE_PX, m)
  check('foto: os ícones têm animação CSS ativa (entrada e flutuação da selecionada)', m.animations.length > 0 && m.animations.every((name) => name !== 'none' && name !== ''), { animations: m.animations, reducedMotion: m.reducedMotion })
}

async function onboardingShots() {
  await evaluate(`${NAVIGATION}.goTo('onboarding')`)
  await waitFor(`document.querySelector('h1')?.textContent.trim() === 'Boas-vindas à Vokia'`)
  await click('Começar')
  await evaluate(`${NAME_INPUT}.focus()`)
  await send('Input.insertText', { text: NAME })
  await sleep(TYPE_MS)
  await checkNameLayout()
  await checkFlowBar('Etapa 2 de 4')
  await shot('onboarding-nome-1280.png')
  await click('Continuar')
  await clickElement(`document.querySelector('button[aria-label="${PICK_LABEL}"]')`)
  await sleep(SETTLE_MS * 2)
  await checkPhotoLayout()
  await checkFlowBar('Etapa 3 de 4')
  await shot('onboarding-foto-1280.png')
  await click('Continuar')
  await click('Abrir o mapa do time')
}

async function checkRailPushes(width) {
  const m = await evaluate(`(() => { const rail = document.querySelector('nav[aria-label="Workspace"]').parentElement; const page = rail.nextElementSibling.getBoundingClientRect(); const probe = document.elementFromPoint(page.left + page.width / 2, page.top + page.height / 2); return { railRight: rail.getBoundingClientRect().right, pageLeft: page.left, underRail: rail.contains(probe) } })()`)
  check(`trilho expandido em ${width}px não sobrepõe o conteúdo (página começa em ≥ borda do trilho)`, m.pageLeft >= m.railRight - 1 && !m.underRail, m)
}

async function railShots() {
  for (const width of RAIL_WIDTHS) {
    await viewport({ width, height: 800 })
    for (const [themeName, theme] of THEMES) {
      await evaluate(`document.documentElement.dataset.theme = '${theme}'`)
      await evaluate(`${NAVIGATION}.openConversation()`)
      for (const expanded of [false, true]) {
        await evaluate(`${RAIL}.expanded = ${expanded}`)
        await sleep(SETTLE_MS)
        if (expanded && theme === 'light') await checkRailPushes(width)
        await shot(`trilho-${width}-${themeName}-${expanded ? 'expandido' : 'recolhido'}.png`)
      }
    }
  }
  await evaluate(`${RAIL}.expanded = false`)
  await evaluate(`document.documentElement.dataset.theme = 'light'`)
}

const tabLabels = () => evaluate(`[...document.querySelectorAll('[role="tab"]')].map((tab) => ({ label: tab.innerText.trim(), selected: tab.getAttribute('aria-selected') === 'true' }))`)
const tabClick = async (label) => {
  await clickElement(`[...document.querySelectorAll('[role="tab"]')].find((tab) => tab.innerText.trim() === ${JSON.stringify(label)})`)
  await sleep(SETTLE_MS)
}
const channelClick = async () => {
  await clickElement(`[...document.querySelectorAll('button')].find((button) => button.innerText.trim() === '#geral')`)
  await sleep(SETTLE_MS)
}

async function tabsShots() {
  await channelClick()
  const inChannel = await tabLabels()
  check('canal #geral: a sub-aba Terminal não aparece (só Conversa)', inChannel.length > 0 && inChannel.every((tab) => tab.label !== 'Terminal') && inChannel.some((tab) => tab.label === 'Conversa' && tab.selected), inChannel)
  await shot('conversa-canal-sem-terminal.png')
  await evaluate(`${TEAM}.showScreen({ kind: 'agent', agent: 'ember' })`)
  await sleep(SETTLE_MS)
  const inAgent = await tabLabels()
  check('conversa com a Ember: a sub-aba Terminal aparece', inAgent.some((tab) => tab.label === 'Terminal'), inAgent)
  await tabClick('Terminal')
  const inTerminal = await tabLabels()
  check('clicar em Terminal seleciona a sub-aba Terminal', inTerminal.some((tab) => tab.label === 'Terminal' && tab.selected), inTerminal)
  await shot('conversa-agente-terminal.png')
  await channelClick()
  const back = await tabLabels()
  check('estando em Terminal, trocar para o canal #geral volta para Conversa e esconde Terminal', back.every((tab) => tab.label !== 'Terminal') && back.some((tab) => tab.label === 'Conversa' && tab.selected), back)
  await shot('conversa-canal-volta-conversa.png')
}

async function sendingShot() {
  resetFake({ delayMs: SENDING_HOLD_MS })
  await sendRequest('oi')
  const found = await waitUntil(async () => ((await stateOfEmber()) === 'sending' ? true : null), SENDING_HOLD_MS * 4)
  if (found) await shot('conversa-enviando.png')
  check('estado "Enviando" alcançado para a captura', Boolean(found), await stateOfEmber())
  await waitIdle()
  await sleep(SETTLE_MS)
  resetFake()
}

async function thinkingShot() {
  await sendRequest('trabalhe 6s')
  await waitFor(`${TEAM}.states['ember'] === 'thinking'`)
  await sleep(THINKING_SHOT_AFTER_MS)
  const thinking = await evaluate(`(() => { const status = document.querySelector('[role="status"][aria-label]'); return { status: status?.innerText ?? null, portrait: Boolean(status?.querySelector('svg[role="img"]')), pensouPor: [...document.querySelectorAll('[data-testid="activity-run"] [data-testid="activity-thinking"], [data-testid="activity-live-block"] *')].some((el) => /Pensou por/.test(el.textContent)) } })()`)
  const thinkingText = (thinking.status ?? '').split(/[ \t\r\n]+/).join(' ').trim()
  check('pensando: foto + "Ember · Pensando… m:ss" e nenhum "Pensou por" enquanto pensa', thinking.portrait && /^Ember · Pensando… [0-9]+:[0-9]{2}/.test(thinkingText) && thinking.pensouPor === false, { ...thinking, status: thinkingText })
  await shot('conversa-pensando-relogio.png')
  await waitIdle()
  await sleep(SETTLE_MS)
}

const OPEN_HINT = 'Clique para abrir o arquivo'
const PREVIEW_MAX_WIDTH_PX = 400

async function editHoverShot() {
  await evaluate(`(() => { const run = [...document.querySelectorAll('[data-testid="activity-run"]')].find((item) => item.innerText.includes('editou')); const toggle = run?.querySelector('[data-testid="activity-toggle"]'); if (toggle?.getAttribute('aria-expanded') !== 'true') toggle?.click() })()`)
  await sleep(SETTLE_MS)
  await evaluate(`(() => { const row = [...document.querySelectorAll('[data-testid="activity-row"][data-icon="edit"]')].at(-1); row?.scrollIntoView({ block: 'center' }) })()`)
  await sleep(SETTLE_MS)
  const point = await evaluate(`(() => { const row = [...document.querySelectorAll('[data-testid="activity-row"][data-icon="edit"]')].at(-1); if (!row) return null; const r = row.getBoundingClientRect(); return { x: r.left + 40, y: r.top + 10, text: row.innerText.split(String.fromCharCode(10)).join(' ') } })()`)
  check('atividade: existe uma linha de Edit/Write (ícone de edição) para o hover', point !== null, point)
  if (point === null) return
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 })
  await sleep(SETTLE_MS)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
  await sleep(SETTLE_MS * 2)
  const preview = await evaluate(`(() => { const el = [...document.querySelectorAll('[data-testid="activity-preview"]')].find((item) => getComputedStyle(item).display !== 'none'); if (!el) return null; const r = el.getBoundingClientRect(); const row = el.closest('[data-testid="activity-row"]').getBoundingClientRect(); const scroller = el.closest('section').getBoundingClientRect(); return { text: el.innerText, width: r.width, height: r.height, top: r.top, bottom: r.bottom, rowTop: row.top, rowBottom: row.bottom, sectionTop: scroller.top, sectionBottom: scroller.bottom } })()`)
  check(`atividade: o hover da linha de edição abre um painel compacto (≤ ${PREVIEW_MAX_WIDTH_PX}px) com a dica "${OPEN_HINT}"`, preview !== null && preview.text.includes(OPEN_HINT) && preview.width <= PREVIEW_MAX_WIDTH_PX, preview)
  check('atividade: perto do fim da conversa o painel abre para cima (acima da linha), inteiro dentro da área de mensagens, sem cobrir a mensagem seguinte', preview !== null && preview.bottom <= preview.rowTop + 1 && preview.top >= preview.sectionTop, preview)
  await shot('conversa-atividade-hover-edicao.png')
  const before = await evaluate(`(() => { window.__invokes = 0; const internals = window.__TAURI_INTERNALS__; const original = internals.invoke; internals.invoke = (...args) => { window.__invokes += 1; return original.apply(internals, args) }; return { page: ${NAVIGATION}.page, dialogs: document.querySelectorAll('[role="dialog"]').length } })()`)
  const target = await evaluate(`(() => { const el = [...document.querySelectorAll('[data-testid="activity-preview"]')].find((item) => getComputedStyle(item).display !== 'none'); const r = el.querySelector('span').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 } })()`)
  for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x: target.x, y: target.y, button: 'left', clickCount: 1 })
  await sleep(SETTLE_MS * 2)
  const after = await evaluate(`({ page: ${NAVIGATION}.page, dialogs: document.querySelectorAll('[role="dialog"]').length, invokes: window.__invokes })`)
  check('atividade: clicar na dica não faz nada (mesma página, nenhum diálogo, nenhum comando enviado ao backend)', after.page === before.page && after.dialogs === before.dialogs && after.invokes === 0, { before, after })
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 })
  await sleep(SETTLE_MS)
}

async function activityShots() {
  await sendRequest('repita a captura')
  await waitFor(`${TEAM}.states['ember'] === 'thinking'`)
  await waitFor(`[...document.querySelectorAll('[data-testid="activity-live"] [data-testid="activity-row"]')].some((row) => row.innerText.includes('Buscando'))`, TURN_TIMEOUT_MS)
  const live = await evaluate(`[...document.querySelectorAll('[data-testid="activity-live"] [data-testid="activity-row"]')].map((row) => ({ icon: row.dataset.icon, hasSvgIcon: Boolean(row.querySelector('svg')), chip: row.querySelector('[data-testid="activity-chip"]')?.textContent.trim() ?? null, verb: row.querySelector('span.font-semibold')?.textContent.trim() ?? null }))`)
  const search = live.find((row) => row.verb === 'Buscando')
  check('ao vivo: toda linha tem ícone e a busca ("Buscando") mostra o padrão como chip, não como texto', live.length > 0 && live.every((row) => row.hasSvgIcon) && search?.chip === '**/*.md', live)
  await shot('conversa-atividade-ao-vivo.png')
  await waitIdle()
  await sleep(SETTLE_MS)
  await evaluate(`document.querySelectorAll('[data-testid="activity-run"]').forEach((run) => { const toggle = run.querySelector('[data-testid="activity-toggle"]'); if (toggle?.getAttribute('aria-expanded') !== 'true') toggle?.click() })`)
  await evaluate(`document.querySelectorAll('[data-testid="activity-run"] [data-testid="activity-row"] button[aria-expanded]').forEach((button) => button.click())`)
  await sleep(SETTLE_MS)
  await evaluate(`(() => { const runs = document.querySelectorAll('[data-testid="activity-run"]'); runs[runs.length - 1]?.scrollIntoView({ block: 'center' }) })()`)
  await sleep(SETTLE_MS)
  const arrows = await evaluate(`(() => { const run = [...document.querySelectorAll('[data-testid="activity-run"]')].at(-1); const toggle = run.querySelector('[data-testid="activity-toggle"]'); const arrow = toggle.querySelector('span[aria-hidden]'); const sentence = toggle.querySelector('[data-testid="activity-sentence"]'); const x = (el) => el.getBoundingClientRect(); const rows = [...run.querySelectorAll('[data-testid="activity-row"]')].map((row) => { const b = row.querySelector('button[aria-expanded]'); if (!b) return null; const meta = [...row.querySelectorAll('span.text-muted')].at(-1) ?? row.querySelector('span.font-semibold'); return { arrowLeft: x(b).left, metaRight: x(meta).right } }).filter(Boolean); return { summary: { arrowLeft: x(arrow).left, textLeft: x(sentence).left, textRight: x(sentence).right }, rows } })()`)
  const summaryTrailing = arrows.summary.arrowLeft >= arrows.summary.textRight - 1
  const rowsTrailing = arrows.rows.length > 0 && arrows.rows.every((row) => row.arrowLeft >= row.metaRight - 1 && row.arrowLeft - row.metaRight < ARROW_MAX_GAP_PX)
  check('atividade: a seta do resumo e as das linhas ficam do mesmo lado (depois do texto, coladas nele)', summaryTrailing && rowsTrailing, arrows)
  const chips = await evaluate(`[...document.querySelectorAll('[data-testid="activity-run"]')].at(-1).querySelectorAll('[data-testid="activity-row"] [data-testid="activity-chip"]').length`)
  check('atividade depois da mensagem: Leu a.txt, Leu b.md, Encontrou, Buscou têm chip', chips >= 4, chips)
  await shot('conversa-atividade-depois-da-mensagem.png')
}

async function agentToAgentShot() {
  await sendRequest('peça ao vexa: oi')
  await waitFor(`${TEAM}.feed.some((entry) => entry.type === 'message' && entry.from === 'vexa')`, TURN_TIMEOUT_MS)
  await waitIdle()
  await evaluate(`${TEAM}.showScreen({ kind: 'all' })`)
  await waitFor(`(document.body.innerText.match(/→/g) ?? []).length >= 3`, TURN_TIMEOUT_MS)
  await sleep(SETTLE_MS * 2)
  await sleep(SETTLE_MS * 2)
  await evaluate(`[...document.querySelectorAll('section *')].filter((el) => el.scrollHeight > el.clientHeight + 10 && getComputedStyle(el).overflowY === 'auto').forEach((el) => { el.scrollTop = el.scrollHeight })`)
  await sleep(SETTLE_MS)
  const rawThread = await evaluate(`[...document.querySelectorAll('section *')].filter((el) => el.scrollHeight > el.clientHeight + 10 && getComputedStyle(el).overflowY === 'auto' && el.innerText.includes('→')).at(-1)?.innerText ?? ''`)
  const allLines = rawThread.split(String.fromCharCode(10)).map((line) => line.trim()).filter(Boolean)
  const feedSequence = await evaluate(`(() => { const feed = ${TEAM}.feed.filter((entry) => entry.type === 'message'); const at = feed.map((entry) => entry.from === 'user' && entry.text.startsWith('peça ao vexa')).lastIndexOf(true); return feed.slice(at).map((entry) => entry.from + ' → ' + entry.to + ': ' + entry.text) })()`)
  const expected = ['user → ember: peça ao vexa: oi', 'ember → vexa: oi', 'vexa → ember: Oi! Em que posso ajudar?']
  check('agente para agente: a sequência de mensagens é exatamente usuário→Ember, Ember→Vexa (uma vez) e Vexa→Ember, sem a fala repetida "@vexa: oi" endereçada ao usuário', JSON.stringify(feedSequence) === JSON.stringify(expected), { feedSequence, expected })
  const rows = await evaluate(`(() => { const norm = (el) => (el.innerText ?? '').split(String.fromCharCode(10)).join(' ').trim(); const hits = [...document.querySelectorAll('section *')].filter((el) => norm(el).includes('→') && /^(Ember|Vexa)/.test(norm(el))); const leaves = hits.filter((el) => !hits.some((other) => other !== el && el.contains(other))); return leaves.map((el) => ({ text: norm(el), svgs: el.querySelectorAll('svg').length, height: Math.round(el.getBoundingClientRect().height) })) })()`)
  const lines = rows.filter((row, index) => rows.findIndex((other) => other.text === row.text) === index)
  check('agente para agente: cada fala ocupa uma linha só (altura < 40px) com 2 ícones, nome, seta e texto', lines.length === 2 && lines.every((row) => row.svgs >= 2 && row.height < LINE_MAX_HEIGHT_PX), lines)
  await shot('conversa-fio-sem-duplicacao.png')
}

async function mentionHoverShot() {
  for (const [where, index, name] of [['na mensagem do usuário', 0, 'conversa-mencao-hover.png'], ['dentro do fio entre agentes', 1, 'conversa-mencao-hover-fio.png']]) {
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 })
    await sleep(SETTLE_MS * 2)
    await evaluate(`(() => { const el = [...document.querySelectorAll('section [data-mention]')][${index}]; el?.scrollIntoView({ block: 'center' }) })()`)
    await sleep(SETTLE_MS * 2)
    const point = await evaluate(`(() => { const el = [...document.querySelectorAll('section [data-mention]')][${index}]; if (!el) return null; const isMention = Boolean(el.closest('[data-mention]')); el.scrollIntoView({ block: 'center' }); const r = el.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2, text: el.textContent.trim(), isMention } })()`)
    check(`menção ${where}: existe e o texto não tem arroba`, point !== null && !point.text.includes('@'), point)
    if (point === null) continue
    let card = null
    let attempts = 0
    while (card === null && attempts < HOVER_ATTEMPTS) {
      attempts += 1
      await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 })
      await sleep(SETTLE_MS)
      await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x - 30, y: point.y })
      await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
      await sleep(SETTLE_MS * 2)
      card = await evaluate(`(() => { const el = document.querySelector('[data-testid="mention-card"]'); return el ? el.innerText : null })()`)
    }
    check(`menção ${where}: o mini perfil abre ao passar o mouse (tentativas: ${attempts})`, card !== null, { card, attempts })
    await shot(name)
  }
}

async function run() {
  mkdirSync(SHOTS_DIR, { recursive: true })
  resetFake()
  await selectBaseProject(evaluate)
  if (await evaluate(`Boolean(document.querySelector('[data-testid="profile-dialog"]'))`)) await click('Agora não')
  await viewport({ width: 1280, height: 800 })
  await onboardingShots()
  await railShots()
  await viewport(CONVERSATION_VIEWPORT)
  await evaluate(`${NAVIGATION}.openConversation()`)
  await sleep(SETTLE_MS)
  await tabsShots()
  await sendingShot()
  await thinkingShot()
  await editHoverShot()
  await activityShots()
  await agentToAgentShot()
  await mentionHoverShot()
  check('roteiro executou até o fim (sem queda do app no meio)', true, '')
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') return resetDataDir()
  await cdp.connect()
  try {
    await waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await run()
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${MODE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})

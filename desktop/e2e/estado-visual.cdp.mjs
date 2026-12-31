// E2E do catálogo de estados: o mesmo turno na sidebar, na conversa e na barra. Uso (via estado-visual-rodar.sh): node e2e/estado-visual.cdp.mjs
// App Tauri real e banco novo; os eventos do turno são injetados com o formato que o backend emite.
// Formas de falha cobertas: superfície com glifo, cor ou texto diferente das outras, onda que não congela, "Ainda pensando" que não chega,
// glifo que some sem movimento, estados iguais entre si sem animação, glifo lido pelo leitor de tela e aviso repetido ou ausente.
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 15000
const SETTLE_MS = 700
const FREEZE_WAIT_MS = 5000
const STILL_THINKING_WAIT_MS = 32000
const ANNOUNCE_WINDOW_MS = 6000
const STALLED_AGE_MS = 11 * 60 * 1000
const MAX_GLYPH_PX = 16
const CARD = 'T-1'
const CARD_TITLE = 'Unificar os estados'
const ROOM_TITLE = 'Conversa avulsa'
const LEADER = 'ember'
const LEADER_NAME = 'Ember'
const SURFACES = ['sidebar', 'conversa', 'barra']
const LOOKS = [
  { theme: 'light', reduced: false },
  { theme: 'dark', reduced: false },
  { theme: 'light', reduced: true },
  { theme: 'dark', reduced: true },
]
const lookName = ({ theme, reduced }) => `${theme === 'light' ? 'claro' : 'escuro'}${reduced ? '-sem-movimento' : ''}`

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-estado-visual.md',
  title: 'Catálogo de estados nas três superfícies',
  scriptName: 'estado-visual.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/estado-visual-rodar.sh',
})
const { cdp, check, info, viewport, screenshot, sleep } = run
const { evaluate, send } = cdp
const invoke = createInvoke(evaluate)
const matrix = []

async function must(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command}: ${JSON.stringify(result.err)}`)
  return result.ok
}
const emit = (event, payload) => must('plugin:event|emit', { event, payload })
const vokia = (payload) => emit('vokia://event', payload)

// Identifica cada glifo pelo desenho registrado em stateGlyphs.ts, sem depender de atributo criado só para o teste.
const INSTALL_JS = `import('/src/ui/stateGlyphs.ts').then(({ STATE_GLYPH_MARKUP, buildWaitTeamGlyph }) => {
  const normalize = (markup) => {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg')
    svg.innerHTML = markup
    return svg.innerHTML
  }
  const byMarkup = new Map(Object.entries(STATE_GLYPH_MARKUP).map(([id, markup]) => [normalize(markup), id]))
  for (let total = 1; total <= 3; total += 1) {
    for (let done = 0; done < total; done += 1) byMarkup.set(normalize(buildWaitTeamGlyph(done, total).markup), 'waitTeam ' + done + '/' + total)
  }
  byMarkup.set(normalize(buildWaitTeamGlyph(0, 0).markup), 'waitTeam 0/0')
  const drawn = (svg) => [...svg.querySelectorAll('path, circle, rect, line, g')].every((part) => {
    const style = getComputedStyle(part)
    return style.visibility !== 'hidden' && Number(style.opacity) > 0.1
  })
  window.__glyph = (svg) => svg && {
    id: byMarkup.get(svg.innerHTML) ?? 'desconhecido',
    color: getComputedStyle(svg).color,
    still: svg.classList.contains('state-glyph--still'),
    moving: svg.getAnimations({ subtree: true }).filter((animation) => animation.playState === 'running').length,
    hidden: svg.getAttribute('aria-hidden') === 'true',
    size: Math.round(svg.getBoundingClientRect().width),
    drawn: drawn(svg),
  }
  window.__announced = []
  new MutationObserver(() => {
    const text = [...document.querySelectorAll('[aria-live], [role=status], [role=alert]')]
      .filter((node) => !node.parentElement?.closest('[aria-live], [role=status], [role=alert]'))
      .map((node) => node.textContent.replace(/\\s+/g, ' ').trim())
      .filter(Boolean)
    const previous = window.__live ?? []
    for (const entry of text) if (!previous.includes(entry)) window.__announced.push(entry)
    window.__live = text
  }).observe(document.body, { subtree: true, childList: true, characterData: true })
  return true
})`

const readSurfaces = (key) =>
  evaluate(`(() => {
    const clean = (node) => node?.textContent.replace(/\\s+/g, ' ').trim() ?? null
    const row = [...document.querySelectorAll('[data-testid=sidebar-thread]')].find((item) => item.dataset.threadKey === ${JSON.stringify(key)})
    const mark = row?.querySelector('[data-testid=sidebar-thread-working]')
    const block = document.querySelector('[data-testid=ephemeral-agent-responding], [data-testid=activity-live-block], [data-testid=activity-pending-block]')
    const ring = document.querySelector('[data-testid=status-ring-circle]')
    return {
      sidebar: { glyph: window.__glyph(mark?.querySelector('svg.state-glyph')), text: mark?.getAttribute('aria-label') ?? null, label: row?.getAttribute('aria-label') ?? null },
      conversa: { glyph: window.__glyph(block?.querySelector('[data-testid=live-turn-glyph]')), text: clean(block?.querySelector('[data-testid=ephemeral-agent-status-label], [data-testid=agent-thinking-label]')) },
      // Expandida, a barra troca o texto pelos controles e ele fica na dica do glifo.
      barra: { glyph: window.__glyph(ring?.querySelector('svg.state-glyph')), text: ring?.parentElement.title ?? null, visibleText: clean(ring?.parentElement.nextElementSibling?.querySelector('span.truncate')) },
    }
  })()`)

// O relógio ao lado do texto é aceito, e a barra põe o nome do agente antes do estado.
const bareText = (text) => (text ?? '').replace(/(?: ·)? \d+:\d{2}$/, '').replace(new RegExp(`^${LEADER_NAME} · `), '').trim()

async function applyLook({ theme, reduced }) {
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: reduced ? 'reduce' : 'no-preference' }] })
  await evaluate(`document.documentElement.dataset.theme = '${theme}'`)
  await sleep(250)
}

async function restPointer() {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 700, y: 120 })
}

// `expected`: glifo do catálogo, texto e, quando importa, se ele fica parado. A mesma leitura vale para os dois temas com e sem movimento.
async function verify(place, name, key, expected) {
  await restPointer()
  await waitUntil(async () => (await readSurfaces(key)).sidebar.glyph?.id === expected.glyph, 5000)
  await sleep(SETTLE_MS)
  for (const look of LOOKS) {
    await applyLook(look)
    const surfaces = await readSurfaces(key)
    const tag = `${place} · ${name} · ${lookName(look)}`
    const problems = []
    for (const surface of SURFACES) {
      const { glyph, text } = surfaces[surface]
      if (glyph?.id !== expected.glyph) problems.push(`${surface}: glifo ${glyph?.id ?? 'ausente'}, esperado ${expected.glyph}`)
      if (bareText(text) !== expected.text) problems.push(`${surface}: texto "${text}", esperado "${expected.text}"`)
      if ((text ?? '').startsWith(`${LEADER_NAME} · ${LEADER_NAME} `)) problems.push(`${surface}: nome do agente repetido em "${text}"`)
      if (!glyph) continue
      if (glyph.color !== surfaces.conversa.glyph?.color) problems.push(`${surface}: cor ${glyph.color} difere da conversa (${surfaces.conversa.glyph?.color})`)
      if (glyph.size > MAX_GLYPH_PX) problems.push(`${surface}: glifo com ${glyph.size}px, acima dos demais ícones (${MAX_GLYPH_PX}px)`)
      if (!glyph.hidden) problems.push(`${surface}: glifo sem aria-hidden`)
      if (look.reduced && !glyph.drawn) problems.push(`${surface}: parte do glifo invisível`)
      if (look.reduced && glyph.moving > 0) problems.push(`${surface}: ${glyph.moving} animações com prefers-reduced-motion`)
      if (!look.reduced && expected.still !== undefined && (glyph.moving === 0) !== expected.still) problems.push(`${surface}: ${glyph.moving} animações, esperado ${expected.still ? 'parado' : 'em movimento'}`)
    }
    if (!surfaces.sidebar.label?.endsWith(`— ${surfaces.sidebar.text}`)) problems.push(`sidebar: aria-label "${surfaces.sidebar.label}" sem o estado`)
    check(tag, problems.length === 0, problems)
    matrix.push({ place, name, look: lookName(look), surfaces, problems })
    await screenshot(`${place}-${name}-${lookName(look)}`.replaceAll(' ', '-'))
  }
  await applyLook(LOOKS[0])
}

// Sem turno, só a barra mostra estado.
async function verifyRestingBar() {
  await restPointer()
  await evaluate('document.activeElement?.blur()')
  await waitUntil(async () => (await readSurfaces('')).barra.glyph, TIMEOUT_MS)
  for (const look of LOOKS) {
    await applyLook(look)
    const { glyph, text } = (await readSurfaces('')).barra
    const ok = glyph?.id === 'rest' && glyph.size <= MAX_GLYPH_PX && glyph.moving === 0 && glyph.hidden && (text ?? '').startsWith('Tudo em dia')
    check(`barra · tudo em dia · ${lookName(look)}`, ok, { glyph, text })
    await screenshot(`barra-tudo-em-dia-${lookName(look)}`)
  }
  await applyLook(LOOKS[0])
}

const resetAnnounced = () => evaluate('window.__announced = []; true')
const announced = () => evaluate('window.__announced')

async function announcesOnce(tag, trigger, mentions) {
  await resetAnnounced()
  await trigger()
  await sleep(ANNOUNCE_WINDOW_MS)
  const list = await announced()
  const matching = list.filter((text) => mentions.test(text))
  check(`${tag}: o aviso de ação sai uma única vez`, matching.length === 1, list)
}

async function staysSilent(tag, trigger) {
  await resetAnnounced()
  await trigger()
  await sleep(ANNOUNCE_WINDOW_MS / 2)
  const list = await announced()
  check(`${tag}: não é anunciado`, list.length === 0, list)
}

const tool = (category, name, target) => ({ callId: 'c1', name, category, target, status: 'running' })
const permission = (id, extra) => ({
  type: 'permission', id, agent: LEADER, tool: 'Bash', detail: 'git push', expiresAt: Date.now() + 600000, approvedBefore: 0,
  suggestAlways: false, rootCommand: 'git', ...extra,
})
const decision = (id, kind, extra) => ({ type: 'decision', id, agent: LEADER, kind, title: 'Qual caminho?', detail: '', options: ['A', 'B'], channelId: undefined, ...extra })

async function projectScenario(projectId) {
  const key = `thread:${projectId}:${CARD}`
  const origin = { agent: LEADER, projectId, itemId: CARD }
  const state = (value) => vokia({ type: 'agent-state', state: value, ...origin })
  const activity = (value) => vokia({ type: 'agent-activity', ...origin, activity: { tools: [], ...value } })
  let seq = 0
  const line = (kind, text, time = Date.now()) => vokia({ type: 'console-line', agent: LEADER, projectId, seq: (seq += 1), kind, text, time })
  const at = (name, expected) => verify('projeto', name, key, expected)

  await must('save_backlog_item', {
    projectId,
    item: { id: CARD, title: CARD_TITLE, type: 'task', state: 'vinculado', tags: [], who: LEADER, by: 'E2E', questions: [], micro: [], activity: [], links: [], column: 'In progress', criteria: [] },
  })
  await evaluate(`${STORE('backlog')}.load(${projectId})`)
  await vokia({ type: 'backlog-changed', projectId })
  await evaluate(`${STORE('workHub')}.openThread({ projectId: ${projectId}, itemId: '${CARD}' }).then(() => true)`)
  await waitUntil(() => evaluate(`[...document.querySelectorAll('[data-testid=sidebar-thread]')].some((row) => row.dataset.threadKey === '${key}')`), TIMEOUT_MS)

  await line('start', 'turno')
  await state('sending')
  await at('enviando', { glyph: 'send', text: 'Enviando…', still: false })

  await staysSilent('projeto · pensando', () => state('thinking'))
  await at('pensando', { glyph: 'think', text: 'Pensando…', still: false })
  await sleep(STILL_THINKING_WAIT_MS)
  await at('ainda pensando', { glyph: 'think', text: 'Ainda pensando', still: false })

  await activity({ partialText: 'O estado do turno' })
  await sleep(SETTLE_MS)
  const flowing = await readSurfaces(key)
  check('projeto · respondendo: a onda anda com texto chegando', SURFACES.every((surface) => flowing[surface].glyph?.id === 'write' && flowing[surface].glyph.moving > 0), flowing)
  await sleep(FREEZE_WAIT_MS)
  await at('respondendo parado', { glyph: 'write', text: 'Respondendo', still: true })
  await activity({ partialText: 'O estado do turno vem de quatro valores' })
  await sleep(SETTLE_MS)
  const resumed = await readSurfaces(key)
  check('projeto · respondendo: a onda volta quando chega texto novo', SURFACES.every((surface) => resumed[surface].glyph?.moving > 0), resumed)

  await activity({ tools: [tool('read', 'Read', 'src/app.ts')] })
  await at('ferramenta', { glyph: 'read', text: 'Lendo app.ts', still: false })
  await activity({ tools: [] })

  await state('waiting')
  const batch = (returned, running) =>
    vokia({ type: 'batch-progress', projectId, leader: LEADER, itemId: CARD, returned, total: 3, running, dispatched: ['lumen', 'flint', 'vigil'], returnedAgents: [], done: false })
  await batch(0, ['lumen', 'flint', 'vigil'])
  await at('aguardando agentes 0 de 3', { glyph: 'waitTeam 0/3', text: 'Aguardando 3 agentes · 0 de 3', still: false })
  await batch(1, ['flint', 'vigil'])
  await at('aguardando agentes 1 de 3', { glyph: 'waitTeam 1/3', text: 'Aguardando Flint, Vigil · 1 de 3', still: false })
  await batch(3, [])
  await at('todos retornaram', { glyph: 'back', text: 'Todos retornaram · juntando respostas' })
  await vokia({ type: 'batch-progress', projectId, leader: LEADER, itemId: CARD, returned: 3, total: 3, running: [], dispatched: [], returnedAgents: [], done: true })
  await state('thinking')

  await announcesOnce('projeto · permissão', () => vokia(permission('p-projeto', { projectId, itemId: CARD })), /permiss|precisa de voc/i)
  await at('permissão', { glyph: 'key', text: 'Ember pede permissão' })
  await vokia({ type: 'permission-closed', id: 'p-projeto', projectId, outcome: 'allowed' })

  await announcesOnce('projeto · decisão', () => vokia(decision(9101, 'escolha', { projectId, itemId: CARD })), /precisa de voc/i)
  await at('decisão', { glyph: 'ask', text: 'Precisa de você' })
  await vokia({ type: 'decision-resolved', id: 9101 })
  await vokia(decision(9102, 'plano', { projectId, itemId: CARD }))
  await at('plano para aprovar', { glyph: 'sheet', text: 'Plano pronto para aprovar' })
  await vokia({ type: 'decision-resolved', id: 9102 })

  await vokia({ type: 'agent-pauses-changed', pauses: [{ projectId, agent: LEADER }] })
  await at('pausa', { glyph: 'pause', text: 'Pausado · retome pela barra', still: true })
  await vokia({ type: 'agent-pauses-changed', pauses: [] })

  await announcesOnce('projeto · erro', () => line('failed', 'o provedor saiu'), /falhou/i)
  await at('erro', { glyph: 'err', text: 'Falhou: ver erro' })

  await state('idle')
  await line('start', 'outro turno')
  await state('thinking')
  await line('tool', 'cargo test', Date.now() - STALLED_AGE_MS)
  await announcesOnce('projeto · travado', () => activity({ tools: [tool('command', 'Bash', 'cargo test')] }), /travado/i)
  await state('idle')
  await sleep(SETTLE_MS)
  const rest = await readSurfaces(key)
  check('projeto · livre: nada fica preso na sidebar nem na conversa', rest.sidebar.glyph === null || rest.sidebar.glyph === undefined ? !rest.conversa.glyph : false, rest)
}

async function roomScenario() {
  const room = await must('create_ephemeral_room', {
    draft: { kind: 'chat', title: ROOM_TITLE, projectId: null, instructions: '', isTemporary: false, providerId: null, model: null, members: [{ projectId: null, agentId: LEADER, agentName: LEADER_NAME }] },
  })
  await must('append_ephemeral_message', { roomId: room.id, fromAgent: 'user', toAgent: LEADER_NAME, text: 'Mostre os estados' })
  await evaluate(`${STORE('ephemeral')}.loadRooms().then(() => true)`)
  await evaluate(`${STORE('navigation')}.openRoom(${JSON.stringify(room.id)})`)
  const key = `room:${room.id}`
  const activity = (value) => emit('ephemeral:activity', { roomId: room.id, agentId: LEADER, agentName: LEADER_NAME, activity: { tools: [], ...value } })
  const at = (name, expected) => verify('avulsa', name, key, expected)

  await staysSilent('avulsa · pensando', () =>
    emit('ephemeral:turn-agent', { roomId: room.id, agentId: LEADER, agentName: LEADER_NAME, providerId: 'claude', model: 'opus', branch: false }))
  await at('pensando', { glyph: 'think', text: 'Pensando…', still: false })
  await sleep(STILL_THINKING_WAIT_MS)
  await at('ainda pensando', { glyph: 'think', text: 'Ainda pensando', still: false })
  await activity({ partialText: 'Resposta parcial' })
  await sleep(FREEZE_WAIT_MS)
  await at('respondendo parado', { glyph: 'write', text: 'Respondendo', still: true })
  await activity({ tools: [tool('command', 'Bash', 'npm test')] })
  await at('ferramenta', { glyph: 'cmd', text: 'Executando npm test', still: false })
  await activity({ tools: [] })

  await announcesOnce('avulsa · permissão', () => vokia(permission('p-avulsa', { projectId: 0, roomId: room.id })), /permiss|precisa de voc/i)
  await at('permissão', { glyph: 'key', text: 'Ember pede permissão' })
  await vokia({ type: 'permission-closed', id: 'p-avulsa', projectId: 0, outcome: 'allowed' })
  await announcesOnce('avulsa · decisão', () => vokia(decision(9201, 'escolha', { projectId: null, itemId: null, roomId: room.id })), /precisa de voc/i)
  await at('decisão', { glyph: 'ask', text: 'Precisa de você' })
  await vokia({ type: 'decision-resolved', id: 9201 })
  await emit('ephemeral:turn-finished', { roomId: room.id, error: null, interrupted: null })
  await sleep(SETTLE_MS)
  const rest = await readSurfaces(key)
  check('avulsa · fim do turno: nada fica preso na sidebar nem na conversa', !rest.sidebar.glyph && !rest.conversa.glyph, rest)
}

function checkDistinctWithoutMotion() {
  const seen = new Map()
  const clashes = []
  for (const { place, name, look, surfaces } of matrix) {
    if (place !== 'projeto' || look !== 'claro-sem-movimento') continue
    const { glyph, text } = surfaces.conversa
    const signature = `${glyph?.id} | ${bareText(text)}`
    if (seen.has(signature)) clashes.push([seen.get(signature), name, signature])
    seen.set(signature, name)
  }
  check('sem movimento: forma e texto distinguem todos os estados', clashes.length === 0 && seen.size > 0, clashes)
}

let exitCode = 1
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1280, 860)
  const project = await selectBaseProject(evaluate, { composer: false })
  await dismissCornerOverlays(evaluate)
  await evaluate(INSTALL_JS)
  await verifyRestingBar()
  await projectScenario(project.id)
  await roomScenario()
  checkDistinctWithoutMotion()
} catch (error) {
  check('roteiro sem exceção', false, String(error?.stack ?? error))
  await screenshot('99-erro').catch(() => {})
} finally {
  info('matriz', matrix.map(({ place, name, look, problems }) => [place, name, look, problems.length === 0 ? 'ok' : problems]))
  const cell = ({ glyph, text }) => `${glyph?.id ?? 'sem glifo'}, ${glyph?.color ?? ''}, "${text ?? ''}"`.replaceAll('|', '/')
  exitCode = run.report([
    '## Leitura por estado e superfície',
    '',
    '| Onde | Estado | Tema e movimento | Sidebar | Conversa | Barra | Resultado |',
    '|---|---|---|---|---|---|---|',
    ...matrix.map(({ place, name, look, surfaces, problems }) => `| ${place} | ${name} | ${look} | ${SURFACES.map((surface) => cell(surfaces[surface])).join(' | ')} | ${problems.length === 0 ? 'PASSOU' : 'FALHOU'} |`),
  ])
  cdp.close()
}
process.exit(exitCode)

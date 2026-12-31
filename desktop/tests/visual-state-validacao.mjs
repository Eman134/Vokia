// Validação do resolvedor único de estado visual (precedência, estados em foco e ausência de placeholders crus).
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const {
  RESPONDING_STALL_MS,
  STILL_THINKING_THRESHOLD_MS,
  VISUAL_STATE_PRECEDENCE,
  formatTurnLabelWithClock,
  formatVisualStateText,
  isActionRequiredVisualState,
  pickHighestPrecedenceVisualState,
  resolveAgentVisualState,
  resolveTurnStatusText,
} = jiti('../src/features/team/agentVisualState.ts')
const { announcementTextOf, withAgentName } = jiti('../src/features/team/agentVisualText.ts')
const { needsYouCopy, workingCopy } = jiti('../src/features/team/status/index.ts')
const { pickPrimaryTurn } = jiti('../src/features/team/activeTurnsModel.ts')
const { i18n, t } = jiti('../src/i18n/index.ts')
const enUS = jiti('../src/i18n/locales/en-US/index.ts').default
i18n.global.setLocaleMessage('en-US', enUS)

const RAW_PLACEHOLDER = /\{[a-zA-Z0-9_]+\}/

function assertFormattedClean(visual, locales = ['pt-BR', 'en-US']) {
  for (const locale of locales) {
    i18n.global.locale.value = locale
    const text = formatVisualStateText(visual, t)
    assert.ok(text.length > 0, `texto vazio para ${visual.kind} (${visual.textKey}) em ${locale}`)
    assert.equal(
      RAW_PLACEHOLDER.test(text),
      false,
      `placeholder cru "${text}" para ${visual.kind} (${visual.textKey}) em ${locale}`,
    )
    const label = t(visual.labelKey)
    assert.ok(label.length > 0, `label vazio para ${visual.labelKey} em ${locale}`)
    assert.equal(RAW_PLACEHOLDER.test(label), false, `placeholder cru no label "${label}" em ${locale}`)
  }
  i18n.global.locale.value = 'pt-BR'
}

test('respeita a precedência completa de estados visuais', () => {
  const full = {
    paused: true,
    hasError: true,
    needsPermission: true,
    needsDecision: true,
    decisionKind: 'plano',
    stalled: true,
    stalledElapsedMs: 65_000,
    state: 'thinking',
    agentName: 'Lumen',
    activity: {
      partialText: 'Escrevendo...',
      tools: [{ callId: '1', name: 'read', category: 'read', target: 'src/a.ts', status: 'running' }],
    },
    justFinished: true,
  }

  assert.equal(resolveAgentVisualState(full).kind, 'paused')
  assert.equal(resolveAgentVisualState({ ...full, paused: false }).kind, 'error')
  assert.equal(resolveAgentVisualState({ ...full, paused: false, hasError: false }).kind, 'permission')
  assert.equal(resolveAgentVisualState({ ...full, paused: false, hasError: false, needsPermission: false }).kind, 'decision')
  assert.equal(resolveAgentVisualState({ ...full, paused: false, hasError: false, needsPermission: false, needsDecision: false }).kind, 'stalled')
  assert.equal(resolveAgentVisualState({ ...full, paused: false, hasError: false, needsPermission: false, needsDecision: false, stalled: false }).kind, 'tool')
  assert.equal(
    resolveAgentVisualState({
      ...full,
      paused: false,
      hasError: false,
      needsPermission: false,
      needsDecision: false,
      stalled: false,
      activity: { partialText: 'Escrevendo...', tools: [] },
    }).kind,
    'responding',
  )
  assert.equal(resolveAgentVisualState({ state: 'thinking' }).kind, 'thinking')
  assert.equal(resolveAgentVisualState({ state: 'sending' }).kind, 'sending')
  assert.equal(resolveAgentVisualState({ state: 'waiting' }).kind, 'waiting')
  assert.equal(resolveAgentVisualState({ state: 'idle', justFinished: true }).kind, 'done')
  assert.equal(resolveAgentVisualState({ state: 'idle' }).kind, 'idle')

  assert.deepEqual(VISUAL_STATE_PRECEDENCE, [
    'paused',
    'error',
    'permission',
    'decision',
    'stalled',
    'tool',
    'responding',
    'thinking',
    'sending',
    'waiting',
    'done',
    'idle',
  ])
})

test('estados em foco: Pensando (+30s), Respondendo (+3s congelado) e Aguardando agentes', () => {
  const base = 1_000_000
  const thinkingShort = resolveAgentVisualState({ state: 'thinking', since: base, now: base + 10_000 })
  assert.equal(thinkingShort.glyph, 'think')
  assert.equal(thinkingShort.textKey, 'visualStates.texts.thinking')
  assertFormattedClean(thinkingShort)

  const thinkingLong = resolveAgentVisualState({
    state: 'thinking',
    since: base,
    now: base + STILL_THINKING_THRESHOLD_MS,
  })
  assert.equal(thinkingLong.glyph, 'think')
  assert.equal(thinkingLong.textKey, 'visualStates.texts.stillThinking')
  assertFormattedClean(thinkingLong)

  const respondingFlowing = resolveAgentVisualState({
    state: 'thinking',
    hasPartialText: true,
    lastTextAt: base,
    now: base + RESPONDING_STALL_MS - 1,
  })
  assert.equal(respondingFlowing.kind, 'responding')
  assert.equal(respondingFlowing.glyph, 'write')
  assert.equal(respondingFlowing.still, false)
  assertFormattedClean(respondingFlowing)

  const respondingFrozen = resolveAgentVisualState({
    state: 'thinking',
    hasPartialText: true,
    lastTextAt: base,
    now: base + RESPONDING_STALL_MS,
  })
  assert.equal(respondingFrozen.kind, 'responding')
  assert.equal(respondingFrozen.still, true)
  assertFormattedClean(respondingFrozen)

  const waitingNamed = resolveAgentVisualState({
    state: 'waiting',
    waitDone: 1,
    waitTotal: 2,
    waitingNames: ['Lumen', 'Flint'],
  })
  assert.equal(waitingNamed.glyph, 'waitTeam')
  assert.deepEqual(waitingNamed.textParams, { names: 'Lumen, Flint', done: 1, total: 2 })
  assertFormattedClean(waitingNamed)

  const waitingMany = resolveAgentVisualState({
    state: 'waiting',
    waitDone: 1,
    waitTotal: 4,
    waitingNames: ['Lumen', 'Flint', 'Vigil', 'Scout'],
  })
  assert.equal(waitingMany.textKey, 'visualStates.texts.waitingCount')
  assert.deepEqual(waitingMany.textParams, { count: 4, done: 1, total: 4 })
  assertFormattedClean(waitingMany)

  const waitingNoBatch = resolveAgentVisualState({
    state: 'waiting',
    waitingNames: ['Flint'],
  })
  assert.equal(waitingNoBatch.textKey, 'visualStates.texts.waitingAgentsNamed')
  assert.deepEqual(waitingNoBatch.textParams, { names: 'Flint' })
  assertFormattedClean(waitingNoBatch)

  const waitingAllDone = resolveAgentVisualState({
    state: 'waiting',
    waitDone: 3,
    waitTotal: 3,
  })
  assert.equal(waitingAllDone.glyph, 'back')
  assert.equal(waitingAllDone.tone, 'ok')
  assertFormattedClean(waitingAllDone)
})

test('nenhum estado ou ferramenta produz placeholder cru mesmo quando faltam metadados', () => {
  const categories = ['read', 'edit', 'command', 'search', 'list', 'web', 'mcp', 'app', 'agent', 'plan', 'other']
  for (const category of categories) {
    // Sem target/descrição/plano
    const emptyTool = resolveAgentVisualState({
      state: 'thinking',
      activeTool: { callId: 'c1', name: '', category, target: '', status: 'running' },
    })
    assert.equal(emptyTool.kind, 'tool')
    assertFormattedClean(emptyTool)

    // Com dados preenchidos
    const richTool = resolveAgentVisualState({
      state: 'thinking',
      activity: {
        tools: [],
        plan: {
          steps: [
            { id: '1', text: 'a', status: 'completed' },
            { id: '2', text: 'b', status: 'in_progress' },
          ],
        },
      },
      activeTool: {
        callId: 'c2',
        name: 'mcp__vokia__read_card',
        category,
        target: 'desktop/src/ui/UiStateGlyph.vue',
        description: 'Rodar typecheck',
        status: 'running',
        detail: category === 'app' ? { kind: 'command', command: 'read_card' } : undefined,
      },
    })
    assert.equal(richTool.kind, 'tool')
    assertFormattedClean(richTool)
  }

  for (const kind of [undefined, 'aprovacao', 'escolha', 'pergunta', 'plano', 'revisao', 'validacao', 'acao_manual', 'consentimento']) {
    const decision = resolveAgentVisualState({ state: 'waiting', needsDecision: true, decisionKind: kind })
    assert.equal(decision.kind, 'decision')
    assertFormattedClean(decision)
  }

  assertFormattedClean(resolveAgentVisualState({ state: 'waiting', needsPermission: true }))
  assertFormattedClean(resolveAgentVisualState({ state: 'waiting', needsPermission: true, agentName: 'Flint' }))
  assertFormattedClean(resolveAgentVisualState({ state: 'thinking', stalled: true }))
  assertFormattedClean(resolveAgentVisualState({ state: 'thinking', stalled: true, stalledElapsedMs: 125_000 }))
  assertFormattedClean(resolveAgentVisualState({ state: 'waiting' }))
  assertFormattedClean(resolveAgentVisualState({ state: 'idle', paused: true }))
  assertFormattedClean(resolveAgentVisualState({ state: 'idle', hasError: true }))
})

test('isActionRequiredVisualState e pickHighestPrecedenceVisualState priorizam ação do usuário', () => {
  const thinking = resolveAgentVisualState({ state: 'thinking' })
  const permission = resolveAgentVisualState({ state: 'waiting', needsPermission: true, agentName: 'Lumen' })
  const paused = resolveAgentVisualState({ state: 'thinking', paused: true })
  const error = resolveAgentVisualState({ state: 'idle', hasError: true })
  const stalled = resolveAgentVisualState({ state: 'thinking', stalled: true })

  assert.equal(isActionRequiredVisualState(thinking), false)
  assert.equal(isActionRequiredVisualState(paused), false)
  assert.equal(isActionRequiredVisualState(permission), true)
  assert.equal(isActionRequiredVisualState(error), true)
  assert.equal(isActionRequiredVisualState(stalled), true)

  assert.equal(pickHighestPrecedenceVisualState([thinking, permission])?.kind, 'permission')
  assert.equal(pickHighestPrecedenceVisualState([thinking, permission, paused])?.kind, 'paused')
  assert.equal(pickHighestPrecedenceVisualState([]), null)
})

test('resolveTurnStatusText garante texto único entre sidebar, conversa e barra sem encobrir Ainda pensando', () => {
  const base = 1_000_000

  // Pensando (< 30 s): usa stepLabel quando presente, ou "Pensando…" sem ele.
  const thinkingShort = resolveAgentVisualState({ state: 'thinking', since: base, now: base + 5_000 })
  assert.equal(resolveTurnStatusText(thinkingShort, t, { stepLabel: 'Analisando backlog' }), 'Analisando backlog')
  assert.equal(resolveTurnStatusText(thinkingShort, t, { stepLabel: '  ' }), t('visualStates.texts.thinking'))

  // Ainda pensando (>= 30 s): stepLabel NÃO encobre "Ainda pensando".
  const thinkingLong = resolveAgentVisualState({
    state: 'thinking',
    since: base,
    now: base + STILL_THINKING_THRESHOLD_MS,
  })
  assert.equal(resolveTurnStatusText(thinkingLong, t, { stepLabel: 'Analisando backlog' }), t('visualStates.texts.stillThinking'))

  // Ferramenta: texto do catálogo prevalece sobre stepLabel (mesmo texto nas 3 superfícies).
  const reading = resolveAgentVisualState({
    state: 'thinking',
    activeTool: { callId: 't1', name: 'read_file', category: 'read', target: 'src/ui/UiStateGlyph.vue', status: 'running' },
  })
  const expectedRead = t('visualStates.texts.reading', { target: 'UiStateGlyph.vue' })
  assert.equal(resolveTurnStatusText(reading, t, { stepLabel: 'Passo antigo' }), expectedRead)

  // Respondendo: texto do catálogo prevalece sobre stepLabel.
  const responding = resolveAgentVisualState({ state: 'thinking', hasPartialText: true })
  assert.equal(resolveTurnStatusText(responding, t, { stepLabel: 'Passo antigo' }), t('visualStates.texts.responding'))

  // Alta precedência: pausa, permissão e decisão nunca são encobertas por stepLabel.
  const paused = resolveAgentVisualState({ state: 'thinking', paused: true })
  assert.equal(resolveTurnStatusText(paused, t, { stepLabel: 'Passo antigo' }), t('visualStates.texts.paused'))
  const permission = resolveAgentVisualState({ state: 'waiting', needsPermission: true, agentName: 'Lumen' })
  assert.equal(
    resolveTurnStatusText(permission, t, { stepLabel: 'Passo antigo' }),
    t('visualStates.texts.asksPermission', { name: 'Lumen' }),
  )

  // Relógio anexado só em estados ativos em curso (thinking, responding, tool), nunca em paused/permission/sending/waiting.
  assert.equal(formatTurnLabelWithClock('Analisando backlog', thinkingShort, '0:12'), 'Analisando backlog 0:12')
  assert.equal(formatTurnLabelWithClock(expectedRead, reading, '0:12'), `${expectedRead} 0:12`)
  assert.equal(formatTurnLabelWithClock('Pausado · retome pela barra', paused, '0:12'), 'Pausado · retome pela barra')
  assert.equal(formatTurnLabelWithClock('Lumen pede permissão', permission, '0:12'), 'Lumen pede permissão')

  // pickPrimaryTurn escolhe o mesmo turno de maior precedência para sidebar e barra.
  const picked = pickPrimaryTurn([
    { key: '1:a', visualState: thinkingShort, stepLabel: 'Analisando backlog' },
    { key: '1:b', visualState: permission, stepLabel: 'Lumen pede permissão' },
  ])
  assert.equal(picked?.key, '1:b')
  assert.equal(picked?.stepLabel, 'Lumen pede permissão')
})

test('aviso ao leitor de tela não muda quando só o relógio de Travado? anda', () => {
  const stalledAt = (elapsed) => resolveAgentVisualState({ state: 'thinking', stalled: true, stalledElapsedMs: elapsed })
  const first = stalledAt(660_000)
  const next = stalledAt(661_000)
  assert.notEqual(formatVisualStateText(first, t), formatVisualStateText(next, t))
  assert.equal(announcementTextOf(first, 'Ember', t), `Ember: ${t('visualStates.labels.stall')}`)
  assert.equal(announcementTextOf(next, 'Ember', t), announcementTextOf(first, 'Ember', t))
})

test('nome do agente aparece uma única vez na barra, na dica e no aviso', () => {
  const agent = { id: 'ember', name: 'Ember' }
  const permission = resolveAgentVisualState({ state: 'waiting', needsPermission: true, agentName: 'Ember' })
  const thinking = resolveAgentVisualState({ state: 'thinking' })
  const barLine = (visual) => {
    const { status, detail } = workingCopy([agent], formatVisualStateText(visual, t), visual)
    return [status, detail].filter(Boolean).join(' · ')
  }

  for (const locale of ['pt-BR', 'en-US']) {
    i18n.global.locale.value = locale
    const asksPermission = t('visualStates.texts.asksPermission', { name: 'Ember' })
    assert.equal(barLine(permission), asksPermission)
    assert.equal(announcementTextOf(permission, 'Ember', t), asksPermission)
    assert.equal(barLine(thinking), `Ember · ${t('visualStates.texts.thinking')}`)
  }
  i18n.global.locale.value = 'pt-BR'
  assert.equal(withAgentName('Lumen', permission, 'Ember pede permissão', ': '), 'Lumen: Ember pede permissão')
})

test('barra que precisa do usuário usa o texto do resolvedor em permissão e em cada tipo de decisão', () => {
  const statusFor = (input) => needsYouCopy(resolveAgentVisualState({ state: 'waiting', ...input })).status
  assert.equal(statusFor({ needsPermission: true, agentName: 'Ember' }), 'Ember pede permissão')
  assert.equal(statusFor({ needsDecision: true, decisionKind: 'plano' }), 'Plano pronto para aprovar')
  assert.equal(statusFor({ needsDecision: true, decisionKind: 'revisao' }), 'Aguardando sua revisão')
  assert.equal(statusFor({ needsDecision: true, decisionKind: 'escolha' }), 'Precisa de você')
})

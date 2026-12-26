// E2E da Etapa 1 (109 modo econômico, 110 roteamento, 111 auto compact). Uso (via etapa1-rodar.sh): node e2e/etapa1.cdp.mjs <pre|run|report> <fake>
// App Tauri real com CLI falso: tudo passa pelos comandos que o front e a CLI usam.
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { readFileSync, existsSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createComposer, STORE } from './composer-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-etapa1'
const VOKIA_EVENT = 'vokia://event'
const WAIT_MS = 5000
const FACTS = 14
const COMPACT_TRIGGER = 24

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-etapa1',
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-etapa1.md',
  title: 'Etapa 1 · Economia, roteamento e auto compact',
  scriptName: 'etapa1.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/etapa1-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const composer = createComposer(cdp)
const FAKE_LOG = join(process.env.FAKE_CLAUDE_DIR ?? '', 'fake-log.jsonl')
const readCalls = () => (existsSync(FAKE_LOG) ? readFileSync(FAKE_LOG, 'utf8').split(String.fromCharCode(10)).filter((line) => line.trim()).map((line) => JSON.parse(line)) : [])
const optionOf = (call, name) => { const at = call.argv.indexOf(name); return at < 0 ? null : call.argv[at + 1] }
const { evaluate } = cdp

function verify(name, passed, observed) {
  const text = JSON.stringify(observed) ?? 'undefined'
  kit.check(`${name} → observado: ${text.length > 230 ? `${text.slice(0, 230)}…` : text}`, passed, observed)
}
const invoke = (command, args) =>
  evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args ?? {})}).then((v) => ({ ok: v }), (e) => ({ err: String(e) }))`)
const call = async (command, args) => {
  const result = await invoke(command, args)
  if ('err' in result) throw new Error(`${command}: ${result.err}`)
  return result.ok
}
const until = (read) => waitUntil(async () => ((await read()) ? true : null), WAIT_MS).then((found) => found ?? false)

async function run() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    const project = await selectBaseProject(evaluate)

    const initial = await call('get_economy_level')
    verify('109: o app nasce no nível Normal', initial.level === 'normal', initial)
    const economic = await call('set_economy_level', { level: 'economic' })
    verify('109: set_economy_level troca para Econômico e devolve o estado', economic.level === 'economic' && economic.engagedByAuto === false, economic)
    verify('109: o nível persiste na leitura seguinte', (await call('get_economy_level')).level === 'economic', null)
    const invalid = await invoke('set_economy_level', { level: 'turbo' })
    verify('109: nível inexistente é recusado (só Normal e Econômico existem)', 'err' in invalid, invalid)
    await call('set_economy_level', { level: 'normal' })
    verify('109: voltar ao Normal funciona', (await call('get_economy_level')).level === 'normal', null)

    await composer.installRequestLog()
    const before = readCalls().length
    await composer.sendText('olá, tudo bem?')
    await composer.waitReply?.()
    await sleep(1500)
    const normalCall = readCalls().slice(before).find((entry) => entry.message?.includes('olá'))
    await call('set_economy_level', { level: 'economic' })
    const mark = readCalls().length
    await composer.sendText('segunda mensagem no econômico')
    await composer.waitReply?.()
    await sleep(1500)
    const economicCall = readCalls().slice(mark).find((entry) => entry.message?.includes('segunda'))
    verify('109: o pedido chegou à CLI nos dois níveis', Boolean(normalCall && economicCall), { normal: normalCall?.argv, economic: economicCall?.argv })
    verify('109: no Econômico a CLI recebe esforço limitado (liderança no máximo médio)', ['low', 'medium', null].includes(optionOf(economicCall ?? { argv: [] }, '--effort')), optionOf(economicCall ?? { argv: [] }, '--effort'))
    await call('set_economy_level', { level: 'normal' })

    const setContext = (tokens) => writeFileSync(join(process.env.FAKE_CLAUDE_DIR, 'fake-config.json'), JSON.stringify({ context: { tokens, window: 100000 } }))
    const ask = async (text) => {
      await composer.sendText(text)
      await sleep(2500)
      return readCalls().filter((entry) => entry.message?.includes(text)).at(-1)
    }
    await call('set_setting', { key: 'auto_compact_percent', value: '70' })
    setContext(72000)
    const turnA = await ask('rotacao-A')
    const turnB = await ask('rotacao-B')
    const compactedNotice = await until(() => evaluate(`${STORE('feed')}.feed.some((entry) => entry.type === 'notice' && entry.text.includes('72000'))`))
    verify('111: o backend emitiu context-compacted de verdade e o feed mostra o aviso', compactedNotice, compactedNotice ? null : await evaluate(`${STORE('feed')}.feed.map((entry) => entry.type + ':' + (entry.text ?? '').slice(0, 40))`))
    setContext(1000)
    const turnC = await ask('rotacao-C')
    const turnD = await ask('rotacao-D')
    verify('111: o primeiro turno abre uma sessão e informa 72% de uso', Boolean(turnA?.session_id), turnA?.session_id)
    verify('111: passou de 70% da janela → o turno seguinte abre sessão nova', Boolean(turnB?.session_id) && turnB.session_id !== turnA?.session_id, { a: turnA?.session_id, b: turnB?.session_id })
    verify('111: o turno após a rotação leva o pacote de passagem (pedido maior que o texto digitado)', (turnB?.message?.length ?? 0) > 'rotacao-B'.length + 200, turnB?.message?.length)
    verify('111: com uso baixo, a sessão seguinte é reaproveitada (sem nova rotação)', turnD?.session_id === turnC?.session_id && Boolean(turnC?.session_id), { c: turnC?.session_id, d: turnD?.session_id })
    writeFileSync(join(process.env.FAKE_CLAUDE_DIR, 'fake-config.json'), '{}')

    const listing = await call('list_agents')
    const roster = Array.isArray(listing) ? listing : (listing.agents ?? listing.profiles ?? [])
    const ember = roster.find((entry) => (entry.id ?? entry.agent) === 'vexa') ?? roster.find((entry) => (entry.id ?? entry.agent) !== 'ember')
    const targetId = ember.id ?? ember.agent
    const draftOf = (model, reasoningEffort) => ({ name: ember.name, role: ember.role, avatar: ember.avatar, cli: ember.cli, model, modelTier: null, reasoningEffort, followDefaultLlm: false, fallback: ember.fallback ?? [], command: ember.command ?? '', title: ember.title ?? null, description: ember.description ?? null, chatColor: ember.chatColor ?? null, extraDirs: ember.extraDirs ?? [] })
    await call('update_agent', { id: targetId, draft: draftOf('opus', 'high') })
    const askAs = async (text, extra = {}) => { await call('send_request', { text, to: targetId, projectId: project.id, ...extra }); await sleep(1500); return readCalls().filter((entry) => entry.message?.includes(text)).at(-1) }
    await call('set_economy_level', { level: 'normal' })
    const normalOpus = await askAs('limite-normal')
    const defaults = await call('get_economy_config')
    verify('109: a configuração padrão do Econômico vem com teto intermediário e sem papel fixo', defaults.tierCap === 'intermediate' && defaults.maxParallel === 2 && Object.keys(defaults.agents).length === 0, defaults)
    const invalidConfig = await invoke('set_economy_config', { config: { ...defaults, maxParallel: 0 } })
    verify('109: configuração inválida (paralelismo 0) é recusada', 'err' in invalidConfig, invalidConfig)
    const badWorktree = await invoke('set_economy_config', { config: { ...defaults, worktreePolicy: 'sempre' } })
    verify('109: worktree "sempre" não é aceito como substituição do Econômico', 'err' in badWorktree, badWorktree)
    const configBasic = { ...defaults, tierCap: 'basic', effortCap: 'low', maxInstances: 1, worktreePolicy: 'nunca' }
    const saved = await call('set_economy_config', { config: configBasic })
    verify('109: a configuração é gravada e devolvida', saved.tierCap === 'basic' && saved.worktreePolicy === 'nunca' && (await call('get_economy_config')).maxInstances === 1, saved)
    await call('set_economy_level', { level: 'economic' })
    const economicCapped = await askAs('limite-economico')
    const modelOf = (entry) => optionOf(entry ?? { argv: [] }, '--model')
    verify('109: Normal respeita o modelo explícito do agente (opus)', modelOf(normalOpus) === 'opus', normalOpus?.argv)
    verify('109: Econômico rebaixa o mesmo agente ao teto configurado (básico/baixo)', modelOf(economicCapped) === 'haiku' && optionOf(economicCapped, '--effort') === 'low', economicCapped?.argv)
    await call('set_economy_config', { config: { ...configBasic, tierCap: 'intermediate', effortCap: 'medium' } })
    const midCap = await askAs('limite-intermediario')
    verify('109: com teto intermediário o agente em opus/high desce para sonnet/medium', modelOf(midCap) === 'sonnet' && optionOf(midCap, '--effort') === 'medium', midCap?.argv)
    await call('set_economy_config', { config: { ...configBasic, tierCap: 'intermediate', effortCap: 'medium', agents: { [targetId]: { exempt: true, tierCap: null, effortCap: null } } } })
    const exemptCall = await askAs('limite-isento')
    verify('109: agente isento do modo continua em opus/high', modelOf(exemptCall) === 'opus' && optionOf(exemptCall, '--effort') === 'high', exemptCall?.argv)
    await call('update_agent', { id: targetId, draft: draftOf('haiku', 'low') })
    await call('set_economy_config', { config: { ...configBasic, tierCap: 'intermediate', effortCap: 'medium' } })
    const cheapCall = await askAs('limite-barato')
    verify('109: agente já em haiku/low não sobe para o teto intermediário', modelOf(cheapCall) === 'haiku' && optionOf(cheapCall, '--effort') === 'low', cheapCall?.argv)
    await call('update_agent', { id: targetId, draft: draftOf('opus', 'high') })
    await call('set_economy_config', { config: defaults })
    await call('set_economy_level', { level: 'normal' })
    await call('update_agent', { id: targetId, draft: draftOf('sonnet', 'medium') })
    const makeCard = async (title, effort) => {
      const card = await call('create_backlog_item', { projectId: project.id, request: { title, description: title, origin: 'usuario', links: [] } })
      await call('set_item_effort', { projectId: project.id, itemId: card.id, effort })
      return card.id
    }
    const simpleCard = await makeCard('Ajuste pequeno de rotulo', 1)
    const complexCard = await makeCard('Refatoracao grande do modulo', 13)
    const simpleCall = await askAs('rota-simples', { itemId: simpleCard })
    const complexCall = await askAs('rota-complexa', { itemId: complexCard })
    const modelEffort = (entry) => `${optionOf(entry ?? { argv: [] }, '--model')}/${optionOf(entry ?? { argv: [] }, '--effort')}`
    const forced = await invoke('set_step_model', { projectId: project.id, itemId: simpleCard, agent: targetId, tier: 'advanced', effort: 'max' })
    verify('110: set_step_model aceita nível e esforço', 'ok' in forced, forced)
    const forcedCall = await askAs('rota-forcada', { itemId: simpleCard })
    verify('110: o esforço escolhido na etapa chega à CLI (opus/max, mesmo numa etapa simples)', modelEffort(forcedCall) === 'opus/max', modelEffort(forcedCall))
    const badEffort = await invoke('set_step_model', { projectId: project.id, itemId: simpleCard, agent: targetId, tier: null, effort: 'extremo' })
    verify('110: esforço inválido é recusado', 'err' in badEffort, badEffort)
    verify('110: a escolha fica gravada nas configurações (sobrevive a reinício)', Object.keys(JSON.parse((await call('get_settings')).step_overrides ?? '{}')).some((key) => key.includes(simpleCard)), null)
    await call('set_step_model', { projectId: project.id, itemId: simpleCard, agent: targetId, tier: null, effort: null })
    const backToAuto = await askAs('rota-automatica', { itemId: simpleCard })
    verify('110: com nível e esforço vazios a etapa volta ao roteamento automático (haiku/low)', modelEffort(backToAuto) === 'haiku/low', modelEffort(backToAuto))
    const plainCall = await askAs('rota-sem-card')
    verify('110: etapa simples (esforço 1) vai para Básico e esforço baixo', modelEffort(simpleCall) === 'haiku/low', modelEffort(simpleCall))
    verify('110: etapa complexa (esforço 13) vai para Avançado e esforço alto', modelEffort(complexCall) === 'opus/high', modelEffort(complexCall))
    verify('110: pedido sem card segue o modelo configurado no agente', modelEffort(plainCall) === 'sonnet/medium', modelEffort(plainCall))

    await call('update_agent', { id: targetId, draft: draftOf(ember.model, ember.reasoningEffort ?? null) })

    const advisor = roster.find((entry) => entry.id === 'advisor')
    verify('Advisor: aparece no elenco como embutido barato (Básico, seguindo o provedor principal) e com o avatar próprio', Boolean(advisor?.builtin) && advisor.avatar === 'advisor' && advisor.modelTier === 'basic' && advisor.followDefaultLlm === true, advisor)
    const orchestration = await call('get_orchestration')
    verify('Advisor: fica fora do mapa (nenhuma posição, como o Ember)', !JSON.stringify(orchestration.nodes ?? orchestration.placements ?? orchestration).includes('"advisor"'), null)
    const emberBefore = (await call('list_agents')).agents.find((entry) => entry.id === 'ember')
    const advisorEdit = await invoke('update_builtin_llm', { agent: 'advisor', cli: 'claude', modelTier: 'advanced', reasoningEffort: 'xhigh' })
    verify('Advisor: update_builtin_llm muda só o Advisor (opus, esforço xhigh preservado)', 'ok' in advisorEdit && advisorEdit.ok.id === 'advisor' && advisorEdit.ok.modelTier === 'advanced' && advisorEdit.ok.reasoningEffort === 'xhigh', advisorEdit)
    const afterEdit = (await call('list_agents')).agents
    verify('Advisor: o Ember continua intacto depois da edição', JSON.stringify(afterEdit.find((entry) => entry.id === 'ember')) === JSON.stringify(emberBefore), null)
    const wrongAgent = await invoke('update_builtin_llm', { agent: 'vexa', cli: 'claude' })
    verify('Advisor: update_builtin_llm recusa agente que não é embutido', 'err' in wrongAgent, wrongAgent)
    await call('update_builtin_llm', { agent: 'advisor', cli: 'claude', modelTier: 'basic' })

    const advisorDefault = await call('get_advisor_config')
    verify('Advisor: nasce desligado no padrão do app, barato nas tarefas leves', advisorDefault.defaults.mode === 'off' && advisorDefault.defaults.lightTier === 'basic' && Object.keys(advisorDefault.projects).length === 0, advisorDefault)
    const withProject = await call('set_advisor_config', { projectId: project.id, settings: { mode: 'auto', review: false } })
    verify('Advisor: ajuste do projeto vale só nele e herda o resto do padrão', withProject.projects[String(project.id)]?.mode === 'auto' && withProject.projects[String(project.id)]?.review === false && withProject.projects[String(project.id)]?.triage === true && withProject.defaults.mode === 'off', withProject)
    const badConsults = await invoke('set_advisor_config', { settings: { maxConsultsPerStep: 99 } })
    verify('Advisor: limite de consultas fora de 1 a 10 é recusado', 'err' in badConsults, badConsults)
    const noTarget = await invoke('set_advisor_config', {})
    verify('Advisor: pedido sem projeto e sem ajustes é recusado', 'err' in noTarget, noTarget)
    await evaluate(`${STORE('navigation')}.pendingSettingsSection = 'Advisor'; ${STORE('navigation')}.goTo('config')`)
    await sleep(1200)
    const editorShown = await evaluate(`Boolean(document.querySelector('[data-testid="advisor-config-editor"]')) && Boolean(document.querySelector('[data-testid="advisor-mode"]'))`)
    verify('Advisor: o editor aparece em Configurações › Advisor', editorShown === true, editorShown === true ? null : await evaluate(`location.href + ' | ' + document.body.innerText.slice(260, 1100)`))
    const reset = await call('set_advisor_config', { projectId: project.id })
    verify('Advisor: sem ajustes o projeto volta ao padrão', Object.keys(reset.projects).length === 0, reset)
    await evaluate(`${STORE('navigation')}.openConversation()`)

    const planLines = (executor) => ['#plano-pronto', 'Resumo do plano', '#estimativa ~4h', '#lote 1|Migrar os dados|~2h|Mover tabelas', '#lote 2|Ajustar rotulos|~1h|Trocar texto', `#roteiro 1|quem:${executor}`, `#roteiro 2|quem:${executor}`].join(String.fromCharCode(10))
    const verdictReply = ['#veredito escalar a migração mexe no banco', '#etapa 1|advanced|high|toca o banco de dados', '#etapa 2|-|low|só troca de texto'].join(String.fromCharCode(10))
    const queueAdvisorReply = () => writeFileSync(join(process.env.FAKE_CLAUDE_DIR, 'fake-config.json'), JSON.stringify({ script: [...Array(readCalls().length).fill(null), verdictReply] }))
    const approvePlan = (cardId, executor) => invoke('save_item_plan', { projectId: project.id, itemId: cardId, plan: { state: 'vinculado', proposal: planLines(executor), plan: { id: cardId, name: 'Plano do Advisor', meta: '~4h' } } })
    const advisorCalls = () => readCalls().filter((entry) => entry.message?.includes('Etapas do plano'))
    const stepOverrides = async () => JSON.parse((await call('get_settings')).step_overrides ?? '{}')
    const stageKey = (overrides, cardId, n) => Object.keys(overrides).find((key) => key.includes(`${cardId}.${n}|`))
    const waitFor = async (read) => { for (let i = 0; i < 40; i += 1) { const found = await read(); if (found) return found; await sleep(500) } return null }

    const feedEntries = () => evaluate(`${STORE('feed')}.feed.map((entry) => ({ type: entry.type, from: entry.from, to: entry.to, text: entry.text, channelId: entry.channelId ?? null, itemId: entry.itemId ?? null }))`)
    const repliesTo = async (marker) => (await feedEntries()).filter((entry) => entry.type === 'message' && entry.from === targetId && entry.to === 'user' && String(entry.text).length > 0)
    const generalMarker = 'canal-geral-resposta'
    await call('send_request', { text: generalMarker, to: targetId, projectId: project.id, channelId: 0 })
    const generalReply = await waitFor(async () => (await repliesTo()).filter((entry) => entry.channelId === 0).at(-1))
    verify('Canais: pedido feito em #geral é respondido em #geral (channelId 0), não só na conversa do agente', Boolean(generalReply), generalReply ?? (await feedEntries()).slice(-4))
    const channelStates = await evaluate(`${STORE('feed')}.stateChannel`)
    verify('Canais: terminado o turno, o canal de origem do agente é esquecido', !(targetId in (channelStates ?? {})), channelStates)

    await call('set_advisor_config', { projectId: project.id, settings: { mode: 'off' } })
    const offCard = await makeCard('Plano com Advisor desligado', 5)
    const callsBeforeOff = advisorCalls().length
    await approvePlan(offCard, targetId)
    await sleep(2500)
    verify('Advisor (desligado): aprovar o plano não consulta o Advisor nem grava ajuste', advisorCalls().length === callsBeforeOff && !stageKey(await stepOverrides(), offCard, 1), advisorCalls().length)

    await call('set_advisor_config', { projectId: project.id, settings: { mode: 'auto' } })
    const autoCard = await makeCard('Plano com Advisor automatico', 5)
    queueAdvisorReply()
    const approved = await approvePlan(autoCard, targetId)
    verify('Advisor: aprovar o plano continua devolvendo sucesso na hora', 'ok' in approved, approved)
    const autoCall = await waitFor(() => advisorCalls().at(-1))
    verify('Advisor (automático): a consulta usa o nível leve do Advisor (haiku)', modelOf(autoCall) === 'haiku', autoCall?.argv ?? await evaluate(`${STORE('feed')}.feed.filter((entry) => String(entry.text).includes('Advisor')).map((entry) => entry.text)`))
    const autoOverrides = await waitFor(async () => { const all = await stepOverrides(); return stageKey(all, autoCard, 1) ? all : null })
    const autoKey = autoOverrides ? stageKey(autoOverrides, autoCard, 1) : null
    verify('Advisor (automático): etapa 1 recebe avançado/alto, com origem advisor', autoKey !== null && autoOverrides[autoKey].tier === 'advanced' && autoOverrides[autoKey].effort === 'high' && autoOverrides[autoKey].source === 'advisor', autoOverrides && autoKey ? autoOverrides[autoKey] : null)
    const secondKey = autoOverrides ? stageKey(autoOverrides, autoCard, 2) : null
    verify('Advisor (automático): etapa 2 muda só o esforço (baixo), sem trocar o nível', secondKey !== null && autoOverrides[secondKey].tier === null && autoOverrides[secondKey].effort === 'low', secondKey ? autoOverrides[secondKey] : null)

    await call('set_advisor_config', { projectId: project.id, settings: { mode: 'ask' } })
    const askCard = await makeCard('Plano com Advisor perguntando', 5)
    const userStageId = autoKey.split('|')[1].replace(autoCard, askCard).replace(/\.1$/, '.2')
    await call('set_step_model', { projectId: project.id, itemId: userStageId, agent: targetId, tier: 'intermediate', effort: 'medium' })
    queueAdvisorReply()
    await approvePlan(askCard, targetId)
    const decisionFound = await waitFor(() => evaluate(`(() => { const found = ${STORE('decisions')}.pending.find((decision) => decision.title.includes('Ajustar o modelo')); return found ? { id: found.id } : null })()`))
    const decisionId = decisionFound?.id ?? null
    verify('Advisor (perguntar): a proposta abre uma decisão em vez de aplicar sozinha', decisionId !== null && !stageKey(await stepOverrides(), askCard, 1), decisionId ?? { feed: await evaluate(`${STORE('feed')}.feed.filter((entry) => String(entry.text).includes('Advisor')).map((entry) => entry.text)`), pending: await evaluate(`${STORE('decisions')}.pending.map((decision) => decision.title)`), calls: advisorCalls().length })
    const answered = await invoke('answer_decision', { id: decisionId, answer: 'Aplicar' })
    verify('Advisor (perguntar): responder Aplicar é aceito', 'ok' in answered, answered)
    const askOverrides = await stepOverrides()
    const askKey = stageKey(askOverrides, askCard, 1)
    verify('Advisor (perguntar): aceitar grava a etapa 1 como advisor-accepted (fura o teto)', askKey !== undefined && askOverrides[askKey].source === 'advisor-accepted' && askOverrides[askKey].tier === 'advanced', askKey ? askOverrides[askKey] : null)
    const userKey = stageKey(askOverrides, askCard, 2)
    verify('Advisor: a escolha do usuário na etapa 2 não é sobrescrita pela proposta', userKey !== undefined && askOverrides[userKey].source === 'user' && askOverrides[userKey].tier === 'intermediate', userKey ? askOverrides[userKey] : null)
    await call('set_advisor_config', { projectId: project.id })

    const helper = roster.find((entry) => (entry.id ?? entry.agent) !== 'ember' && (entry.id ?? entry.agent) !== targetId)
    const helperName = helper.name
    await evaluate(`(() => { window.__seen = {}; clearInterval(window.__watch); window.__watch = setInterval(() => { for (const entry of ${STORE('feed')}.feed) { if (entry.type === 'message' && !(entry.text in window.__seen)) window.__seen[entry.text] = Date.now() } }, 40) })()`)
    writeFileSync(join(process.env.FAKE_CLAUDE_DIR, 'fake-config.json'), JSON.stringify({ script: [...Array(readCalls().length).fill(null), `@${helperName}: tarefa-113-alfa`, 'resposta-113-ajudante', 'fim-113'] }))
    const before113 = readCalls().length
    await call('send_request', { text: 'orquestra-113', to: targetId, projectId: project.id })
    await sleep(6000)
    writeFileSync(join(process.env.FAKE_CLAUDE_DIR, 'fake-config.json'), '{}')
    const calls113 = readCalls().slice(before113)
    const seen = await evaluate('window.__seen')
    const [leaderCall, helperCall] = calls113
    const delegatedAt = seen['tarefa-113-alfa']
    const resultAt = seen['resposta-113-ajudante']
    const HANDOFF_BUDGET_MS = 2000
    verify('113: o líder delegou e a delegação apareceu no feed na hora (≤ 2 s após o fim do turno dele)', Boolean(leaderCall && delegatedAt) && delegatedAt - leaderCall.end <= HANDOFF_BUDGET_MS, { ms: delegatedAt - leaderCall?.end })
    verify('113: o ajudante começou em até 2 s depois do líder terminar (sem espera de ping)', Boolean(helperCall) && helperCall.start - leaderCall.end <= HANDOFF_BUDGET_MS, { ms: helperCall?.start - leaderCall?.end })
    verify('113: o resultado do ajudante chega ao feed em até 2 s depois que ele termina', Boolean(resultAt) && resultAt - helperCall.end <= HANDOFF_BUDGET_MS, { ms: resultAt - helperCall?.end })
    verify('113: enquanto esperava, o líder não consumiu nenhum turno (só 2 chamadas à CLI: líder e ajudante)', calls113.length === 2, calls113.length)

    const table = await call('get_routing_table')
    verify('110: tabela padrão traz pesquisa/simples em Básico e complexa em Avançado', table.research.tier === 'basic' && table.simple.tier === 'basic' && table.complex.tier === 'advanced' && table.standard.tier === null, table)
    const edited = { ...table, complex: { tier: 'intermediate', effort: 'medium' } }
    await call('set_routing_table', { table: edited })
    const reread = await call('get_routing_table')
    verify('110: a tabela editada é gravada e relida', reread.complex.tier === 'intermediate' && reread.complex.effort === 'medium', reread.complex)
    await call('set_routing_table', { table })

    await call('set_setting', { key: 'auto_compact_percent', value: '60' })
    verify('111: a porcentagem do auto compact é gravada', (await call('get_settings')).auto_compact_percent === '60', null)
    const badSetting = await invoke('set_setting', { key: 'auto_compact_percent', value: '55' })
    verify('111: porcentagem fora da lista é recusada', 'err' in badSetting, badSetting)
    await call('set_setting', { key: 'auto_compact_percent', value: '70' })

    for (let index = 0; index < FACTS; index += 1) {
      await call('memory_graph_save', {
        args: {
          projectId: project.id,
          fact: `Decisão ${index} sobre o módulo alfa${index}`,
          category: 'decisao',
          keywords: [`chaveum${index}`, `chavedois${index}`, `chavetres${index}`],
        },
      })
    }
    const full = await call('get_context_graph', { args: { projectId: project.id, compact: false } })
    verify(`111: grafo completo passa do gatilho (${COMPACT_TRIGGER}) e não traz grupos`, full.nodes.length > COMPACT_TRIGGER && (full.compaction?.groups ?? []).length === 0, full.nodes.length)
    const compact = await call('get_context_graph', { args: { projectId: project.id, compact: true } })
    const groups = compact.compaction.groups
    const members = groups.reduce((sum, group) => sum + group.members.length, 0)
    verify('111: compactado tem menos nós e grupos de cluster', compact.nodes.length < full.nodes.length && groups.length > 0, { before: full.nodes.length, after: compact.nodes.length })
    verify('111: nada se perde (nós mantidos + membros dos grupos − grupos = completo)', compact.nodes.length + members - groups.length === full.nodes.length, null)
    verify('111: os nós mais conectados de cada tipo continuam visíveis', compact.nodes.filter((node) => node.kind !== 'cluster').length >= 6, null)

    const query = await call('memory_graph_query', { args: { projectId: project.id, query: 'chaveum3', limit: 20, compact: true } })
    verify('111: consulta com foco mantém o foco e seus vizinhos fora dos grupos', query.nodes.some((node) => node.label.includes('chaveum3')), query.nodes.length)

    await evaluate(`window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: '${VOKIA_EVENT}', payload: ${JSON.stringify({ type: 'context-compacted', projectId: project.id, agent: 'ember', itemId: null, scope: 'session', beforeTokens: 71000, afterTokens: 4200 })} })`)
    await sleep(400)
    const noticed = await until(() => evaluate(`${STORE('feed')}.feed.some((entry) => entry.type === 'notice' && entry.text.includes('71000') && entry.text.includes('4200'))`))
    verify('111: o evento context-compacted vira aviso no feed com antes e depois', noticed, null)

    const economyUi = await evaluate(`(() => { const sel = document.querySelector('[data-testid="economy-mode-selector"]'); return sel ? sel.textContent : null })()`)
    verify('109: o seletor Normal/Econômico existe na barra', economyUi !== null, economyUi)
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') kit.resetDataDir()
else if (MODE === 'run') {
  await run().catch((error) => kit.check('execução do roteiro', false, error.stack))
} else if (MODE === 'report') kit.report()

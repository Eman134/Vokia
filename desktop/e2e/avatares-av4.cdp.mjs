// E2E da Etapa AV-4 (escolher e criar perfil de avatar) no app Tauri real. Uso (via avatares-av4-rodar.sh): node e2e/avatares-av4.cdp.mjs <pre|run|post|restore|report> <fase>
// Fases: criar, reinicio, invalidas, invalida-reinicio, falha-gravacao. O seletor abre pelo "+ Agente" do Mapa do time.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { DatabaseSync } from 'node:sqlite'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './composer-comum.mjs'
import { BUTTON_BY_TEXT, createMapDialog, DIALOG, HEADER_ADD, SHIFT } from './mapa-dialogo-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eav4'
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-av4'
const SETTING_KEY = 'avatar_profiles'
const SETTLE_MS = 400
const EVIDENCE_LIMIT = 230
const EMBEDDED_COUNT = 12
const PICKER = `${DIALOG} [role="radiogroup"]`
const NOTICE_JS = `(() => { const dialog = document.querySelector('${DIALOG}'); const notice = dialog && [...dialog.querySelectorAll('p.flex-1')].map((p) => p.textContent.trim()); return notice ?? [] })()`
const MSG = {
  invalidName: 'Nome inválido: use de 2 a 20 caracteres, com ao menos 2 letras ou dígitos.',
  inUse: 'Nome em uso: já existe um perfil com esse nome.',
  badFormat: 'Não foi possível ler os perfis de avatar salvos: formato inválido.',
  discarded: (count) => (count === 1 ? '1 perfil de avatar salvo inválido ignorado.' : `${count} perfis de avatar salvos inválidos ignorados.`),
}
const SIMULATED_BACKEND = process.env.AV4_SIMULA_BACKEND === '1'
const BROKEN_JSON = '{"version":1,"profiles":['
const VALID_ENTRY = { id: 'meu-robo', nome: 'Meu Robô', forma: 'gota', cor: 'verde-agua', expressao: 'curioso' }
const stored = (profiles, version = 1) => JSON.stringify({ version, profiles })
// O backend real só aceita JSON válido na chave; sem a simulação, a chave inválida que sobrevive ao reinício é um JSON válido de versão 2.
const persistedInvalid = () => (SIMULATED_BACKEND ? BROKEN_JSON : stored([VALID_ENTRY], 2))

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/evidencias-av4/RESULTADO-script.md',
  title: 'Etapa AV-4 · Escolher e criar perfil',
  scriptName: 'avatares-av4.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/avatares-av4-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, invoke, send, clickElement } = cdp
const { key, setField, prepare, openMap, openFrom, waitClosed, closeWithEscape, dialogOpen } = createMapDialog(cdp)
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)

function verify(name, passed, observed = '') {
  const text = JSON.stringify(observed)
  kit.check(`${name}${passed ? '' : ` → observado: ${text.length > EVIDENCE_LIMIT ? `${text.slice(0, EVIDENCE_LIMIT)}…` : text}`}`, passed, observed)
}
const profiles = (expression) => evaluate(`${STORE('avatarProfiles')}.${expression}`)
const settingValue = async () => (await invoke('get_settings')).ok?.[SETTING_KEY] ?? null
const setSetting = (value) => invoke('set_setting', { key: SETTING_KEY, value })
const gridIds = () => evaluate(`[...document.querySelectorAll('${PICKER} [role="radio"]')].map((radio) => radio.dataset.avatar)`)
const checkedId = () => evaluate(`document.querySelector('${PICKER} [role="radio"][aria-checked="true"]')?.dataset.avatar ?? null`)
const focusedId = () => evaluate(`document.activeElement?.dataset?.avatar ?? null`)
const notices = () => evaluate(NOTICE_JS)
const clickByLabel = (label) => clickElement(`document.querySelector('${DIALOG} [aria-label="${label}"]')`)
const segmentLabels = (groupLabel) => evaluate(`[...document.querySelectorAll('${DIALOG} [role="group"][aria-label="${groupLabel}"] button')].map((button) => button.textContent.trim())`)
const chooseSegment = (groupLabel, text) => clickElement(`[...document.querySelectorAll('${DIALOG} [role="group"][aria-label="${groupLabel}"] button')].find((button) => button.textContent.trim() === ${JSON.stringify(text)})`)
const saveButton = () => evaluate(`(() => { const b = [...document.querySelectorAll('${DIALOG} button')].find((button) => button.textContent.trim() === 'Salvar perfil'); return b ? { disabled: b.disabled } : null })()`)
const artOf = (id) => evaluate(`document.querySelector('${PICKER} [data-avatar="${id}"] svg g')?.innerHTML ?? null`)
const expectedArt = (profile) => evaluate(`import('/src/features/identities/avatarProfiles.ts').then((m) => m.renderAvatarArt(${JSON.stringify(profile)}))`)
const fallbackArt = (id) => evaluate(`import('/src/features/identities/avatarProfiles.ts').then((m) => m.renderAvatarArt(m.resolveAvatarProfile(${JSON.stringify(id)})))`)
const embeddedState = () => evaluate(`import('/src/features/identities/avatarProfiles.ts').then((m) => ({ count: m.AVATAR_PROFILES.length, ids: m.AVATAR_PROFILES.map((profile) => profile.id) }))`)
const NEW_PROFILE_BUTTON = `document.querySelector('${DIALOG} button[aria-label="Novo perfil"]')`
const openCreator = () => clickElement(NEW_PROFILE_BUTTON)
const saveProfile = () => clickElement(BUTTON_BY_TEXT(DIALOG, 'Salvar perfil'))
const nameField = (value) => setField(0, value, `${DIALOG} .rounded-control.border.p-3`)
const GRID_GAP_PX = 6
const plusSlot = () => evaluate(`(() => {
  const radios = [...document.querySelectorAll('${PICKER} [role="radio"]')]
  const last = radios.at(-1).getBoundingClientRect()
  const plus = ${NEW_PROFILE_BUTTON}
  const box = plus.getBoundingClientRect()
  const wrapped = box.left < last.right
  const first = radios[0].getBoundingClientRect()
  const nextSlot = wrapped
    ? Math.abs(box.left - first.left) < 1 && Math.round(box.top - last.bottom) === ${GRID_GAP_PX}
    : Math.abs(box.top - last.top) < 1 && Math.round(box.left - last.right) === ${GRID_GAP_PX}
  return { nextSlot, wrapped, sameSize: Math.abs(box.width - last.width) < 1.5 && Math.abs(box.height - last.height) < 1.5, outsideRadiogroup: !document.querySelector('${PICKER}').contains(plus), lastId: radios.at(-1).dataset.avatar }
})()`)
const TAB_PRESSES = 24
const CREATOR = `${DIALOG} .rounded-control.border.p-3`
const CREATOR_NAME_INPUT = `document.querySelector('${CREATOR} input')`
const creatorNameFocused = () => evaluate(`document.activeElement === ${CREATOR_NAME_INPUT}`)
const focusOnPlus = () => evaluate(`document.activeElement === ${NEW_PROFILE_BUTTON}`)
const clickCreatorCancel = () => clickElement(`[...document.querySelectorAll('${CREATOR} button')].find((button) => button.textContent.trim() === 'Cancelar')`)
const insideDialog = () => evaluate(`document.querySelector('${DIALOG}')?.contains(document.activeElement) ?? false`)
// Tab e Shift+Tab em volta inteira: o foco nunca sai do diálogo.
async function tabStaysInside() {
  const inside = []
  for (let press = 0; press < TAB_PRESSES; press += 1) {
    await key('Tab')
    inside.push(await insideDialog())
  }
  for (let press = 0; press < TAB_PRESSES; press += 1) {
    await key('Tab', SHIFT)
    inside.push(await insideDialog())
  }
  return inside.filter((value) => !value).length === 0
}
const waitNotice = (predicate) => waitUntil(async () => { const list = await notices(); return predicate(list) ? list : null }, 5000)

async function openDialog() {
  await openMap()
  await openFrom(HEADER_ADD)
}

async function criar() {
  await prepare()
  await openDialog()
  const ids = await gridIds()
  const newButton = await evaluate(`(() => { const button = ${NEW_PROFILE_BUTTON}; return button === null ? null : { text: button.textContent.trim(), dashed: button.className.includes('border-dashed') } })()`)
  verify('crit 1: a grade mostra os 12 embutidos e o quadrado tracejado com "+" (aria-label "Novo perfil")', ids.length === EMBEDDED_COUNT && newButton?.text === '+' && newButton.dashed, { count: ids.length, newButton, ids })
  const slot = await plusSlot()
  verify('o "+" fica no slot logo depois do último avatar (mesma linha com folga de 6 px, ou início da linha seguinte quando a anterior enche; mesmo tamanho; fora do radiogroup)', slot.nextSlot && slot.sameSize && slot.outsideRadiogroup, slot)
  verify('escolher um embutido: clicar em "vesper" o marca (aria-checked) e o foco/seleção seguem o clique', await (async () => { await clickByLabel('Vésper'); return (await checkedId()) === 'vesper' })(), await checkedId())
  await evaluate(`document.querySelector('${PICKER} [data-avatar="vesper"]').focus()`)
  await key('ArrowRight')
  verify('teclado: seta direita percorre os embutidos (vesper → quarzo)', (await checkedId()) === 'quarzo', await checkedId())

  // Criador.
  await openCreator()
  await sleep(SETTLE_MS)
  const focusInName = await evaluate(`document.activeElement?.tagName === 'INPUT' && document.activeElement.closest('.rounded-control.border.p-3') !== null`)
  verify('"Novo perfil" abre o criador com o foco no campo Nome do perfil', focusInName)
  verify('Salvar perfil fica desabilitado com o nome vazio', (await saveButton())?.disabled === true, await saveButton())
  verify('formas oferecidas: Gota e os três cristais; expressões da gota: Feliz, Curioso, Focado, Sonolento', same(await segmentLabels('Forma'), ['Gota', 'Cristal hexágono', 'Cristal losango', 'Cristal prisma']) && same(await segmentLabels('Expressão'), ['Feliz', 'Curioso', 'Focado', 'Sonolento']), { shapes: await segmentLabels('Forma'), expressions: await segmentLabels('Expressão') })
  await chooseSegment('Forma', 'Cristal prisma')
  await sleep(SETTLE_MS)
  verify('crit 7: cristal mostra só "Feliz"', same(await segmentLabels('Expressão'), ['Feliz']), await segmentLabels('Expressão'))
  await chooseSegment('Forma', 'Gota')
  await chooseSegment('Expressão', 'Curioso')
  await chooseSegment('Forma', 'Cristal losango')
  await chooseSegment('Forma', 'Gota')
  await sleep(SETTLE_MS)
  verify('crit 7: gota+curioso → cristal → gota: a expressão voltou a Feliz', same(await evaluate(`[...document.querySelectorAll('${DIALOG} [role="group"][aria-label="Expressão"] button')].filter((button) => button.getAttribute('aria-pressed') === 'true').map((button) => button.textContent.trim())`), ['Feliz']))

  // Esc no criador fecha só o criador.
  await nameField('Rascunho')
  await key('Escape')
  verify('Esc no criador fecha só o criador (o diálogo continua aberto) e o rascunho é descartado', (await dialogOpen()) && (await evaluate(`[...document.querySelectorAll('${DIALOG} button')].some((button) => button.textContent.trim() === 'Salvar perfil')`)) === false)
  verify('foco: depois do Esc no criador o foco volta ao botão "+"', await focusOnPlus(), await evaluate(`document.activeElement?.outerHTML.slice(0, 80)`))
  await openCreator()
  await nameField('Outro rascunho')
  await clickCreatorCancel()
  verify('foco: depois de "Cancelar" no criador o criador fecha e o foco volta ao botão "+"; o diálogo segue aberto', (await focusOnPlus()) && (await dialogOpen()) && (await evaluate(`document.querySelector('${CREATOR}') === null`)), await evaluate(`document.activeElement?.outerHTML.slice(0, 80)`))
  verify('foco: Tab e Shift+Tab (24 vezes cada) depois de fechar o criador nunca saem do diálogo', await tabStaysInside())
  await openCreator()
  verify('reabrir o criador: nome vazio', (await evaluate(`document.querySelector('${DIALOG} .rounded-control.border.p-3 input').value`)) === '')

  // Critério 6: nomes recusados, sem gravar.
  const refusals = [['LUME', MSG.inUse], ['Âmbar', MSG.inUse], [' ambar ', MSG.inUse], ['Lume!', MSG.inUse], ['A', MSG.invalidName], ['x'.repeat(21), MSG.invalidName], ['!!', MSG.invalidName], ['😀😀', MSG.invalidName]]
  for (const [name, message] of refusals) {
    await nameField(name)
    await saveProfile()
    const list = await waitNotice((items) => items.includes(message))
    verify(`crit 6: "${name.length > 24 ? `${name.slice(0, 3)}…(${name.length})` : name}" é recusado com o texto exato do contrato`, list !== null, await notices())
    verify(`crit 6: a recusa de "${name.slice(0, 6)}" não grava a chave nem mexe na grade`, (await settingValue()) === null && (await gridIds()).length === EMBEDDED_COUNT)
    await clickElement(`[...document.querySelectorAll('${DIALOG} button[aria-label="Fechar"]')].at(-1)`)
    await sleep(SETTLE_MS)
    verify(`foco: depois do "×" do aviso de erro do criador ("${name.slice(0, 6)}") o foco vai para o campo Nome do perfil e o aviso some`, (await creatorNameFocused()) && !(await notices()).includes(message), await evaluate(`document.activeElement?.outerHTML.slice(0, 90)`))
  }
  verify('foco: depois do "×" do aviso do criador, Tab e Shift+Tab (24 vezes cada) ficam dentro do diálogo', await tabStaysInside())
  await evaluate(`${CREATOR_NAME_INPUT}.focus()`)
  await key('Escape')
  verify('foco: depois do "×" do aviso do criador o Esc fecha só o criador (o diálogo segue aberto) e o foco volta ao "+"', (await dialogOpen()) && (await evaluate(`document.querySelector('${CREATOR}') === null`)) && (await focusOnPlus()), await evaluate(`document.activeElement?.outerHTML.slice(0, 90)`))
  await openCreator()
  await nameField('A')
  await saveProfile()
  await waitNotice((items) => items.includes(MSG.invalidName))
  await nameField('AB')
  const twoChars = await saveButton()
  verify('nome de 2 caracteres liberta o botão Salvar perfil', twoChars?.disabled === false, twoChars)
  await nameField('<b>x</b>')
  await saveProfile()
  const bold = await waitUntil(async () => ((await gridIds()).includes('b-x-b') ? true : null), 5000)
  verify('nome com <b> vira texto: o id é o slug "b-x-b" e o aria-label guarda "<b>x</b>" sem criar elemento <b> na grade', bold === true && (await evaluate(`document.querySelector('${PICKER} [data-avatar="b-x-b"]')?.getAttribute('aria-label')`)) === '<b>x</b>' && (await evaluate(`document.querySelector('${PICKER} b')`)) === null, await gridIds())
  verify('o perfil do nome "<b>x</b>" foi gravado na chave; a seguir a chave volta ao estado limpo', (await settingValue())?.includes('b-x-b') === true)
  await setSetting(stored([]))
  await evaluate(`${STORE('avatarProfiles')}.load()`)
  await sleep(SETTLE_MS)
  await closeWithEscape()
  await waitClosed()

  // Critério 2 e 3: Meu Robô.
  await openDialog()
  await openCreator()
  await nameField('Meu Robô')
  await chooseSegment('Forma', 'Gota')
  await clickByLabel('Verde-água')
  await chooseSegment('Expressão', 'Curioso')
  const preview = await evaluate(`document.querySelector('${DIALOG} svg[aria-label="Prévia do perfil"] g')?.innerHTML ?? null`)
  verify('a prévia mostra a arte da gota verde-água curiosa antes de salvar', preview === (await expectedArt(VALID_ENTRY)), preview?.length)
  await evaluate(`(() => { const button = [...document.querySelectorAll('${DIALOG} button')].find((candidate) => candidate.textContent.trim() === 'Salvar perfil'); button.click(); button.click() })()`)
  await waitUntil(async () => ((await gridIds()).includes('meu-robo') ? true : null), 5000)
  await sleep(SETTLE_MS)
  const grid = await gridIds()
  verify('crit 2 / dois cliques rápidos em Salvar: um perfil só ("meu-robo") na grade, depois dos 12 embutidos', grid.length === EMBEDDED_COUNT + 1 && grid.at(-1) === 'meu-robo' && grid.filter((id) => id === 'meu-robo').length === 1, grid)
  verify('crit 2: o perfil novo fica selecionado e com foco; o criador fecha', (await checkedId()) === 'meu-robo' && (await focusedId()) === 'meu-robo' && (await evaluate(`document.querySelector('${DIALOG} .rounded-control.border.p-3') === null`)), { checked: await checkedId(), focused: await focusedId() })
  const raw = await settingValue()
  const slotAfter = await plusSlot()
  verify('o "+" acompanha: depois do 13º item (meu-robo) ele continua no slot seguinte ao último avatar', slotAfter.lastId === 'meu-robo' && slotAfter.nextSlot && slotAfter.outsideRadiogroup, slotAfter)
  verify('crit 2: a chave avatar_profiles guarda {"version":1,"profiles":[meu-robo]} com id, nome, forma, cor e expressão', same(JSON.parse(raw ?? 'null'), { version: 1, profiles: [VALID_ENTRY] }), raw)
  verify('a arte do perfil na grade é a da gota verde-água curiosa (renderAvatarArt)', (await artOf('meu-robo')) === (await expectedArt(VALID_ENTRY)))
  verify('colisão com perfil do usuário: "MEU ROBÔ" e "Meu-Robo" são recusados como nome em uso', await (async () => {
    await openCreator()
    const results = []
    for (const name of ['MEU ROBÔ', 'Meu-Robo']) {
      await nameField(name)
      await saveProfile()
      results.push((await waitNotice((items) => items.includes(MSG.inUse))) !== null)
      await evaluate(`[...document.querySelectorAll('${DIALOG} button[aria-label="Fechar"]')].at(-1)?.click()`)
      await sleep(SETTLE_MS / 2)
    }
    await key('Escape')
    return results.every(Boolean)
  })())
  await evaluate(`document.querySelector('${PICKER} [data-avatar="meu-robo"]').focus()`)
  await key('ArrowLeft')
  await key('ArrowRight')
  verify('teclado: setas percorrem embutidos e perfil do usuário (ArrowRight do último embutido chega ao "meu-robo")', await (async () => { await evaluate(`document.querySelector('${PICKER} [data-avatar="selene-ouro"]').focus()`); await clickByLabel('Selene ouro'); await key('ArrowRight'); return (await checkedId()) === 'meu-robo' })(), await checkedId())

  // Criar o agente com o perfil.
  await setField(0, 'Bot')
  await setField(1, 'Robô')
  await clickByLabel('Meu Robô')
  await clickElement(BUTTON_BY_TEXT(DIALOG, 'Criar'))
  await waitClosed()
  await sleep(SETTLE_MS * 2)
  const listing = (await invoke('list_agents')).ok.agents
  const bot = listing.find((agent) => agent.id === 'bot')
  verify('crit 3: list_agents devolve o agente "Bot" com avatar "meu-robo"', bot?.avatar === 'meu-robo', bot)
  const robotArt = await expectedArt(VALID_ENTRY)
  const fallback = await fallbackArt('meu-robo')
  verify('o fallback por hash de "meu-robo" é outra arte (o teste distingue perfil de fallback)', fallback !== robotArt)
  const mapArt = await evaluate(`[...document.querySelectorAll('section[aria-label="Mapa"] svg[aria-label="Avatar de Bot"] g')].map((g) => g.innerHTML)`)
  verify('crit 3: o mapa mostra a arte da gota verde-água (não o fallback) para o Bot', mapArt.length === 1 && mapArt[0] === robotArt, mapArt.map((art) => art === fallback))
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await sleep(SETTLE_MS)
  const listArt = await evaluate(`[...document.querySelectorAll('aside svg[aria-label="Avatar de Bot"] g')].map((g) => g.innerHTML)`)
  verify('crit 3: a lista de agentes (Conversas) mostra a arte do perfil', listArt.length === 1 && listArt[0] === robotArt, listArt.map((art) => art === fallback))
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 })
  await evaluate(`(() => { const b = document.querySelector('form:has(input[role="combobox"])').getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`).then((point) => send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y }))
  await sleep(SETTLE_MS)
  await clickElement(`document.querySelector('form input[role="combobox"]')`)
  await send('Input.insertText', { text: '@b' })
  await sleep(SETTLE_MS)
  const menuArt = await evaluate(`[...document.querySelectorAll('[role="listbox"] svg[aria-label="Avatar de Bot"] g')].map((g) => g.innerHTML)`)
  verify('crit 3: o menu do @ mostra a arte do perfil para o Bot', menuArt.length === 1 && menuArt[0] === robotArt, menuArt.map((art) => art === fallback))
  await evaluate(`(() => { const i = document.querySelector('form input[role="combobox"]'); i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  const embedded = await embeddedState()
  verify('crit 5: AVATAR_PROFILES segue com 12 itens e sem "meu-robo"', embedded.count === EMBEDDED_COUNT && !embedded.ids.includes('meu-robo'), embedded)
}

async function reinicio() {
  await prepare()
  verify('crit 4: depois de reiniciar o app a chave avatar_profiles continua com o perfil', same(JSON.parse((await settingValue()) ?? 'null'), { version: 1, profiles: [VALID_ENTRY] }), await settingValue())
  await openDialog()
  const grid = await gridIds()
  verify('crit 4: o perfil "meu-robo" continua na grade (13 itens, depois dos embutidos)', grid.length === EMBEDDED_COUNT + 1 && grid.at(-1) === 'meu-robo', grid)
  verify('crit 4: o notice de leitura não aparece em dado válido', (await notices()).length === 0, await notices())
  await closeWithEscape()
  await waitClosed()
  const botArt = await evaluate(`[...document.querySelectorAll('section[aria-label="Mapa"] svg[aria-label="Avatar de Bot"] g')].map((g) => g.innerHTML)`)
  verify('crit 4: o agente Bot continua com a arte do perfil depois do reinício', botArt.length === 1 && botArt[0] === (await expectedArt(VALID_ENTRY)) && botArt[0] !== (await fallbackArt('meu-robo')), botArt.length)
  const embedded = await embeddedState()
  verify('crit 5: depois do reinício AVATAR_PROFILES ainda tem 12 itens', embedded.count === EMBEDDED_COUNT, embedded)

  // Perfil que sumiu da chave: o agente cai no fallback por hash, sem erro e com um aviso de console por id.
  await setSetting(stored([]))
  await evaluate(`${STORE('avatarProfiles')}.load()`)
  await sleep(SETTLE_MS * 2)
  const after = await evaluate(`[...document.querySelectorAll('section[aria-label="Mapa"] svg[aria-label="Avatar de Bot"] g')].map((g) => g.innerHTML)`)
  const warns = await evaluate(`window.__warns.filter((message) => message.includes('meu-robo'))`)
  verify('perfil apagado da chave: o Bot cai no fallback por hash (arte de fallback), sem erro e com 1 aviso de console', after.length === 1 && after[0] === (await fallbackArt('meu-robo')) && warns.length === 1, { warns: warns.length })
}

async function writeAndLoad(raw) {
  const saved = await setSetting(raw)
  if (saved.err !== undefined) throw new Error(`set_setting: ${JSON.stringify(saved.err)}`)
  await evaluate(`${STORE('avatarProfiles')}.load()`)
  await sleep(SETTLE_MS)
  return { notice: await profiles('loadNotice'), ids: await profiles('profiles.map((profile) => profile.id)') }
}

async function invalidas() {
  await prepare()
  await openDialog()
  const absent = { notice: await profiles('loadNotice'), ids: await profiles('profiles.map((profile) => profile.id)') }
  verify('chave ausente: lista vazia e sem aviso', absent.notice === null && absent.ids.length === 0, absent)
  const broken = BROKEN_JSON
  const cases = [
    ['JSON quebrado', broken, MSG.badFormat, []],
    ['version 2', stored([VALID_ENTRY], 2), MSG.badFormat, []],
    ['profiles como objeto', JSON.stringify({ version: 1, profiles: {} }), MSG.badFormat, []],
    ['valor que não é objeto (número)', '42', MSG.badFormat, []],
    ['cor com HTML (<img onerror>)', stored([{ ...VALID_ENTRY, cor: '<img src=x onerror=alert(1)>' }]), MSG.discarded(1), []],
    ['forma inexistente', stored([{ ...VALID_ENTRY, forma: 'dragao' }]), MSG.discarded(1), []],
    ['cristal com expressão curiosa', stored([{ ...VALID_ENTRY, forma: 'cristal-prisma' }]), MSG.discarded(1), []],
    ['id diferente do slug do nome', stored([{ ...VALID_ENTRY, id: 'outro' }]), MSG.discarded(1), []],
    ['id igual a embutido', stored([{ ...VALID_ENTRY, id: 'lume', nome: 'Lume' }]), MSG.discarded(1), []],
    ['entrada que não é objeto e campo que não é texto', stored(['x', { ...VALID_ENTRY, nome: 5 }]), MSG.discarded(2), []],
    ['nome de 21 caracteres', stored([{ ...VALID_ENTRY, nome: 'x'.repeat(21), id: 'x'.repeat(21) }]), MSG.discarded(1), []],
    ['entradas repetidas (a segunda é descartada)', stored([VALID_ENTRY, VALID_ENTRY]), MSG.discarded(1), ['meu-robo']],
    ['válida junto de inválidas: a válida sobrevive', stored([{ ...VALID_ENTRY, forma: 'dragao', id: 'dragao', nome: 'Dragao' }, VALID_ENTRY, { ...VALID_ENTRY, cor: 'x', id: 'zz', nome: 'Zz' }]), MSG.discarded(2), ['meu-robo']],
  ]
  if (!SIMULATED_BACKEND) {
    const refused = await setSetting(BROKEN_JSON)
    verify('backend real: JSON quebrado na chave avatar_profiles é recusado pelo set_setting e a chave não é gravada', typeof refused.err === 'string' && refused.err.includes('não aceita o valor') && (await settingValue()) === null, refused)
  }
  for (const [title, raw, expectedNotice, expectedIds] of cases.filter(([, raw]) => SIMULATED_BACKEND || raw !== BROKEN_JSON)) {
    const outcome = await writeAndLoad(raw)
    verify(`crit 8: ${title} → aviso "${expectedNotice.slice(0, 48)}…" e perfis ${JSON.stringify(expectedIds)}`, outcome.notice === expectedNotice && same(outcome.ids, expectedIds), outcome)
    verify(`crit 8: ${title}: a leitura não sobrescreve a chave`, (await settingValue()) === raw)
  }
  const grid = await gridIds()
  verify('crit 8: com válida e inválida a grade mostra os 12 embutidos mais a válida e o aviso está visível no diálogo', same(grid, [...(await embeddedState()).ids, 'meu-robo']) && (await notices()).some((text) => text.includes('inválidos ignorados')), { grid: grid.length, notices: await notices() })
  await evaluate(`[...document.querySelectorAll('${DIALOG} button[aria-label="Fechar"]')].at(0)?.click()`)
  await sleep(SETTLE_MS / 2)
  verify('o "×" do aviso de leitura o fecha', (await notices()).every((text) => !text.includes('inválidos ignorados')), await notices())
  const activeAvatar = await checkedId()
  verify('foco: depois do "×" do aviso de carga o foco volta ao avatar ativo (ou ao primeiro avatar) e Tab/Shift+Tab ficam no diálogo', (await evaluate(`document.activeElement?.dataset?.avatar ?? null`)) === (activeAvatar ?? (await gridIds())[0]) && (await tabStaysInside()), { active: await evaluate(`document.activeElement?.dataset?.avatar ?? null`), checked: activeAvatar })
  await evaluate(`document.querySelector('${PICKER} [data-avatar]').focus()`)
  await key('Escape')
  verify('foco: depois do "×" do aviso de carga o Esc fecha o diálogo', await waitClosed(), await dialogOpen())
  await openFrom(HEADER_ADD)
  await openCreator()
  await nameField('Mix Ok')
  await saveProfile()
  await waitUntil(async () => ((await gridIds()).includes('mix-ok') ? true : null), 5000)
  verify('entradas inválidas descartadas na leitura não impedem criar: a chave é regravada só com as válidas e o novo perfil', same(JSON.parse((await settingValue()) ?? 'null'), { version: 1, profiles: [VALID_ENTRY, { id: 'mix-ok', nome: 'Mix Ok', forma: 'gota', cor: 'azul', expressao: 'feliz' }] }), await settingValue())

  // fetchSettings falhando.
  await failCommand('get_settings', 'falha simulada de leitura')
  await evaluate(`${STORE('avatarProfiles')}.load()`)
  await sleep(SETTLE_MS)
  const unreadable = await profiles('loadNotice')
  verify('fetchSettings falhando: lista vazia e aviso "Não foi possível ler os perfis de avatar salvos: …"', typeof unreadable === 'string' && unreadable.startsWith('Não foi possível ler os perfis de avatar salvos: ') && (await profiles('profiles.length')) === 0, unreadable)
  await evaluate('window.__restoreFetch()')

  // Chave corrompida segue no disco para o reinício; o próximo create regrava só com as válidas (aceito).
  await setSetting(persistedInvalid())
  await closeWithEscape()
  await waitClosed()
}

async function invalidaReinicio() {
  await prepare()
  verify('chave inválida: o app abre e a chave continua exatamente como estava (sem sobrescrever na leitura)', (await settingValue()) === persistedInvalid(), await settingValue())
  await openDialog()
  const grid = await gridIds()
  verify('chave inválida depois do reinício: grade com só os 12 embutidos e aviso visível no diálogo', grid.length === EMBEDDED_COUNT && (await notices()).includes(MSG.badFormat), { grid: grid.length, notices: await notices() })
  await openCreator()
  await nameField('Novo Bom')
  await saveProfile()
  const refusal = await waitNotice((items) => items.filter((text) => text === MSG.badFormat).length >= 2)
  verify('leitura falhou (formato inválido): criar um perfil é recusado com a mensagem de leitura, sem sobrescrever a chave', refusal !== null && (await settingValue()) === persistedInvalid() && (await gridIds()).length === EMBEDDED_COUNT, { notices: await notices(), key: await settingValue() })
  await closeWithEscape()
  await waitClosed()
}

// JSON quebrado gravado direto no banco (o backend recusa gravá-lo pelo set_setting): a leitura falha e criar perfil é recusado.
async function leituraInvalida() {
  await prepare()
  await openDialog()
  verify('JSON quebrado no banco: o aviso de leitura aparece no diálogo e a grade tem só os 12 embutidos', (await notices()).includes(MSG.badFormat) && (await gridIds()).length === EMBEDDED_COUNT, { notices: await notices(), grid: (await gridIds()).length })
  await openCreator()
  await nameField('Novo Ruim')
  await saveProfile()
  const refusal = await waitNotice((items) => items.filter((text) => text === MSG.badFormat).length >= 2)
  verify('criar perfil com a leitura falhando é recusado com a mensagem de leitura (o criador mostra o mesmo texto do aviso)', refusal !== null, await notices())
  verify('a recusa não sobrescreve o valor salvo no banco (continua o JSON quebrado)', (await settingValue()) === BROKEN_JSON && (await gridIds()).length === EMBEDDED_COUNT, await settingValue())
  verify('Esc fecha só o criador e o foco volta ao "+"', await (async () => { await key('Escape'); return (await dialogOpen()) && (await focusOnPlus()) })())
  verify('Tab e Shift+Tab continuam dentro do diálogo', await tabStaysInside())
  await closeWithEscape()
  await waitClosed()
}

async function falhaGravacao() {
  await prepare()
  await openDialog()
  const before = await gridIds()
  await failCommand('set_setting', 'disco cheio simulado')
  await openCreator()
  await nameField('Sem Disco')
  await saveProfile()
  const list = await waitNotice((items) => items.some((text) => text.startsWith('Não foi possível salvar o perfil: ')))
  verify('saveSetting falhando: aviso "Não foi possível salvar o perfil: …" no criador', list !== null, await notices())
  verify('saveSetting falhando: a grade e a seleção ficam como estavam e o criador continua aberto com o nome', same(await gridIds(), before) && (await evaluate(`document.querySelector('${DIALOG} .rounded-control.border.p-3 input').value`)) === 'Sem Disco', await gridIds())
  await evaluate('window.__restoreFetch()')
  verify('saveSetting falhando: nada foi gravado na chave', (await settingValue()) === null, await settingValue())
  await saveProfile()
  const recovered = await waitUntil(async () => ((await gridIds()).includes('sem-disco') ? true : null), 5000)
  verify('depois que a gravação volta a funcionar o mesmo perfil é salvo', recovered === true && (await settingValue())?.includes('sem-disco') === true, await settingValue())
  await closeWithEscape()
  await waitClosed()
}

// O backend real só aceita as chaves de SETTINGS_SCHEMA (db.rs): "avatar_profiles" é recusada. A fase backend-real prova isso no app real;
// com AV4_SIMULA_BACKEND=1 as demais fases rodam com um backend de configurações simulado só para a chave avatar_profiles (valor guardado
// num arquivo do lado do Node, para sobreviver ao reinício do app), exercitando o front como ele ficaria com a chave aceita.
// O resultado dessas fases vale para o front, não para a persistência real.
const BINDING_SETTLE_MS = 1000
// O Tauri refaz por postMessage a chamada cuja requisição fetch falha; só uma resposta "error" do canal faz o invoke rejeitar.
const failCommand = (command, message) => evaluate(`(() => {
  const original = window.fetch.bind(window)
  window.__restoreFetch = () => { window.fetch = original }
  window.fetch = (input, init) => {
    const url = typeof input === 'string' ? input : input.url
    if (url.includes('${command}')) return Promise.resolve(new Response(JSON.stringify(${JSON.stringify(message)}), { headers: { 'Tauri-Response': 'error', 'content-type': 'application/json' } }))
    return original(input, init)
  }
})()`)
const SIMULATED_FILE = join(OUT_DIR, 'simulado-avatar_profiles.json')
const SIMULATED_BINDING = 'av4Store'
const simulatedScript = (initial) => `(() => {
  let simulated = ${JSON.stringify(initial)}
  const originalFetch = window.fetch.bind(window)
  const ok = (body) => new Response(JSON.stringify(body), { headers: { 'Tauri-Response': 'ok', 'content-type': 'application/json' } })
  const bodyOf = (init) => JSON.parse(typeof init?.body === 'string' ? init.body : new TextDecoder().decode(init.body))
  window.fetch = async (input, init) => {
    const url = typeof input === 'string' ? input : input.url
    if (url.includes('set_setting')) {
      const { key, value } = bodyOf(init)
      if (key === '${SETTING_KEY}') { simulated = value; window.${SIMULATED_BINDING}(value); return ok(null) }
    }
    if (url.includes('get_settings')) {
      const settings = await (await originalFetch(input, init)).json()
      return ok(simulated === null ? settings : { ...settings, ${SETTING_KEY}: simulated })
    }
    return originalFetch(input, init)
  }
})()`

const WARN_COLLECTOR_SCRIPT = `(() => {
  window.__warns = []
  const originalWarn = console.warn.bind(console)
  console.warn = (...args) => { window.__warns.push(args.join(' ')); originalWarn(...args) }
})()`

// Os scripts entram antes do app carregar (inclusive o fallback de avatar que acontece na partida), então a página recarrega uma vez.
async function installPageScripts() {
  const scripts = [WARN_COLLECTOR_SCRIPT]
  if (SIMULATED_BACKEND) {
    scripts.push(simulatedScript(existsSync(SIMULATED_FILE) ? readFileSync(SIMULATED_FILE, 'utf8') : null))
    await send('Runtime.enable')
    await send('Runtime.addBinding', { name: SIMULATED_BINDING })
    cdp.on('Runtime.bindingCalled', ({ name, payload }) => {
      if (name === SIMULATED_BINDING) writeFileSync(SIMULATED_FILE, payload)
    })
  }
  await send('Page.enable')
  for (const source of scripts) await send('Page.addScriptToEvaluateOnNewDocument', { source })
  await send('Page.reload')
  await sleep(SETTLE_MS * 5)
  await cdp.waitForAppMount()
}

async function backendReal() {
  await prepare()
  const direct = await setSetting(stored([VALID_ENTRY]))
  verify('backend real: set_setting aceita a chave avatar_profiles com JSON válido', direct.err === undefined, direct)
  await openDialog()
  await openCreator()
  await nameField('Meu Robô')
  await saveProfile()
  const list = await waitNotice((items) => items.some((text) => text.startsWith('Não foi possível salvar o perfil: ')))
  verify('backend real: criar o perfil "Meu Robô" pela tela grava e o perfil aparece na grade (crit 2)', (await gridIds()).includes('meu-robo') && (await settingValue()) !== null, { notices: list, grid: (await gridIds()).length })
  await closeWithEscape()
  await waitClosed()
}

const PHASES = { 'backend-real': backendReal, criar, reinicio, invalidas, 'invalida-reinicio': invalidaReinicio, 'leitura-invalida': leituraInvalida, 'falha-gravacao': falhaGravacao }
const FRESH_PHASES = new Set(['backend-real', 'criar', 'invalidas', 'falha-gravacao'])

function writeBrokenSetting() {
  const db = new DatabaseSync(kit.dbPath)
  try {
    db.prepare('INSERT INTO settings(key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value').run(SETTING_KEY, BROKEN_JSON)
  } finally {
    db.close()
  }
}

function pre() {
  mkdirSync(OUT_DIR, { recursive: true })
  if (PHASE === 'leitura-invalida') writeBrokenSetting()
  if (FRESH_PHASES.has(PHASE)) {
    kit.resetDataDir()
    rmSync(SIMULATED_FILE, { force: true })
  }
}

async function run() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await installPageScripts()
    await PHASES[PHASE]()
    if (SIMULATED_BACKEND) await sleep(BINDING_SETTLE_MS)
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') pre()
else if (MODE === 'run') await run().catch((error) => kit.check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()

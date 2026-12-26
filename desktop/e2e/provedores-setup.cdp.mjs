// E2E dos diálogos de configuração de provedores. Uso (via provedores-setup-rodar.sh): node e2e/provedores-setup.cdp.mjs
// App Tauri real e banco isolado: o provedor criado aqui é uma CLI inexistente, então o teste falha e o cadastro segue por "salvar assim mesmo".
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createInvoke, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 500
const TEST_TIMEOUT_MS = 20000
const SLOW_VERSION_MS = 9000
const SLOW_ID = 'e2e-lenta'
const PROVIDER_ID = 'e2e-fantasma'
const PROVIDER_LABEL = 'CLI Fantasma E2E'
const NEW_BASIC_MODEL = 'modelo-basico-e2e'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const PROVIDERS_JS = `${GLOBALS_JS}.$pinia._s.get('providers')`
const DIALOG = (id) => `document.querySelector('[data-testid=${id}]')`
const LIST_ITEM = (id) => `${DIALOG('provider-setup-dialog')}?.querySelector('[data-provider-id=${JSON.stringify(id)}]')`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-provedores-setup.md',
  title: 'Provedores · lista, cadastro, edição, remoção e idioma',
  scriptName: 'provedores-setup.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/provedores-setup-rodar.sh',
})
const { cdp, check, info, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp
const invoke = createInvoke(evaluate)

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const exists = (js) => evaluate(`Boolean(${js})`)
const focusedInside = (dialogId) => evaluate(`Boolean(${DIALOG(dialogId)}?.contains(document.activeElement))`)
const buttonIn = (scope, text) => `[...(${scope}?.querySelectorAll('button') ?? [])].find((b) => b.textContent.trim() === ${JSON.stringify(text)})`

async function pressEscape() {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await sleep(SETTLE_MS)
}

async function setValue(js, value) {
  await evaluate(`(() => { const el = ${js}; el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await sleep(SETTLE_MS / 2)
}

// A lista recarrega ao abrir (descoberta das CLIs); só depois dela o diálogo mostra linhas ou cai no cadastro.
async function openSetup(target) {
  await evaluate(`${PROVIDERS_JS}.openSetup(${target === undefined ? '' : JSON.stringify(target)})`)
  await sleep(SETTLE_MS)
  await waitUntil(() => evaluate(`!${PROVIDERS_JS}.loading`), TEST_TIMEOUT_MS)
  await sleep(SETTLE_MS)
}

async function checkListOpens() {
  await evaluate(`document.body.focus()`)
  await openSetup()
  check('abrir mostra a lista de provedores com o foco dentro do diálogo', (await exists(DIALOG('provider-setup-dialog'))) && (await focusedInside('provider-setup-dialog')))
  const rows = await evaluate(`${DIALOG('provider-setup-dialog')}.querySelectorAll('[data-provider-id]').length`)
  const transport = await evaluate(`${DIALOG('provider-setup-dialog')}.querySelector('[data-testid=provider-tool-transport]')?.textContent.trim() ?? null`)
  check('a lista traz os provedores e o transporte traduzido', rows > 0 && Boolean(transport), { rows, transport })
  await screenshot('provedores-lista')
}

// CLI cujo --version demora: a lista e o Cancelar respondem na hora e so depois a linha dela se completa.
async function checkSlowCliDoesNotBlock() {
  const dir = join(tmpdir(), `vokia-e2e-slow-llm-${process.pid}`)
  mkdirSync(dir, { recursive: true })
  const script = join(dir, 'slow.mjs').replaceAll('\\', '/')
  writeFileSync(script, `setTimeout(() => console.log('9.9.9-lenta'), ${SLOW_VERSION_MS})`)
  const config = { id: SLOW_ID, label: 'CLI Lenta', protocol: 'generic-cli', defaultCommand: `node ${script}`, defaultModel: 'm', tiers: { basic: 'm', intermediate: 'm', advanced: 'm' } }
  const row = `${PROVIDERS_JS}.providers.find((p) => p.id === '${SLOW_ID}')`
  try {
    await invoke('save_provider', { config })
    await waitUntil(() => exists(row), 3000)
    const pending = await evaluate(`({ checking: ${PROVIDERS_JS}.checkingStatus['${SLOW_ID}'], version: ${row}?.version ?? null })`)
    check('a lista aparece antes de a CLI lenta responder', pending.checking === true && pending.version === null, pending)
    const listMs = await evaluate(`(async () => { const t = performance.now(); await ${PROVIDERS_JS}.load(); return Math.round(performance.now() - t) })()`)
    check('recarregar durante a verificacao nao espera as CLIs', listMs < SLOW_VERSION_MS / 3, `${listMs} ms`)
    await evaluate(`${PROVIDERS_JS}.openSetup('${SLOW_ID}')`)
    await waitUntil(() => exists(DIALOG('provider-edit-dialog')), 2000)
    const startedAt = Date.now()
    await clickElement(buttonIn(DIALOG('provider-edit-dialog'), await translate('common.cancel')))
    const closed = await waitUntil(async () => !(await exists(DIALOG('provider-edit-dialog'))), 2000)
    const stillChecking = await evaluate(`${PROVIDERS_JS}.checkingStatus['${SLOW_ID}']`)
    check('Cancelar fecha na hora com a verificacao em andamento', closed && stillChecking === true, `${Date.now() - startedAt} ms`)
    check('a versao chega depois, sozinha', await waitUntil(() => evaluate(`${row}?.version === '9.9.9-lenta'`), SLOW_VERSION_MS * 3))
  } finally {
    await invoke('delete_provider', { id: SLOW_ID })
    await evaluate(`${PROVIDERS_JS}.load().then(() => true)`)
    rmSync(dir, { recursive: true, force: true })
  }
}

async function openAdvancedStep(labelKey) {
  if (await exists(DIALOG('setup-switch-advanced'))) await clickElement(DIALOG('setup-switch-advanced'))
  await sleep(SETTLE_MS / 2)
  const label = await translate(labelKey)
  await clickElement(`[...${DIALOG('provider-add-dialog')}.querySelectorAll('nav button')].find((b) => b.textContent.includes(${JSON.stringify(label)}))`)
  await sleep(SETTLE_MS / 2)
}

// CLI falsa num terminal de verdade: primeiro pede confianca na pasta (ignora o resto), depois aceita o prompt e grava o JSON.
const FAKE_CLI_SOURCE = `
import { appendFileSync, readFileSync, writeFileSync } from 'node:fs'
const args = process.argv.slice(2)
if (args.includes('--help')) { console.log('fake-llm: -p <prompt> --model <modelo>'); process.exit(0) }
if (args.includes('-p')) { console.log('OK'); process.exit(0) }
const log = (text) => appendFileSync(new URL('./fake-llm.log', import.meta.url), JSON.stringify(text) + '\\n')
let trusted = false, line = ''
process.stdin.setRawMode(true)
process.stdout.write('Fake LLM: confia nesta pasta? pressione y para continuar')
process.stdin.on('data', (chunk) => {
  const text = chunk.toString()
  log(text)
  if (!trusted) {
    if (text === 'y') { trusted = true; process.stdout.write('\\r\\nPasta liberada, digite o pedido:\\r\\n> ') }
    return
  }
  line += text
  process.stdout.write(text)
  if (!text.includes('\\r')) return
  const file = line.match(/VOKIA-SETUP\\.md/)?.[0]
  const instructions = readFileSync(file, 'utf8')
  const command = instructions.match(/"defaultCommand": "([^"]+)"/)[1]
  const config = { id: 'fake-llm', label: 'Fake LLM', protocol: 'generic-cli', defaultCommand: command, defaultModel: 'm2', models: ['m1', 'm2'],
    tiers: { basic: 'm1', intermediate: 'm2', advanced: 'm2' }, generic: { promptArgs: ['-p', '{prompt}'], promptViaStdin: false, modelFlag: '--model', jsonOutputArgs: [], textJsonPaths: [], errorJsonPaths: [], sandboxArgs: {} } }
  setTimeout(() => writeFileSync('vokia-provider.json', JSON.stringify(config)), 6000)
})
`

async function configureInTerminal() {
  const dir = join(tmpdir(), `vokia-e2e-fake-llm-${process.pid}`)
  mkdirSync(dir, { recursive: true })
  const script = join(dir, 'fake-llm.mjs').replaceAll('\\', '/')
  writeFileSync(script, FAKE_CLI_SOURCE)
  const status = () => evaluate(`${DIALOG('setup-terminal-status')}?.textContent.trim() ?? null`)
  const command = `node ${script}`
  try {
    await clickElement(DIALOG('setup-new-provider'))
    await sleep(SETTLE_MS)
    await screenshot('provedores-configurar')
    await setValue(`${DIALOG('provider-add-dialog')}.querySelector('input')`, 'cli-ausente-e2e')
    await clickElement(DIALOG('setup-configure-btn'))
    const refused = await waitUntil(() => evaluate(`${DIALOG('provider-add-dialog')}.textContent.includes('PATH')`), TEST_TIMEOUT_MS)
    check('comando ausente avisa e nao abre terminal', refused && !(await exists(DIALOG('setup-terminal'))))
    await setValue(`${DIALOG('provider-add-dialog')}.querySelector('input')`, command)
    await clickElement(DIALOG('setup-configure-btn'))
    const attention = await translate('providers.setup.statusAttention', { command })
    check('CLI que pede confirmacao segura o prompt e avisa o usuario', await waitUntil(async () => (await status()) === attention, 45000), await status())
    await screenshot('provedores-terminal-confirmacao')
    await evaluate(`${DIALOG('setup-terminal')}.querySelector('textarea').focus()`)
    await pressEscape()
    check('Esc no terminal vai para a CLI e nao fecha o dialogo', await exists(DIALOG('setup-terminal')))
    await send('Input.insertText', { text: 'y' })
    const waiting = await translate('providers.setup.statusWaiting', { command })
    check('respondida a confirmacao, o prompt e enviado sozinho', await waitUntil(async () => (await status()) === waiting, 30000), await status())
    await clickElement(DIALOG('setup-terminal-copy-prompt'))
    const copied = await translate('providers.setup.copied')
    check('copiar prompt confirma a copia', await waitUntil(() => evaluate(`${DIALOG('setup-terminal-copy-prompt')}?.textContent.trim() === ${JSON.stringify(copied)}`), 3000))
    await screenshot('provedores-terminal-prompt')
    const saved = await waitUntil(() => evaluate(`${PROVIDERS_JS}.providers.some((p) => p.id === 'fake-llm')`), TEST_TIMEOUT_MS)
    check('a configuracao gravada pela CLI e testada e salva sozinha', saved, await status())
    await sleep(SETTLE_MS * 2)
    const sessions = await invoke('pty_list')
    check('ao terminar, o terminal e encerrado e volta para a lista', (sessions.ok ?? []).length === 0 && (await exists(LIST_ITEM('fake-llm'))), sessions)
    await invoke('delete_provider', { id: 'fake-llm' })
    await evaluate(`${PROVIDERS_JS}.load().then(() => true)`)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

async function addProviderByJson() {
  await clickElement(DIALOG('setup-new-provider'))
  await sleep(SETTLE_MS)
  check('"novo provedor" troca a lista pelo cadastro', (await exists(DIALOG('provider-add-dialog'))) && !(await exists(DIALOG('provider-setup-dialog'))))
  await openAdvancedStep('providers.setup.stepJson')
  await setValue(DIALOG('setup-json-input'), '{"id": "sem-comando"}')
  await clickElement(DIALOG('setup-apply-json'))
  await sleep(SETTLE_MS)
  const missing = await evaluate(`${DIALOG('provider-add-dialog')}.querySelector('[role=alert]')?.textContent.trim() ?? null`)
  check('JSON sem id ou comando mostra o aviso traduzido', missing === (await translate('providers.setup.invalidJsonMissing')), missing)
  const config = { id: PROVIDER_ID, label: PROVIDER_LABEL, protocol: 'generic-cli', defaultCommand: 'vokia-cli-inexistente-e2e', tiers: { basic: 'b1', intermediate: 'i1', advanced: 'a1' } }
  await setValue(DIALOG('setup-json-input'), JSON.stringify(config))
  await clickElement(DIALOG('setup-apply-json'))
  await openAdvancedStep('providers.setup.stepModels')
  const fields = await evaluate(`[...${DIALOG('provider-add-dialog')}.querySelectorAll('input:not([type=checkbox])')].map((i) => i.value)`)
  check('aplicar o JSON preenche id, nome, comando e faixas', fields.includes(PROVIDER_ID) && fields.includes(PROVIDER_LABEL) && fields.includes('i1'), fields)
  await clickElement(DIALOG('setup-test-save-btn'))
  const tested = await waitUntil(() => exists(DIALOG('provider-test-result')), TEST_TIMEOUT_MS)
  const resultText = await evaluate(`${DIALOG('provider-test-result')}?.textContent.trim() ?? null`)
  check('testar a CLI inexistente falha e mostra o motivo', tested && (await evaluate(`${DIALOG('provider-test-result')}.className.includes('text-danger')`)), resultText)
  await screenshot('provedores-cadastro-falhou')
  await clickElement(buttonIn(DIALOG('provider-add-dialog'), await translate('providers.setup.saveAnyway')))
  await waitUntil(() => evaluate(`${PROVIDERS_JS}.providers.some((p) => p.id === ${JSON.stringify(PROVIDER_ID)})`), TEST_TIMEOUT_MS)
  await sleep(SETTLE_MS)
  check('"salvar assim mesmo" grava e volta para a lista com o provedor novo', (await exists(LIST_ITEM(PROVIDER_ID))) && !(await exists(DIALOG('provider-add-dialog'))))
}

async function editTiers() {
  await clickElement(`${LIST_ITEM(PROVIDER_ID)}.querySelectorAll('button')[1]`)
  await sleep(SETTLE_MS)
  const title = await evaluate(`${DIALOG('provider-edit-dialog')}?.querySelector('h3')?.textContent.trim() ?? null`)
  check('editar abre o diálogo com o nome do provedor e o foco dentro', title === (await translate('providers.setup.editTitle', { label: PROVIDER_LABEL })) && (await focusedInside('provider-edit-dialog')), title)
  await pressEscape()
  check('Esc na edição volta para a lista', !(await exists(DIALOG('provider-edit-dialog'))) && (await exists(DIALOG('provider-setup-dialog'))))
  await clickElement(`${LIST_ITEM(PROVIDER_ID)}.querySelectorAll('button')[1]`)
  await sleep(SETTLE_MS)
  await setValue(`${DIALOG('provider-edit-dialog')}.querySelector('[data-tier=basic] input, input[data-tier=basic]') ?? ${DIALOG('provider-edit-dialog')}.querySelector('input')`, NEW_BASIC_MODEL)
  await clickElement(DIALOG('provider-edit-save'))
  await sleep(SETTLE_MS)
  const askedToApply = await exists(DIALOG('provider-apply-tiers-dialog'))
  info('confirmação das faixas', { askedToApply })
  check('trocar a faixa com agentes no elenco pergunta se eles seguem o novo modelo', askedToApply)
  await pressEscape()
  check('Esc fecha só a pergunta e mantém a edição aberta', !(await exists(DIALOG('provider-apply-tiers-dialog'))) && (await exists(DIALOG('provider-edit-dialog'))))
  await clickElement(DIALOG('provider-edit-save'))
  await sleep(SETTLE_MS)
  await clickElement(buttonIn(DIALOG('provider-apply-tiers-dialog'), await translate('providers.setup.applyTiersNo')))
  await waitUntil(() => evaluate(`${PROVIDERS_JS}.providers.find((p) => p.id === ${JSON.stringify(PROVIDER_ID)})?.tiers.basic === ${JSON.stringify(NEW_BASIC_MODEL)}`), TEST_TIMEOUT_MS)
  const saved = await invoke('list_providers')
  const stored = (saved.ok ?? []).find?.((p) => (p.config ?? p).id === PROVIDER_ID)
  info('provedor salvo', stored ?? saved)
  check('"só o provedor" grava a faixa nova e volta para a lista', (await evaluate(`${PROVIDERS_JS}.providers.find((p) => p.id === ${JSON.stringify(PROVIDER_ID)})?.tiers.basic`)) === NEW_BASIC_MODEL && (await exists(DIALOG('provider-setup-dialog'))))
}

async function openDirect() {
  await pressEscape()
  check('Esc na lista fecha a configuração', !(await exists(DIALOG('provider-setup-dialog'))))
  await openSetup(PROVIDER_LABEL.toUpperCase())
  check('abrir direto pelo nome (sem diferenciar maiúsculas) cai na edição sem a lista', (await exists(DIALOG('provider-edit-dialog'))) && !(await exists(DIALOG('provider-setup-dialog'))))
  await pressEscape()
  check('fechar a edição aberta direto fecha tudo', !(await evaluate(`${PROVIDERS_JS}.setupOpen`)))
  await openSetup('cli-que-nao-existe-e2e')
  const prefilled = await evaluate(`[...(${DIALOG('provider-add-dialog')}?.querySelectorAll('input') ?? [])].map((i) => i.value)`)
  check('nome desconhecido abre o cadastro já preenchido', prefilled.includes('cli-que-nao-existe-e2e'), prefilled)
  await pressEscape()
}

async function removeProvider() {
  await openSetup()
  await clickElement(`${LIST_ITEM(PROVIDER_ID)}.querySelectorAll('button')[2]`)
  await sleep(SETTLE_MS)
  check('remover pede confirmação com o nome do provedor', (await evaluate(`${DIALOG('provider-remove-dialog')}?.querySelector('h3')?.textContent ?? ''`)).includes(PROVIDER_LABEL))
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  const cancel = await evaluate(`${DIALOG('provider-remove-dialog')}?.querySelectorAll('button')[0]?.textContent.trim() ?? null`)
  check('a confirmação troca de idioma aberta', cancel === (await translate('common.cancel')) && cancel !== null, cancel)
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
  await clickElement(buttonIn(DIALOG('provider-remove-dialog'), await translate('providers.remove')))
  await waitUntil(() => evaluate(`!${PROVIDERS_JS}.providers.some((p) => p.id === ${JSON.stringify(PROVIDER_ID)})`), TEST_TIMEOUT_MS)
  await sleep(SETTLE_MS)
  check('confirmar remove o provedor e volta para a lista', !(await exists(LIST_ITEM(PROVIDER_ID))) && (await exists(DIALOG('provider-setup-dialog'))))
  await pressEscape()
}

await cdp.connect()
await cdp.waitForAppMount()
await viewport(1440, 960)
await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
await selectBaseProject(evaluate, { composer: false })
await waitUntil(() => evaluate(`${GLOBALS_JS}.$pinia._s.get('roster')?.load?.().then(() => true)`), TEST_TIMEOUT_MS)

await checkSlowCliDoesNotBlock()
await checkListOpens()
await configureInTerminal()
await addProviderByJson()
await editTiers()
await openDirect()
await removeProvider()

const errors = await evaluate('window.__errs')
check('sem exceções não tratadas no WebView', errors.length === 0, errors)

cdp.close()
process.exit(run.report())

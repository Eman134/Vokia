// E2E de soltar conteúdo externo na página de artefatos. Uso (via artefatos-soltar-rodar.sh): node e2e/artefatos-soltar.cdp.mjs
// App Tauri real; o arraste é o do navegador (Input.dispatchDragEvent), não um evento sintético de JS.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const LOAD_TIMEOUT_MS = 10000
const IMPORT_TIMEOUT_MS = 45000
const TRIAGE_TIMEOUT_MS = 60000
const DROP_POINT = { x: 600, y: 420 }
const COPY_OPERATION = 1
const PUBLIC_URL = 'https://example.com/'
// O leitor recusa endereços internos: serve de página que não dá para extrair, sem depender de um site fora do ar.
const UNREADABLE_URL = 'http://127.0.0.1:9/relatorio'
const ACTIVE_MODEL = 'sonnet'
const DROPPED_TEXT = '# Ideias da reunião\nTrocar o cache por um índice local.'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const TESTID = (id) => `document.querySelector('[data-testid=${id}]')`

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-artefatos-soltar.md',
  title: 'Artefatos · soltar links, arquivos e texto, com triagem do agente',
  scriptName: 'artefatos-soltar.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/artefatos-soltar-rodar.sh',
})
const { cdp, check, navigate, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const translate = (key, params = {}) => evaluate(`${GLOBALS_JS}.$t(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const exists = (id) => evaluate(`Boolean(${TESTID(id)})`)
const appears = (id, timeout = LOAD_TIMEOUT_MS) => waitUntil(() => exists(id), timeout)
const vanishes = (id, timeout = LOAD_TIMEOUT_MS) => waitUntil(async () => !(await exists(id)), timeout)
const current = () => evaluate(`${STORE_JS('artifacts')}.current && JSON.parse(JSON.stringify(${STORE_JS('artifacts')}.current))`)
const artifactCount = () => evaluate(`${STORE_JS('artifacts')}.documents.length`)

const linkData = (url) => ({ items: [{ mimeType: 'text/uri-list', data: url }, { mimeType: 'text/plain', data: url }], dragOperationsMask: COPY_OPERATION })
const textData = (text) => ({ items: [{ mimeType: 'text/plain', data: text }], dragOperationsMask: COPY_OPERATION })
const fileData = (...files) => ({ items: [], files, dragOperationsMask: COPY_OPERATION })
const drag = (type, data) => send('Input.dispatchDragEvent', { type, ...DROP_POINT, data })

async function hover(data) {
  await drag('dragEnter', data)
  await drag('dragOver', data)
}

async function dropContent(data) {
  await hover(data)
  await drag('drop', data)
}

async function pressEscape() {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
}

async function confirmDrop() {
  await clickElement(TESTID('artifact-drop-confirm'))
  return vanishes('artifact-drop-review', IMPORT_TIMEOUT_MS)
}

const triageIsOn = () => evaluate(`${TESTID('artifact-drop-triage')}.getAttribute('aria-checked') === 'true'`)

async function backToList() {
  await clickElement(TESTID('artifacts-back'))
  await appears('artifacts-new')
}

async function checkOverlay() {
  await hover(linkData(PUBLIC_URL))
  const shown = await appears('artifact-drop-overlay')
  const overlay = shown && (await evaluate(`(() => {
    const el = ${TESTID('artifact-drop-overlay')}
    const card = el.firstElementChild.getBoundingClientRect()
    return { blur: getComputedStyle(el).backdropFilter, icon: Boolean(el.querySelector('svg')),
      off: Math.abs(card.left + card.width / 2 - innerWidth / 2) + Math.abs(card.top + card.height / 2 - innerHeight / 2) }
  })()`))
  check('arrastar um link desfoca a tela e centraliza o alvo com o ícone', shown && overlay.blur.includes('blur') && overlay.icon && overlay.off < 4, overlay)
  await screenshot('01-arrastando')
  // O dragCancel do CDP não emite o dragleave que o sistema manda quando o cursor sai da janela.
  await evaluate(`document.body.dispatchEvent(new DragEvent('dragleave', { bubbles: true }))`)
  check('sair da janela durante o arraste devolve a página', await vanishes('artifact-drop-overlay'))
}

async function checkEscape() {
  const before = await artifactCount()
  await dropContent(linkData(PUBLIC_URL))
  await appears('artifact-drop-review')
  await pressEscape()
  check('Esc fecha a revisão sem criar nada', (await vanishes('artifact-drop-review')) && (await artifactCount()) === before)
}

async function checkReadableLink() {
  await dropContent(linkData(PUBLIC_URL))
  await appears('artifact-drop-review')
  check('link já vem com a triagem ligada', await triageIsOn())
  check('a revisão mantém a tela desfocada', await evaluate(`getComputedStyle(${TESTID('artifact-drop-review')}.parentElement).backdropFilter.includes('blur')`))
  await screenshot('02-revisao-link')
  await confirmDrop()
  await appears('artifact-link-source')
  const link = await current()
  check('link vira artefato com o conteúdo da página', link?.kind === 'link' && link.sourceUrl === PUBLIC_URL && link.title === 'Example Domain' && link.body.length > 0, link)
  const triaged = await waitUntil(async () => (await current())?.tabs?.length === 2, TRIAGE_TIMEOUT_MS)
  const after = await current()
  check('a triagem do agente entra numa aba própria', triaged && after.tabs[1].body.trim() !== '' && after.tabs[0].body === link.body, { tabs: after?.tabs, motivo: await evaluate(`${TESTID('artifact-triage-error')}?.textContent ?? null`) })
  const label = after?.tabs?.[1]?.title
  await evaluate(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})?.click()`)
  await sleep(500)
  await screenshot('03-aba-do-agente')
  await backToList()
}

async function checkUnreadableLink() {
  const before = await artifactCount()
  await dropContent(linkData(UNREADABLE_URL))
  await appears('artifact-drop-review')
  await confirmDrop()
  const warned = await appears('artifact-link-extraction-error')
  const link = await current()
  check('página ilegível guarda o link e avisa', warned && link.sourceUrl === UNREADABLE_URL && Boolean(link.extractionError), link)
  check('sem conteúdo, a triagem não é oferecida', !(await exists('artifact-triage')))
  await clickElement(TESTID('artifact-link-retry'))
  await sleep(1500)
  check('tentar de novo relê e mantém o motivo se falhar outra vez', (await exists('artifact-link-extraction-error')) && (await artifactCount()) === before + 1)
  await screenshot('04-link-sem-conteudo')
  await backToList()
}

async function checkFiles(folder) {
  const names = ['notas.md', 'dados.csv']
  const paths = names.map((name) => join(folder, name))
  writeFileSync(paths[0], '# Notas\nconteudo solto')
  writeFileSync(paths[1], 'a,b\n1,2')
  const before = await artifactCount()
  await dropContent(fileData(...paths))
  await appears('artifact-drop-review')
  check('arquivo vem com a triagem desligada', !(await triageIsOn()))
  await screenshot('05-revisao-arquivos')
  await confirmDrop()
  const summaries = await evaluate(`${STORE_JS('artifacts')}.documents.filter((d) => d.kind === 'arquivo').map((d) => ({ title: d.title, filePath: d.filePath }))`)
  check('vários arquivos viram artefatos copiados para o Vokia', (await artifactCount()) === before + 2 && names.every((name) => summaries.some((s) => s.title === name && !s.filePath.startsWith(folder))), summaries)
}

const dropError = () => evaluate(`${TESTID('artifact-drop-error')}?.textContent.trim() ?? ''`)

async function checkRefusedFiles(folder) {
  const empty = join(folder, 'vazio.txt')
  const directory = join(folder, 'uma-pasta')
  const image = join(folder, 'foto.png')
  writeFileSync(empty, '')
  mkdirSync(directory)
  writeFileSync(image, 'png')
  const reasons = []
  for (const path of [empty, directory]) {
    await dropContent(fileData(path))
    await appears('artifact-drop-review')
    await clickElement(TESTID('artifact-drop-confirm'))
    await appears('artifact-drop-error')
    reasons.push(await dropError())
    await pressEscape()
    await vanishes('artifact-drop-review')
  }
  check('arquivo vazio e pasta mostram o motivo', reasons[0].includes('vazio') && reasons[1].includes('pasta'), reasons)
  await dropContent(fileData(image))
  await appears('artifact-drop-review')
  check('imagem não oferece triagem', !(await exists('artifact-drop-triage')))
  await pressEscape()
  await vanishes('artifact-drop-review')
}

async function checkKnownLinkFromOpenArtifact(folder) {
  const before = await artifactCount()
  await dropContent(linkData(UNREADABLE_URL))
  await appears('artifact-drop-review')
  await confirmDrop()
  await appears('artifact-link-source')
  check('link repetido abre o que já existe', (await artifactCount()) === before)
  const attachment = join(folder, 'para-a-barra.txt')
  writeFileSync(attachment, 'x')
  await dropContent(fileData(attachment))
  await sleep(1000)
  check('com artefato aberto, arquivo segue para a barra', !(await exists('artifact-drop-review')) && (await artifactCount()) === before)
  await dropContent(linkData(PUBLIC_URL))
  const reviewed = await appears('artifact-drop-review')
  const known = await evaluate(`${TESTID('artifact-drop-review')}?.innerText.includes(${JSON.stringify(await translate('artifacts.drop.known'))})`)
  check('com artefato aberto, link abre a revisão e diz que já está salvo', reviewed && known)
  await screenshot('07-link-conhecido')
  await pressEscape()
  await vanishes('artifact-drop-review')
  await clickElement(TESTID('artifact-inline-edit'))
  await appears('artifact-inline-textarea')
  await dropContent(linkData(PUBLIC_URL))
  await sleep(500)
  check('com rascunho aberto, soltar um link não o descarta', !(await exists('artifact-drop-review')) && (await exists('artifact-inline-textarea')))
  await clickElement(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(await translate('common.cancel'))})`)
  await backToList()
}

async function checkText() {
  await dropContent(textData(DROPPED_TEXT))
  await appears('artifact-drop-review')
  await confirmDrop()
  await appears('artifacts-back')
  await waitUntil(async () => Boolean(await current()), LOAD_TIMEOUT_MS)
  const document = await current()
  check('texto solto vira documento com a primeira linha de título', document?.kind === 'documento' && document.title === 'Ideias da reunião' && document.body === DROPPED_TEXT, document)
  await backToList()
}

async function dropTextWithTriage(title) {
  await dropContent(textData(`${title}\nconteudo de terceiros`))
  await appears('artifact-drop-review')
  if (!(await triageIsOn())) await clickElement(TESTID('artifact-drop-triage'))
  await confirmDrop()
  await appears('artifacts-back')
}

const hasAgentTab = () => waitUntil(async () => (await current())?.tabs?.length === 2, TRIAGE_TIMEOUT_MS)

async function accepted(command, args) {
  const { ok, err } = await cdp.invoke(command, args)
  if (err !== undefined) throw new Error(`${command}: ${JSON.stringify(err)}`)
  return ok
}

async function checkOpenProvider(folder) {
  const script = join(folder, 'cli-propria.mjs')
  const label = 'CLI sem trava'
  writeFileSync(script, `process.stdin.resume(); process.stdin.on('end', () => console.log('Resumo da CLI própria.'))`)
  const base = (await accepted('list_providers')).find((provider) => provider.id === 'claude')
  const generic = { promptArgs: [], promptViaStdin: true, modelFlag: null, dirFlag: null, jsonOutputArgs: [], textJsonPaths: [], errorJsonPaths: [], sandboxArgs: {} }
  const config = { ...base, id: 'cli-propria', label, protocol: 'generic-cli', defaultCommand: `node '${script}'`, generic, builtinSeed: false }
  await accepted('save_provider', { config })
  await accepted('set_active_llm', { cli: config.id, model: ACTIVE_MODEL })

  await dropTextWithTriage('Primeira recusa')
  check('provedor sem trava pede confirmação antes de triar', (await appears('artifact-triage-consent')) && (await evaluate(`${TESTID('artifact-triage-consent')}.innerText.includes(${JSON.stringify(label)})`)))
  await screenshot('08-aviso-de-risco')
  await clickElement(TESTID('artifact-triage-consent-cancel'))
  await vanishes('artifact-triage-consent')
  await sleep(1500)
  check('recusar não tria', (await current())?.tabs?.length !== 2)
  await backToList()

  await dropTextWithTriage('Aceito uma vez')
  await appears('artifact-triage-consent')
  await clickElement(TESTID('artifact-triage-consent-remember'))
  await clickElement(TESTID('artifact-triage-consent-accept'))
  check('aceitar tria com o provedor escolhido', (await hasAgentTab()) && (await current()).tabs[1].body.includes('CLI própria'), await current())
  await backToList()

  await dropTextWithTriage('Lembrado')
  check('escolha lembrada não pergunta de novo', (await hasAgentTab()) && !(await exists('artifact-triage-consent')))
  await backToList()

  await accepted('set_setting', { key: 'artifact_triage_open', value: 'false' })
  await evaluate(`${STORE_JS('navigation')}.openSettingsSection('Permissões')`)
  check('Configurações mostra a permissão e ela volta a perguntar', (await appears('artifact-triage-open-switch')) && (await evaluate(`${TESTID('artifact-triage-open-switch')}.getAttribute('aria-checked') === 'false'`)))
  await evaluate(`${TESTID('artifact-triage-open-switch')}.scrollIntoView({ block: 'center' })`)
  await screenshot('09-permissao')
  await evaluate(`${STORE_JS('navigation')}.closeSettings()`)

  await evaluate(`${STORE_JS('providers')}.openSetup(${JSON.stringify(config.id)})`)
  await appears('provider-isolated-args')
  await evaluate(`(() => { const input = ${TESTID('provider-isolated-args')}; const field = input.querySelector('input') ?? input; field.value = '--sem-ferramentas --pasta "a b"'; field.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await sleep(300)
  await screenshot('10-argumentos')
  await clickElement(TESTID('provider-edit-save'))
  await vanishes('provider-edit-dialog')
  const saved = (await accepted('list_providers')).find((provider) => provider.id === config.id)
  check('a edição do provedor guarda os argumentos que desligam as ferramentas', JSON.stringify(saved.generic.sandboxArgs.isolated) === JSON.stringify(['--sem-ferramentas', '--pasta', 'a b']), saved.generic)
  await dropTextWithTriage('Com trava')
  check('CLI com a trava configurada tria sem perguntar', (await hasAgentTab()) && !(await exists('artifact-triage-consent')))
  await backToList()
}

async function checkOtherPages(folder) {
  const name = 'anexo-da-conversa.txt'
  writeFileSync(join(folder, name), 'anexo')
  await run.openConversation()
  await sleep(1000)
  await dropContent(fileData(join(folder, name)))
  const attached = await waitUntil(() => evaluate(`document.body.innerText.includes(${JSON.stringify(name)})`), LOAD_TIMEOUT_MS)
  check('na conversa, soltar arquivo continua anexando', attached && !(await exists('artifact-drop-overlay')))
  await screenshot('06-conversa')
}

const folder = mkdtempSync(join(tmpdir(), 'vokia-e2e-soltar-'))
const repo = createGitRepo('vokia-e2e-soltar-repo-', { 'README.md': 'base' })
let exitCode = 1
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1280, 860)
  await selectFolderProject(evaluate, { name: 'Soltar E2E', folder: repo, storeJs: STORE_JS })
  await cdp.invoke('set_active_llm', { cli: 'claude', model: ACTIVE_MODEL })
  await dismissCornerOverlays(evaluate)
  await navigate('canvas')
  await appears('artifacts-new')
  await screenshot('00-vazio')
  check('textos traduzidos', (await translate('artifacts.drop.title')) !== 'artifacts.drop.title')
  for (const scenario of [checkOverlay, checkEscape, checkReadableLink, checkUnreadableLink, () => checkFiles(folder), () => checkRefusedFiles(folder), checkText, () => checkKnownLinkFromOpenArtifact(folder), () => checkOpenProvider(folder), () => checkOtherPages(folder)]) await scenario()
} catch (error) {
  check('roteiro sem exceção', false, String(error))
  await screenshot('99-erro').catch(() => {})
} finally {
  exitCode = run.report()
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
  rmSync(repo, { recursive: true, force: true })
}
process.exit(exitCode)

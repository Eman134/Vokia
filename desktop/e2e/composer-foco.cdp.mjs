// E2E do item 106 (foco do composer ao trocar de modo). Uso (via composer-foco-rodar.sh):
//   node e2e/composer-foco.cdp.mjs <pre|run|report> <fake>
// App Tauri real: a barra troca o input pelo textarea ao passar de 90 caracteres e volta ao apagar.
import { createCdp, selectBaseProject } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createComposer } from './composer-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-composer-foco'
const ULTRA_CHARS = 90
const BASE_TEXT = 'a'.repeat(ULTRA_CHARS - 5)
const INSERT_AT = 10
const PASTE = 'b'.repeat(10)
const TYPED = 'Z'
const COMPOSER_FIELD = 'form [role="combobox"]'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-composer-foco',
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-composer-foco.md',
  title: 'Item 106 · Foco do composer ao trocar de modo',
  scriptName: 'composer-foco.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/composer-foco-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate } = cdp
const composer = createComposer(cdp)

function verify(name, passed, observed) {
  const text = JSON.stringify(observed) ?? 'undefined'
  kit.check(`${name} → observado: ${text.length > 230 ? `${text.slice(0, 230)}…` : text}`, passed, observed)
}

const fieldState = () =>
  evaluate(`(() => {
    const field = document.querySelector('${COMPOSER_FIELD}')
    return { tag: field?.tagName, focused: document.activeElement === field, start: field?.selectionStart, end: field?.selectionEnd, length: field?.value.length, value: field?.value }
  })()`)
const placeCaret = (start, end) => evaluate(`document.querySelector('${COMPOSER_FIELD}').setSelectionRange(${start}, ${end})`)

async function run() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await selectBaseProject(evaluate)
    await composer.installRequestLog()
    await composer.focus()
    await composer.clear()
    await composer.type(BASE_TEXT)
    const before = await fieldState()
    verify('antes da troca: o campo é o input da barra, com foco', before.tag === 'INPUT' && before.focused && before.length === BASE_TEXT.length, before)

    await placeCaret(INSERT_AT, INSERT_AT)
    await composer.type(PASTE)
    const grown = await fieldState()
    verify('passou do limiar: virou textarea, ainda com foco', grown.tag === 'TEXTAREA' && grown.focused, grown)
    verify('passou do limiar: o cursor ficou logo depois do trecho inserido', grown.start === INSERT_AT + PASTE.length && grown.end === grown.start, grown)

    await composer.type(TYPED)
    const typed = await fieldState()
    verify('continua digitando sem clicar de novo, no mesmo ponto do texto', typed.value.slice(INSERT_AT + PASTE.length, INSERT_AT + PASTE.length + 1) === TYPED && typed.focused, typed)

    const selectFrom = 3
    const selectTo = 12
    await placeCaret(selectFrom, selectTo)
    await composer.press('Backspace')
    const shrunk = await fieldState()
    verify('apagar abaixo do limiar volta ao input, com foco e o cursor no ponto do corte', shrunk.tag === 'INPUT' && shrunk.focused && shrunk.start === selectFrom && shrunk.end === selectFrom, shrunk)
    const errors = await composer.errors()
    verify('sem exceções não tratadas no WebView', errors.length === 0, errors)
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') kit.resetDataDir()
else if (MODE === 'run') {
  await run().catch((error) => kit.check('execução do roteiro', false, error.stack))
} else if (MODE === 'report') kit.report()

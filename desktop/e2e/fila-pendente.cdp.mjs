// E2E da mensagem pendente (estilo t3code): com a instância ocupada a mensagem fica como prévia na conversa,
// "Enviar agora" fura a fila e a pendente sai sozinha quando a instância libera. Uso via fila-pendente-rodar.sh.
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-fila-pendente'
const HOLD_SECONDS = 12
const TURN_TIMEOUT_MS = 60000
const UI_TIMEOUT_MS = 8000
const FIRST = `demore ${HOLD_SECONDS}s primeiro turno`
const STEERED = 'pendente que vai agora'
const AUTO = 'pendente que sai sozinha'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-fila-pendente',
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-fila-pendente.md',
  title: 'Mensagem pendente na conversa',
  scriptName: 'fila-pendente.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/fila-pendente-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, send, clickElement } = cdp
const FAKE_LOG = join(process.env.FAKE_CLAUDE_DIR ?? '', 'fake-log.jsonl')
const delivered = (text) =>
  existsSync(FAKE_LOG) && readFileSync(FAKE_LOG, 'utf8').split('\n').filter(Boolean).some((line) => JSON.parse(line).message?.includes(text))
const pendingTexts = () =>
  evaluate(`[...document.querySelectorAll('[data-testid="queued-entry"] p')].map((p) => p.textContent.trim())`)
const until = (read, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await read()) ? true : null), timeout).then((found) => found ?? false)

async function shot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(process.env.PERSIST_OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function run() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    const project = await selectBaseProject(evaluate)
    const agent = await evaluate(`${STORE('roster')}.agents.map((a) => a.id).find((id) => id !== 'ember')`)
    await evaluate(`${STORE('feed')}.showScreen({ kind: 'agent', agent: ${JSON.stringify(agent)} })`)
    const sendText = (text) =>
      evaluate(`${STORE('requests')}.send(${JSON.stringify(text)}, ${JSON.stringify(agent)}, { projectId: ${project.id}, userAuthored: true })`)

    await sendText(FIRST)
    const busy = await until(() => evaluate(`['sending', 'thinking'].includes(${STORE('feed')}.activity['${project.id}:${agent}'])`))
    kit.check(`o agente ${agent} fica ocupado com o primeiro turno`, busy, agent)

    await sendText(STEERED)
    await sendText(AUTO)
    const shown = await until(async () => (await pendingTexts()).length === 2)
    kit.check('as duas mensagens aparecem como prévia pendente na conversa', shown, await pendingTexts())
    kit.check('nenhuma pendente chegou ao agente enquanto ele trabalha', !delivered(STEERED) && !delivered(AUTO), null)
    const tag = await evaluate(`document.querySelector('[data-testid="queued-entry"]')?.innerText ?? ''`)
    kit.check('a prévia mostra Pendente e o destino', tag.includes('Pendente') && tag.includes('Para'), tag)
    await shot('1-pendentes')

    await clickElement(`[...document.querySelectorAll('[data-testid="queued-entry"]')].find((e) => e.innerText.includes(${JSON.stringify(STEERED)}))?.querySelector('[data-testid="queued-send-now"]')`)
    const left = await until(async () => !(await pendingTexts()).includes(STEERED))
    kit.check('Enviar agora tira a mensagem da prévia', left, await pendingTexts())
    const persisted = await evaluate(`window.__TAURI_INTERNALS__.invoke('list_queued_requests')`)
    kit.check('Enviar agora apaga a mensagem da fila persistida', !persisted.some((row) => row.text === STEERED), persisted.map((row) => row.text))
    kit.check('a outra pendente continua esperando', (await pendingTexts()).includes(AUTO), await pendingTexts())
    await shot('2-depois-de-enviar-agora')

    const steeredFirst = await until(() => delivered(STEERED), TURN_TIMEOUT_MS)
    kit.check('a mensagem enviada agora chega ao agente (CLI falso sem steer: vira o próximo pedido)', steeredFirst, null)
    kit.check('ela chega antes da pendente que esperou', steeredFirst && !delivered(AUTO), null)

    const autoSent = await until(() => delivered(AUTO), TURN_TIMEOUT_MS)
    kit.check('a pendente sai sozinha quando a instância libera', autoSent, null)
    kit.check('a prévia some depois do envio', (await pendingTexts()).length === 0, await pendingTexts())
    await sleep(500)
    await shot('3-fila-vazia')
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') kit.resetDataDir()
else if (MODE === 'run') await run().catch((error) => kit.check('roteiro sem exceção', false, String(error?.stack ?? error)))
else if (MODE === 'report') kit.report()

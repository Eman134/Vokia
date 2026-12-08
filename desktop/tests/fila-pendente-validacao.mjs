// Formas de falha cobertas:
// 1. instância ocupada e a mensagem é despachada mesmo assim, sumindo na fila interna do backend;
// 2. a instância libera e a mensagem pendente fica presa;
// 3. "Enviar agora" não chega com steer, ou a mensagem continua na fila e no banco;
// 4. mensagem para outro agente (menção) espera atrás do agente ocupado.
// Execução: cd desktop && node --test tests/fila-pendente-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const PROJECT_ID = 1
const calls = []
const busy = new Set()
let nextId = 1

function handle(command, args) {
  switch (command) {
    case 'request_target':
      return { agent: args.args.to, busy: busy.has(args.args.to) }
    case 'enqueue_queued_request':
      return { id: nextId++ }
    case 'send_request':
      return 'queued'
    case 'list_queued_requests':
    case 'list_agent_pauses':
      return []
    case 'check_connection':
      return true
    default:
      return null
  }
}

globalThis.window = globalThis
globalThis.__TAURI_INTERNALS__ = {
  invoke: async (command, args) => {
    calls.push({ command, args })
    return handle(command, args)
  },
  transformCallback: () => 0,
  unregisterCallback: () => {},
}
globalThis.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} }

const jiti = createJiti(import.meta.url)
const { createPinia, setActivePinia } = jiti('pinia')
setActivePinia(createPinia())
const { useRequests } = jiti('../src/features/team/useRequests.ts')
const { useFeed } = jiti('../src/features/team/useFeed.ts')
const { useConnection } = jiti('../src/features/team/useConnection.ts')

const requests = useRequests()
const feed = useFeed()
feed.pausesLoaded = true
useConnection().confirmOnline = async () => true
await requests.load()

const settle = () => new Promise((resolve) => setTimeout(resolve, 20))
const sentTo = (agent) => calls.filter((call) => call.command === 'send_request' && call.args.to === agent)

test('instância ocupada: a mensagem fica pendente e não vai ao backend', async () => {
  busy.add('vexa')
  await requests.send('ajuste o login', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await settle()

  assert.equal(sentTo('vexa').length, 0)
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 1)
})

test('menção a outro agente livre não espera o ocupado', async () => {
  await requests.send('revise o ajuste', 'sentry', { projectId: PROJECT_ID, userAuthored: true })
  await settle()

  assert.equal(sentTo('sentry').length, 1)
  assert.equal(requests.queuedFor('sentry', PROJECT_ID).length, 0)
})

test('instância libera: a pendente sai sozinha, sem steer', async () => {
  busy.delete('vexa')
  feed.activity[`${PROJECT_ID}:vexa`] = 'idle'
  await settle()

  const [sent] = sentTo('vexa')
  assert.equal(sent?.args.text, 'ajuste o login')
  assert.equal(sent?.args.steer, false)
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 0)
})

test('enviar agora fura a fila com steer e apaga do banco', async () => {
  busy.add('vexa')
  await requests.send('na verdade, só o botão', 'vexa', { projectId: PROJECT_ID, userAuthored: true })
  await settle()
  const [pending] = requests.queuedFor('vexa', PROJECT_ID)
  assert.ok(pending)

  requests.sendNow(pending.id)
  await settle()

  const steered = sentTo('vexa').find((call) => call.args.text === 'na verdade, só o botão')
  assert.equal(steered?.args.steer, true)
  assert.equal(steered?.args.userAuthored, true)
  assert.equal(requests.queuedFor('vexa', PROJECT_ID).length, 0)
  assert.ok(calls.some((call) => call.command === 'remove_queued_request' && call.args.id === pending.id))
})

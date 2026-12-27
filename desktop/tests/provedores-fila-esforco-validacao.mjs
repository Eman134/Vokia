// Garante que:
// 1. trocar o principal e o backup juntos não devolve o backup antigo, mesmo com a releitura disparada pelo backend;
// 2. o esforço gravado por nível é o que o controle mostra;
// 3. o prompt de configuração não é digitado duas vezes numa CLI lenta.
// Execução: cd desktop && node --import ./tests/setup-locale.mjs --test tests/provedores-fila-esforco-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const settings = {}
const typed = []
let onPrimarySaved = async () => {}

globalThis.window = globalThis
globalThis.__TAURI_INTERNALS__ = {
  invoke: async (command, args) => {
    if (command === 'get_settings') return { ...settings }
    if (command === 'list_temporary_overrides') return []
    if (command === 'pty_write') return void typed.push(JSON.stringify(args))
    if (command === 'set_active_llm') {
      settings.active_llm = JSON.stringify(args.target ?? args.config ?? args)
      await onPrimarySaved()
      return args.target ?? args.config ?? args
    }
    if (args?.key !== undefined) settings[args.key] = args.value
    return null
  },
  transformCallback: () => 0,
  unregisterCallback: () => {},
}

const jiti = createJiti(import.meta.url)
const { createPinia, setActivePinia } = jiti('pinia')
const { useActiveLlm } = jiti('../src/features/providers/useActiveLlm.ts')
const { resolvedTierEfforts } = jiti('../src/features/providers/catalog/tierEffort.ts')
const { PromptDelivery } = jiti('../src/features/providers/setup/promptDelivery.ts')

test('a releitura provocada pelo principal não devolve o backup antigo', async () => {
  settings.active_llm = JSON.stringify({ cli: 'codex', modelTier: 'intermediate' })
  settings.llm_fallback = JSON.stringify({ enabled: true, cooldownSecs: 300, chain: [{ cli: 'claude' }] })
  setActivePinia(createPinia())
  const store = useActiveLlm()
  await store.load()
  // O backend emite `providers-changed` ao gravar o principal, e a releitura termina quando quiser.
  let reload
  onPrimarySaved = async () => {
    const snapshot = { ...settings }
    reload = new Promise((resolve) => setTimeout(resolve, 20)).then(async () => {
      const latest = { ...settings }
      Object.assign(settings, snapshot)
      const loading = store.load()
      Object.assign(settings, latest)
      await loading
    })
  }

  await store.saveQueue(['claude', 'codex'])
  await reload

  assert.equal(store.active.cli, 'claude')
  assert.deepEqual(store.fallback.chain, [{ cli: 'codex' }])
})

const provider = (tierEfforts, effort) => ({
  id: 'teste',
  models: ['rapido', 'forte'],
  defaultModel: 'forte',
  tiers: { basic: 'rapido', intermediate: 'forte', advanced: 'forte' },
  tierEfforts,
  effort,
})
const RULES = {
  mode: 'flag',
  levels: ['low', 'medium', 'high', 'max'],
  applyToAllModels: false,
  modelRules: [{ pattern: 'rapido', levels: ['low', 'medium'] }, { pattern: 'forte', levels: ['low', 'medium', 'high', 'max'] }],
}

test('esforço que o modelo novo não aceita é trocado pelo exibido', () => {
  assert.deepEqual(resolvedTierEfforts(provider({ basic: 'max', advanced: 'max' }, RULES)), {
    basic: 'medium',
    intermediate: 'medium',
    advanced: 'max',
  })
})

test('sem níveis conhecidos, a escolha guardada é mantida', () => {
  assert.deepEqual(resolvedTierEfforts(provider({ advanced: 'high' }, null)), { advanced: 'high' })
})

test('eco atrasado envia só o Enter, sem repetir o prompt', async () => {
  const encoder = new TextEncoder()
  const delivery = new PromptDelivery({ sessionId: 's1', prompt: 'Leia VOKIA-SETUP.md', echoMarker: 'VOKIA-SETUP.md', onBlocked: () => {
    setTimeout(() => delivery.receive(encoder.encode('> Leia VOKIA-SETUP.md')), 200)
  } })
  delivery.receive(encoder.encode('CLI de teste pronta para receber o seu pedido agora'))
  assert.equal(await delivery.run(AbortSignal.timeout(15_000)), true)
  assert.equal(typed.filter((call) => call.includes('VOKIA-SETUP.md')).length, 1, typed.join('\n'))
  assert.equal(typed.length, 2)
})

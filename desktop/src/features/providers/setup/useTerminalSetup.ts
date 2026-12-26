import { computed, onScopeDispose, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { SHELL_PROVIDER_ID } from '../../terminal/ptyApi'
import { usePtyTerminals } from '../../terminal/usePtyTerminals'
import { prepareProviderSetup, readProviderSetup, type PreparedProviderSetup } from '../providersApi'
import { PromptDelivery } from './promptDelivery'
import type { ProviderAddFlow } from './useProviderAddFlow'

const RESULT_POLL_MS = 1_500

type SetupPhase = 'idle' | 'preparing' | 'starting' | 'attention' | 'waiting' | 'exited'

// Configuração pela própria CLI: abre o terminal, envia o prompt e salva o que ela gravar na pasta preparada.
export function useTerminalSetup(flow: ProviderAddFlow) {
  const { t } = useI18n()
  const terminals = usePtyTerminals()
  const phase = ref<SetupPhase>('idle')
  const prepared = ref<PreparedProviderSetup | null>(null)
  const sessionId = ref<string | null>(null)
  const runningCommand = ref('')
  const session = computed(() => terminals.sessions.find((item) => item.id === sessionId.value) ?? null)
  const status = computed(() => {
    const command = runningCommand.value
    if (flow.testing.value || flow.saving.value) return t('providers.setup.statusTesting')
    if (flow.testResult.value && !flow.testResult.value.ok) return t('providers.setup.statusFailed')
    if (phase.value === 'starting') return t('providers.setup.statusStarting', { command })
    if (phase.value === 'attention') return t('providers.setup.statusAttention', { command })
    if (phase.value === 'exited') return t('providers.setup.statusExited', { command })
    if (phase.value === 'waiting') return t('providers.setup.statusWaiting', { command })
    return t('providers.setup.statusPreparing')
  })

  let run: AbortController | null = null
  let sending: AbortController | null = null
  let delivery: PromptDelivery | null = null
  let lastConfig = ''
  let lastReadError = ''

  async function start(): Promise<void> {
    const command = flow.cliCommand.value.trim()
    if (!command || phase.value !== 'idle') return
    const current = new AbortController()
    run = current
    runningCommand.value = command
    lastConfig = ''
    lastReadError = ''
    flow.error.value = null
    flow.testResult.value = null
    flow.copiedPrompt.value = false
    phase.value = 'preparing'
    try {
      const setup = await prepareProviderSetup(command)
      if (current.signal.aborted) return
      const opened = await terminals.spawnEmbedded({
        providerId: SHELL_PROVIDER_ID,
        command,
        cwd: setup.directory,
        title: t('providers.setup.terminalTitle', { command }),
      })
      if (current.signal.aborted) {
        await terminals.kill(opened.id)
        return
      }
      prepared.value = setup
      sessionId.value = opened.id
      void pollResult(command, current.signal)
      await sendPrompt(opened.id, setup)
    } catch (cause) {
      if (current.signal.aborted) return
      flow.error.value = String(cause)
      if (!sessionId.value) phase.value = 'idle'
    }
  }

  async function sendPrompt(id: string, setup: PreparedProviderSetup): Promise<void> {
    sending?.abort()
    const current = new AbortController()
    sending = current
    phase.value = 'starting'
    delivery = new PromptDelivery({
      sessionId: id,
      prompt: setup.prompt,
      echoMarker: setup.instructionsFile,
      onBlocked: () => (phase.value = 'attention'),
    })
    try {
      if (await delivery.run(current.signal)) phase.value = 'waiting'
    } catch (cause) {
      if (!current.signal.aborted) flow.error.value = String(cause)
    }
  }

  // Segue lendo depois de um teste que falhou: o agente pode corrigir o arquivo a pedido do usuário.
  async function pollResult(command: string, signal: AbortSignal): Promise<void> {
    while (!signal.aborted) {
      await new Promise<void>((resolve) => setTimeout(resolve, RESULT_POLL_MS))
      if (signal.aborted || flow.testing.value || flow.saving.value) continue
      try {
        const { config } = await readProviderSetup(command)
        lastReadError = ''
        const serialized = JSON.stringify(config)
        if (signal.aborted || !config || serialized === lastConfig) continue
        lastConfig = serialized
        flow.applyConfig(config)
        await flow.testAndSave()
      } catch (cause) {
        // O arquivo pode ter sido lido no meio da gravação: só avisa se o erro se repetir.
        const message = String(cause)
        if (!signal.aborted && message === lastReadError) flow.error.value = message
        lastReadError = message
      }
    }
  }

  function receiveOutput(bytes: Uint8Array): void {
    delivery?.receive(bytes)
  }

  function stop(): void {
    run?.abort()
    run = null
    sending?.abort()
    sending = null
    delivery = null
    const id = sessionId.value
    sessionId.value = null
    prepared.value = null
    phase.value = 'idle'
    if (id && terminals.sessions.some((item) => item.id === id)) void terminals.kill(id)
  }

  // Fechar pelo cabeçalho do terminal volta ao campo do comando.
  watch(session, (now, before) => {
    if (before && !now && sessionId.value) stop()
  })
  watch(
    () => session.value?.alive,
    (alive, before) => {
      if (before === true && alive === false) {
        sending?.abort()
        phase.value = 'exited'
      } else if (before === false && alive && session.value && prepared.value) {
        void sendPrompt(session.value.id, prepared.value)
      }
    },
  )
  onScopeDispose(stop)

  return { phase, prepared, session, status, start, receiveOutput }
}

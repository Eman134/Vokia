import { computed, onBeforeUnmount, ref, type Ref } from 'vue'
import type { ProviderAuthFlowSpec, ProviderLoginState, ProviderWithStatus } from '../providersApi'
import { useProviders } from '../useProviders'
import { isAwaitingUser } from './providerCardStatus'

const POLL_INTERVAL_MS = 1200

export function useProviderLogin(provider: Ref<ProviderWithStatus>, onConnected: () => Promise<void>) {
  const store = useProviders()
  const expanded = ref(false)
  const flows = computed<ProviderAuthFlowSpec[]>(() => provider.value.authFlows ?? [])
  const selectedFlowId = ref(flows.value[0]?.id ?? '')
  const activeFlow = computed(() => flows.value.find((flow) => flow.id === selectedFlowId.value) ?? flows.value[0])
  const apiKey = ref('')
  const pasteCode = ref('')
  const state = ref<ProviderLoginState | null>(null)
  const busy = ref(false)
  const error = ref<string | null>(null)
  let pollTimer: number | null = null

  function stopPolling(): void {
    if (pollTimer !== null) window.clearInterval(pollTimer)
    pollTimer = null
  }

  // A falha de checkStatus já fica registrada no store; aqui só não pode interromper a conclusão do login.
  async function finishConnected(): Promise<void> {
    expanded.value = false
    await store.checkStatus(provider.value.id).catch(() => undefined)
    await onConnected()
  }

  async function poll(): Promise<void> {
    try {
      const next = await store.getLoginState(provider.value.id)
      if (!next) return
      state.value = next
      if (next.phase === 'completed') {
        stopPolling()
        await finishConnected()
      } else if (next.phase === 'error' || next.phase === 'cancelled') {
        stopPolling()
      }
    } catch (cause) {
      stopPolling()
      error.value = String(cause)
    }
  }

  function startPolling(): void {
    stopPolling()
    pollTimer = window.setInterval(() => void poll(), POLL_INTERVAL_MS)
  }

  function toggle(): void {
    expanded.value = !expanded.value
    error.value = null
  }

  async function start(flow: ProviderAuthFlowSpec): Promise<void> {
    selectedFlowId.value = flow.id
    busy.value = true
    error.value = null
    try {
      const next = await store.startLogin(provider.value.id, flow.id, flow.kind === 'api-key' ? apiKey.value : null)
      state.value = next
      if (flow.kind === 'api-key') apiKey.value = ''
      if (next.phase === 'completed') await finishConnected()
      else if (isAwaitingUser(next)) startPolling()
    } catch (cause) {
      error.value = String(cause)
    } finally {
      busy.value = false
    }
  }

  async function submitCode(): Promise<void> {
    const code = pasteCode.value.trim()
    if (!code) return
    busy.value = true
    error.value = null
    pasteCode.value = ''
    try {
      state.value = await store.submitLoginCode(provider.value.id, code)
    } catch (cause) {
      error.value = String(cause)
    } finally {
      busy.value = false
    }
  }

  async function cancel(): Promise<void> {
    stopPolling()
    try {
      state.value = await store.cancelLogin(provider.value.id)
    } catch (cause) {
      error.value = String(cause)
    }
  }

  function reset(): void {
    state.value = null
  }

  onBeforeUnmount(stopPolling)

  return { expanded, flows, selectedFlowId, activeFlow, apiKey, pasteCode, state, busy, error, toggle, start, submitCode, cancel, reset }
}

export type ProviderLogin = ReturnType<typeof useProviderLogin>

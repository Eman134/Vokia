const DEFAULT_TIMEOUT_MS = 4000
const REPLY_TYPE = 'vokia-proto-reply'
const REQUEST_TYPE = 'vokia-proto-request'

export type FrameAction = 'locate' | 'select' | 'outline' | 'html' | 'inspect' | 'reveal' | 'assemble-end'

interface Pending {
  resolve: (data: unknown) => void
  timer: ReturnType<typeof setTimeout>
}

const pending = new Map<string, Pending>()
let nextToken = 0
let listening = false

function onReply(event: MessageEvent): void {
  const data = event.data as { type?: string; token?: string; data?: unknown } | null
  if (!data || data.type !== REPLY_TYPE || typeof data.token !== 'string') return
  const entry = pending.get(data.token)
  if (!entry) return
  clearTimeout(entry.timer)
  pending.delete(data.token)
  entry.resolve(data.data ?? null)
}

// Pedido com resposta a um frame (iframe sandbox): sem resposta no prazo, devolve null em vez de travar a tela.
export function requestFrame<T>(
  iframe: HTMLIFrameElement | null | undefined,
  action: FrameAction,
  payload: Record<string, unknown> = {},
  timeoutMs = DEFAULT_TIMEOUT_MS,
): Promise<T | null> {
  const target = iframe?.contentWindow
  if (!target) return Promise.resolve(null)
  if (!listening) {
    window.addEventListener('message', onReply)
    listening = true
  }
  const token = `req-${nextToken++}`
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      pending.delete(token)
      resolve(null)
    }, timeoutMs)
    pending.set(token, { resolve: (data) => resolve(data as T), timer })
    target.postMessage({ type: REQUEST_TYPE, token, action, payload }, '*')
  })
}

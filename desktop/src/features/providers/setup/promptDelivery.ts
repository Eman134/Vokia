import { ptyWrite } from '../../terminal/ptyApi'

const ENTER = '\r'
const POLL_MS = 100
const CLI_QUIET_MS = 1_800
const CLI_READY_LIMIT_MS = 25_000
const ECHO_WAIT_MS = 1_200
// Abaixo disso a CLI ainda está subindo e o terminal ecoaria o prompt sem ninguém para lê-lo.
const CLI_MIN_VISIBLE_CHARS = 40
// eslint-disable-next-line no-control-regex
const ANSI_PATTERN = /\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[@-_]/g

export interface PromptDeliveryRequest {
  sessionId: string
  prompt: string
  // Trecho do prompt que precisa aparecer na tela para o Enter ser enviado.
  echoMarker: string
  onBlocked: () => void
}

const pause = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms))

/** Envia o prompt a uma CLI recém-aberta quando ela aceita texto. */
export class PromptDelivery {
  private readonly decoder = new TextDecoder()
  private received = ''
  private lastOutputAt = 0

  constructor(private readonly request: PromptDeliveryRequest) {}

  receive(bytes: Uint8Array): void {
    this.received += this.decoder.decode(bytes, { stream: true })
    this.lastOutputAt = Date.now()
  }

  /** Resolve `true` quando o prompt foi enviado e `false` se foi cancelado antes. */
  async run(signal: AbortSignal): Promise<boolean> {
    await this.untilQuiet(signal, CLI_QUIET_MS, CLI_READY_LIMIT_MS, CLI_MIN_VISIBLE_CHARS)
    while (!signal.aborted) {
      if (await this.typePrompt(signal)) return true
      if (signal.aborted) break
      // Login ou confirmação de pasta na frente: um Enter cego responderia por engano, então espera a tela mudar.
      this.request.onBlocked()
      const blockedAt = Date.now()
      while (!signal.aborted && this.lastOutputAt <= blockedAt) await pause(POLL_MS)
      await this.untilQuiet(signal, CLI_QUIET_MS, CLI_READY_LIMIT_MS)
      // CLI lenta: o texto já está no campo, e digitar de novo o duplicaria.
      if (await this.submitIfEchoed(signal)) return true
    }
    return false
  }

  private async typePrompt(signal: AbortSignal): Promise<boolean> {
    const { sessionId, prompt } = this.request
    this.received = ''
    await ptyWrite(sessionId, prompt)
    await pause(ECHO_WAIT_MS)
    return this.submitIfEchoed(signal)
  }

  private async submitIfEchoed(signal: AbortSignal): Promise<boolean> {
    const { sessionId, echoMarker } = this.request
    if (signal.aborted || !this.visibleText().includes(echoMarker)) return false
    await ptyWrite(sessionId, ENTER)
    return true
  }

  private async untilQuiet(signal: AbortSignal, quietMs: number, limitMs: number, minVisible = 0): Promise<void> {
    const startedAt = Date.now()
    while (!signal.aborted && Date.now() - startedAt < limitMs) {
      if (Date.now() - this.lastOutputAt >= quietMs && this.visibleText().trim().length >= minVisible) return
      await pause(POLL_MS)
    }
  }

  private visibleText(): string {
    return this.received.replace(ANSI_PATTERN, '')
  }
}

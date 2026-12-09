import { WebviewWindow } from '@tauri-apps/api/webviewWindow'

const TERMINAL_WINDOW_QUERY = 'terminal'
const TERMINAL_WINDOW_LABEL_PREFIX = 'terminal-'
const TERMINAL_WINDOW_WIDTH = 960
const TERMINAL_WINDOW_HEIGHT = 600
const TERMINAL_WINDOW_MIN_WIDTH = 420
const TERMINAL_WINDOW_MIN_HEIGHT = 260

export interface TerminalWindowHandlers {
  onClosed: () => void
  onError: (message: string) => void
}

export function externalTerminalId(): string | null {
  return new URLSearchParams(window.location.search).get(TERMINAL_WINDOW_QUERY)
}

function terminalWindowLabel(sessionId: string): string {
  return `${TERMINAL_WINDOW_LABEL_PREFIX}${sessionId.replace(/[^a-zA-Z0-9_-]/g, '_')}`
}

export function openTerminalWindow(sessionId: string, title: string, handlers: TerminalWindowHandlers): void {
  const url = `index.html?${TERMINAL_WINDOW_QUERY}=${encodeURIComponent(sessionId)}`
  const win = new WebviewWindow(terminalWindowLabel(sessionId), {
    url,
    title,
    width: TERMINAL_WINDOW_WIDTH,
    height: TERMINAL_WINDOW_HEIGHT,
    minWidth: TERMINAL_WINDOW_MIN_WIDTH,
    minHeight: TERMINAL_WINDOW_MIN_HEIGHT,
  })
  void win.once('tauri://destroyed', handlers.onClosed)
  void win.once<string>('tauri://error', (event) => handlers.onError(String(event.payload)))
}

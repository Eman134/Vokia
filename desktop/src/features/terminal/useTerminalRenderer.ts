import { WebglAddon } from '@xterm/addon-webgl'
import type { Terminal } from '@xterm/xterm'

// Cada contexto WebGL ocupa memória de GPU e o Chromium limita quantos existem por página: só terminal à vista tem um.
// `onSwap`: WebGL e DOM medem o caractere com larguras diferentes, então o terminal precisa se reajustar ao trocar.
export function createTerminalRenderer(term: Terminal, onSwap: () => void) {
  let addon: WebglAddon | null = null

  function release(): void {
    if (!addon) return
    addon.dispose()
    addon = null
    onSwap()
  }

  function setVisible(visible: boolean): void {
    if (!visible) return release()
    if (addon) return
    try {
      const next = new WebglAddon()
      next.onContextLoss(() => {
        if (addon === next) release()
      })
      term.loadAddon(next)
      addon = next
      onSwap()
    } catch {
      // WebGL indisponível no WebView; mantém o renderer DOM padrão.
    }
  }

  return { setVisible }
}

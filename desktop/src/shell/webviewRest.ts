import { invoke } from '@tauri-apps/api/core'

const holders = new Set<symbol>()

function publish(): void {
  void invoke('set_webview_rest_held', { held: holders.size > 0 }).catch(() => {
    // Sem runtime Tauri (prévia no navegador) não há janela para descansar.
  })
}

// Mantém os timers na cadência normal com a janela escondida até a função devolvida ser chamada.
export function holdWebviewAwake(): () => void {
  const token = Symbol()
  holders.add(token)
  if (holders.size === 1) publish()
  return () => {
    if (holders.delete(token) && holders.size === 0) publish()
  }
}

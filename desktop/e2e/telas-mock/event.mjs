// Substitui @tauri-apps/api/event só no build de teste: os eventos são emitidos por window.__emitVokiaEvent.
const listeners = []

window.__IPC_LOG__ ??= []
window.__emitVokiaEvent = (payload) => {
  for (const listener of listeners) {
    if (listener.event === 'vokia://event') listener.handler({ event: listener.event, id: 0, payload })
  }
}

export async function listen(event, handler) {
  window.__IPC_LOG__.push({ cmd: 'plugin:event|listen', args: { event } })
  const listener = { event, handler }
  listeners.push(listener)
  return () => {
    listeners.splice(listeners.indexOf(listener), 1)
  }
}

// Substitui @tauri-apps/plugin-process só no build de teste: registra o pedido de relançamento.
window.__IPC_LOG__ ??= []

export async function relaunch() {
  window.__IPC_LOG__.push({ cmd: 'plugin:process|restart' })
}

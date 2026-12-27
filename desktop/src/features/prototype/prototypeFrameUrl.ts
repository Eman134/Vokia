import { invoke } from '@tauri-apps/api/core'

// Serve o HTML do frame por um esquema isolado (`vokia-proto`) para que os scripts inline rodem
// sem afrouxar o `script-src 'self'` da janela principal.
export function registerPrototypeFrame(html: string): Promise<string> {
  return invoke<string>('prototype_register_frame', { html })
}

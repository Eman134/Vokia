import { Channel, invoke } from '@tauri-apps/api/core'

// Confirmar a cada bloco basta para o controle de fluxo e não gera uma chamada por lote.
const ACK_EVERY_BYTES = 64 * 1024

export interface PtyOutputStream {
  setVisible: (visible: boolean) => void
  close: () => void
}

// `write` recebe o lote e chama `done` quando o terminal terminou de processá-lo: é isso que regula a leitura do processo.
export function openPtyOutput(
  id: string,
  visible: boolean,
  write: (bytes: Uint8Array, done: () => void) => void,
  onError: (cause: unknown) => void,
): PtyOutputStream {
  const channel = new Channel<ArrayBuffer>()
  const pane = { id, channelId: channel.id }
  let drawn = 0
  let closed = false

  function acknowledge(bytes: number): void {
    drawn += bytes
    if (closed || drawn < ACK_EVERY_BYTES) return
    void invoke('pty_ack_output', { pane, bytes: drawn })
    drawn = 0
  }

  channel.onmessage = (buffer) => {
    if (closed) return
    const bytes = new Uint8Array(buffer)
    write(bytes, () => acknowledge(bytes.length))
  }
  void invoke('pty_attach_output', { id, visible, channel }).catch(onError)

  return {
    setVisible: (next) => void invoke('pty_set_output_visible', { pane, visible: next }),
    close: () => {
      closed = true
      void invoke('pty_detach_output', { pane })
    },
  }
}

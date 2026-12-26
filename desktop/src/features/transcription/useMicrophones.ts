import { onMounted, onUnmounted, ref } from 'vue'

export interface Microphone {
  id: string
  label: string
}

// Atalhos do Chromium para o dispositivo padrão: a opção "padrão do sistema" já cobre os dois.
const SYSTEM_ALIASES = new Set(['default', 'communications'])

/** Microfones ligados ao computador, atualizados ao conectar ou remover um. */
export function useMicrophones() {
  const microphones = ref<Microphone[]>([])
  const listed = ref(false)

  async function refresh(): Promise<void> {
    const devices = (await navigator.mediaDevices?.enumerateDevices().catch(() => [])) ?? []
    // Sem permissão concedida o WebView omite o nome e o id: não há o que oferecer ainda.
    microphones.value = devices
      .filter((device) => device.kind === 'audioinput' && device.label && !SYSTEM_ALIASES.has(device.deviceId))
      .map((device) => ({ id: device.deviceId, label: device.label }))
    listed.value = true
  }

  function onDeviceChange(): void {
    void refresh()
  }

  onMounted(() => {
    navigator.mediaDevices?.addEventListener('devicechange', onDeviceChange)
    void refresh()
  })
  onUnmounted(() => navigator.mediaDevices?.removeEventListener('devicechange', onDeviceChange))

  return { microphones, listed, refresh }
}

import { onScopeDispose } from 'vue'
import { onEvent } from '../team/eventRegistry'

const REFRESH_DELAY_MS = 800

// Momentos em que o git do projeto pode ter mudado: agente terminou, backlog mudou ou a janela voltou ao foco.
export function useGitChangeSignals(projectId: () => number | null | undefined, onChange: () => void): void {
  let timer: ReturnType<typeof setTimeout> | undefined

  function schedule(): void {
    clearTimeout(timer)
    timer = setTimeout(onChange, REFRESH_DELAY_MS)
  }

  const unregister = [
    onEvent('backlog-changed', (event) => event.projectId === projectId() && schedule()),
    onEvent('agent-state', (event) => event.state === 'idle' && event.projectId === projectId() && schedule()),
  ]
  window.addEventListener('focus', schedule)
  onScopeDispose(() => {
    clearTimeout(timer)
    unregister.forEach((off) => off())
    window.removeEventListener('focus', schedule)
  })
}

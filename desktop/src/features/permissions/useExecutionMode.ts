import { ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { t } from '../../i18n'
import type { VokiaExecutionModeChanged } from '../team/events'
import { fetchExecutionMode, saveExecutionMode } from './executionModeApi'
import { DEFAULT_EXECUTION_MODE, EXECUTION_MODE_INFO, type ExecutionMode } from './executionModes'

// A chave antiga continua valendo: quem já aceitou o aviso do bypass não o vê de novo.
const WARNING_ACK_KEY = 'vokia.bypass.warning-acknowledged'

function readAcknowledged(): boolean {
  try {
    return localStorage.getItem(WARNING_ACK_KEY) === '1'
  } catch {
    return false
  }
}

// Estado só em memória no backend, por projeto: o app abre sempre no modo manual.
export const useExecutionMode = defineStore('execution-mode', () => {
  const modeByProject = ref<Record<number, ExecutionMode>>({})
  const warningAcknowledged = ref(readAcknowledged())
  const error = ref<string | null>(null)

  function modeOf(projectId: number | null | undefined): ExecutionMode {
    return (projectId != null && modeByProject.value[projectId]) || DEFAULT_EXECUTION_MODE
  }

  async function load(projectId: number): Promise<void> {
    try {
      modeByProject.value[projectId] = await fetchExecutionMode(projectId)
    } catch (failure) {
      error.value = t('permissions.executionMode.readError', { error: String(failure) })
    }
  }

  function acknowledgeWarning(): void {
    warningAcknowledged.value = true
    try {
      localStorage.setItem(WARNING_ACK_KEY, '1')
    } catch {
      // Sem armazenamento, o aviso volta na próxima sessão.
    }
  }

  async function set(projectId: number, mode: ExecutionMode): Promise<void> {
    try {
      await saveExecutionMode(projectId, mode)
      error.value = null
    } catch (failure) {
      error.value = t('permissions.executionMode.setError', { label: EXECUTION_MODE_INFO[mode].label, error: String(failure) })
    }
  }

  // O evento do backend é a fonte da verdade: vale para qualquer origem da mudança.
  function apply(event: VokiaExecutionModeChanged): void {
    modeByProject.value[event.projectId] = event.mode
  }

  return { modeByProject, warningAcknowledged, error, modeOf, load, set, acknowledgeWarning, apply }
})

export function registerExecutionModeEvents(): void {
  onEvent('execution-mode-changed', (event) => useExecutionMode().apply(event))
}

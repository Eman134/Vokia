import { ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { t } from '../../i18n'
import type { VokiaExecutionModeChanged } from '../team/events'
import { fetchExecutionMode, saveExecutionMode } from './executionModeApi'
import { DEFAULT_EXECUTION_MODE, EXECUTION_MODE_INFO, type ExecutionMode } from './executionModes'
import { BYPASS_WARNING_ACK_SETTING_KEY, fetchSettings, saveSetting } from '../settings/settingsApi'

// A chave antiga continua valendo: quem já aceitou o aviso do bypass não o vê de novo.
const WARNING_ACK_KEY = 'vokia.bypass.warning-acknowledged'

function readAcknowledged(): boolean {
  try {
    return localStorage.getItem(WARNING_ACK_KEY) === '1'
  } catch {
    return false
  }
}

// Estado em memória por projeto (padrão) e por thread (sobrescrita local da thread).
export const useExecutionMode = defineStore('execution-mode', () => {
  const modeByProject = ref<Record<number, ExecutionMode>>({})
  const modeByThread = ref<Record<string, ExecutionMode>>({})
  const warningAcknowledged = ref(readAcknowledged())
  const error = ref<string | null>(null)
  let ackTouched = false

  async function loadAcknowledgedFromDb(): Promise<void> {
    try {
      const settings = await fetchSettings()
      if (ackTouched) return
      const stored = settings[BYPASS_WARNING_ACK_SETTING_KEY]
      if (stored === '1' || stored === 'true') {
        warningAcknowledged.value = true
        try {
          localStorage.setItem(WARNING_ACK_KEY, '1')
        } catch {
          // ignora erro de armazenamento local
        }
      } else if (stored === undefined && warningAcknowledged.value) {
        void saveSetting(BYPASS_WARNING_ACK_SETTING_KEY, '1').catch(() => {})
      }
    } catch {
      // ignora falha fora do runtime Tauri
    }
  }

  void loadAcknowledgedFromDb()

  function modeOf(projectId: number | null | undefined): ExecutionMode {
    return (projectId != null && modeByProject.value[projectId]) || DEFAULT_EXECUTION_MODE
  }

  function modeForThread(
    threadKey: string | null | undefined,
    projectId?: number | null,
  ): ExecutionMode {
    if (threadKey && modeByThread.value[threadKey]) {
      return modeByThread.value[threadKey]
    }
    return modeOf(projectId)
  }

  function setForThread(
    threadKey: string,
    mode: ExecutionMode,
    projectId?: number | null,
  ): void {
    modeByThread.value = { ...modeByThread.value, [threadKey]: mode }
    // Threads de projeto (card/canal) usam o broker de permissão do backend por projeto;
    // sincroniza o backend sem sobrescrever as demais threads que tenham modo próprio.
    if (projectId != null && !threadKey.startsWith('room:')) {
      void set(projectId, mode)
    }
  }

  function transferThreadMode(fromKey: string, toKey: string): void {
    if (fromKey === toKey) return
    const existing = modeByThread.value[fromKey]
    if (!existing) return
    const next = { ...modeByThread.value, [toKey]: existing }
    delete next[fromKey]
    modeByThread.value = next
  }

  async function load(projectId: number): Promise<void> {
    try {
      modeByProject.value[projectId] = await fetchExecutionMode(projectId)
    } catch (failure) {
      error.value = t('permissions.executionMode.readError', { error: String(failure) })
    }
  }

  function acknowledgeWarning(): void {
    ackTouched = true
    warningAcknowledged.value = true
    try {
      localStorage.setItem(WARNING_ACK_KEY, '1')
    } catch {
      // Sem armazenamento, o aviso volta na próxima sessão.
    }
    void saveSetting(BYPASS_WARNING_ACK_SETTING_KEY, '1').catch(() => {})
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

  return {
    modeByProject,
    modeByThread,
    warningAcknowledged,
    error,
    modeOf,
    modeForThread,
    setForThread,
    transferThreadMode,
    load,
    set,
    acknowledgeWarning,
    apply,
  }
})

export function registerExecutionModeEvents(): void {
  onEvent('execution-mode-changed', (event) => useExecutionMode().apply(event))
}

import { ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { t } from '../../i18n'
import type { VokiaExecutionModeChanged } from '../team/events'
import { fetchExecutionMode, saveExecutionMode } from './executionModeApi'
import { DEFAULT_EXECUTION_MODE, EXECUTION_MODES, EXECUTION_MODE_INFO, type ExecutionMode } from './executionModes'
import {
  BYPASS_WARNING_ACK_SETTING_KEY,
  DEFAULT_EXECUTION_MODE_SETTING_KEY,
  PROJECT_EXECUTION_MODES_SETTING_KEY,
  fetchSettings,
  saveSetting,
} from '../settings/settingsApi'

// A chave antiga continua valendo: quem já aceitou o aviso do bypass não o vê de novo.
const WARNING_ACK_KEY = 'vokia.bypass.warning-acknowledged'
const GLOBAL_MODE_STORAGE_KEY = 'vokia.executionMode.globalDefault'
const PROJECT_MODES_STORAGE_KEY = 'vokia.executionMode.projectDefaults'

function isExecutionMode(value: unknown): value is ExecutionMode {
  return typeof value === 'string' && (EXECUTION_MODES as readonly string[]).includes(value)
}

function readAcknowledged(): boolean {
  try {
    return localStorage.getItem(WARNING_ACK_KEY) === '1'
  } catch {
    return false
  }
}

function readGlobalDefault(): ExecutionMode {
  try {
    const raw = localStorage.getItem(GLOBAL_MODE_STORAGE_KEY)
    return isExecutionMode(raw) ? raw : DEFAULT_EXECUTION_MODE
  } catch {
    return DEFAULT_EXECUTION_MODE
  }
}

function parseProjectDefaults(raw: string | null | undefined): Record<number, ExecutionMode> {
  if (!raw) return {}
  try {
    const parsed = JSON.parse(raw) as Record<string, unknown>
    const out: Record<number, ExecutionMode> = {}
    for (const [key, value] of Object.entries(parsed ?? {})) {
      const id = Number(key)
      if (Number.isInteger(id) && isExecutionMode(value)) {
        out[id] = value
      }
    }
    return out
  } catch {
    return {}
  }
}

function readProjectDefaults(): Record<number, ExecutionMode> {
  try {
    return parseProjectDefaults(localStorage.getItem(PROJECT_MODES_STORAGE_KEY))
  } catch {
    return {}
  }
}

// Prioridade: thread > projeto > global > padrão (auto).
export const useExecutionMode = defineStore('execution-mode', () => {
  const globalDefaultMode = ref<ExecutionMode>(readGlobalDefault())
  const projectDefaultByProject = ref<Record<number, ExecutionMode>>(readProjectDefaults())
  const modeByProject = ref<Record<number, ExecutionMode>>({})
  const modeByThread = ref<Record<string, ExecutionMode>>({})
  const warningAcknowledged = ref(readAcknowledged())
  const error = ref<string | null>(null)
  let ackTouched = false
  let globalTouched = false
  let projectsTouched = false

  async function loadSettingsFromDb(): Promise<void> {
    try {
      const settings = await fetchSettings()
      if (!ackTouched) {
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
      }
      if (!globalTouched) {
        const storedGlobal = settings[DEFAULT_EXECUTION_MODE_SETTING_KEY]
        if (isExecutionMode(storedGlobal)) {
          globalDefaultMode.value = storedGlobal
          try {
            localStorage.setItem(GLOBAL_MODE_STORAGE_KEY, storedGlobal)
          } catch {
            // ignora erro de armazenamento local
          }
        }
      }
      if (!projectsTouched) {
        const storedProjects = settings[PROJECT_EXECUTION_MODES_SETTING_KEY]
        if (storedProjects !== undefined) {
          const parsed = parseProjectDefaults(storedProjects)
          projectDefaultByProject.value = parsed
          try {
            localStorage.setItem(PROJECT_MODES_STORAGE_KEY, JSON.stringify(parsed))
          } catch {
            // ignora erro de armazenamento local
          }
        }
      }
    } catch {
      // ignora falha fora do runtime Tauri
    }
  }

  void loadSettingsFromDb()

  function projectOverrideOf(projectId: number | null | undefined): ExecutionMode | null {
    return projectId != null ? (projectDefaultByProject.value[projectId] ?? null) : null
  }

  function modeOf(projectId: number | null | undefined): ExecutionMode {
    if (projectId != null) {
      const override = projectDefaultByProject.value[projectId]
      if (override) return override
      const runtime = modeByProject.value[projectId]
      if (runtime) return runtime
    }
    return globalDefaultMode.value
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

  async function setGlobalDefault(mode: ExecutionMode): Promise<void> {
    globalTouched = true
    globalDefaultMode.value = mode
    try {
      localStorage.setItem(GLOBAL_MODE_STORAGE_KEY, mode)
    } catch {
      // ignora erro de armazenamento local
    }
    try {
      await saveSetting(DEFAULT_EXECUTION_MODE_SETTING_KEY, mode)
      error.value = null
    } catch (failure) {
      error.value = t('permissions.executionMode.setError', { label: EXECUTION_MODE_INFO[mode].label, error: String(failure) })
    }
    // Atualiza no backend os projetos já carregados que herdam o padrão global.
    for (const rawId of Object.keys(modeByProject.value)) {
      const pid = Number(rawId)
      if (!projectDefaultByProject.value[pid]) {
        modeByProject.value[pid] = mode
        void saveExecutionMode(pid, mode).catch(() => {})
      }
    }
  }

  async function setProjectDefault(projectId: number, mode: ExecutionMode | null): Promise<void> {
    projectsTouched = true
    const next = { ...projectDefaultByProject.value }
    if (mode === null) {
      delete next[projectId]
    } else {
      next[projectId] = mode
    }
    projectDefaultByProject.value = next
    const serialized = JSON.stringify(next)
    try {
      localStorage.setItem(PROJECT_MODES_STORAGE_KEY, serialized)
    } catch {
      // ignora erro de armazenamento local
    }
    try {
      await saveSetting(PROJECT_EXECUTION_MODES_SETTING_KEY, serialized)
    } catch {
      // ignora falha de persistência fora do runtime Tauri
    }
    const effective = mode ?? globalDefaultMode.value
    modeByProject.value[projectId] = effective
    await set(projectId, effective)
  }

  async function load(projectId: number): Promise<void> {
    try {
      const desired = projectDefaultByProject.value[projectId] ?? globalDefaultMode.value
      const current = await fetchExecutionMode(projectId)
      if (current !== desired) {
        await saveExecutionMode(projectId, desired)
        modeByProject.value[projectId] = desired
      } else {
        modeByProject.value[projectId] = current
      }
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
    globalDefaultMode,
    projectDefaultByProject,
    modeByProject,
    modeByThread,
    warningAcknowledged,
    error,
    projectOverrideOf,
    modeOf,
    modeForThread,
    setForThread,
    transferThreadMode,
    setGlobalDefault,
    setProjectDefault,
    load,
    set,
    acknowledgeWarning,
    apply,
  }
})

export function registerExecutionModeEvents(): void {
  onEvent('execution-mode-changed', (event) => useExecutionMode().apply(event))
}

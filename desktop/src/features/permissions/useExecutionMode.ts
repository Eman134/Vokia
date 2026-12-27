import { ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { t } from '../../i18n'
import type { VokiaExecutionModeChanged } from '../team/events'
import { clearExecutionMode, fetchExecutionMode, saveExecutionMode } from './executionModeApi'
import { executionTargetKey, executionTargetKeys, roomExecutionTarget, type ExecutionTarget } from './executionTarget'
import { DRAFT_ROOM_ID } from '../workHub/ephemeral/useEphemeral'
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

// Prioridade: tela (thread, card ou canal) > projeto > global > padrão (auto).
export const useExecutionMode = defineStore('execution-mode', () => {
  const globalDefaultMode = ref<ExecutionMode>(readGlobalDefault())
  const projectDefaultByProject = ref<Record<number, ExecutionMode>>(readProjectDefaults())
  const modeByProject = ref<Record<number, ExecutionMode>>({})
  const modeByScreen = ref<Record<string, ExecutionMode>>({})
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

  const settingsLoaded = loadSettingsFromDb()

  function projectOverrideOf(projectId: number | null | undefined): ExecutionMode | null {
    return projectId != null ? (projectDefaultByProject.value[projectId] ?? null) : null
  }

  function hasScreenOverride(target: ExecutionTarget): boolean {
    return executionTargetKey(target) in modeByScreen.value
  }

  function modeOf(projectId: number | null | undefined): ExecutionMode {
    if (projectId != null) {
      const runtime = modeByProject.value[projectId]
      if (runtime) return runtime
      const override = projectDefaultByProject.value[projectId]
      if (override) return override
    }
    return globalDefaultMode.value
  }

  function modeForTarget(target: ExecutionTarget): ExecutionMode {
    const own = executionTargetKeys(target).find((key) => modeByScreen.value[key])
    return own ? modeByScreen.value[own] : modeOf(target.projectId)
  }

  // Vale só na tela: o backend aplica o modo ali e já libera o que esperava permissão nela.
  function setForTarget(target: ExecutionTarget, mode: ExecutionMode): void {
    const key = executionTargetKey(target)
    const hadPrevious = key in modeByScreen.value
    const previous = modeByScreen.value[key]
    modeByScreen.value = { ...modeByScreen.value, [key]: mode }
    // O rascunho ainda não existe no backend; o modo dele segue com a thread em `transferRoomMode`.
    if (target.roomId === DRAFT_ROOM_ID) return
    void save(target, mode).then((ok) => {
      if (ok || modeByScreen.value[key] !== mode) return
      const next = { ...modeByScreen.value }
      if (hadPrevious && previous) next[key] = previous
      else delete next[key]
      modeByScreen.value = next
    })
  }

  function clearScreenOverride(target: ExecutionTarget): void {
    const key = executionTargetKey(target)
    const previous = modeByScreen.value[key]
    const next = { ...modeByScreen.value }
    delete next[key]
    modeByScreen.value = next
    if (target.roomId === DRAFT_ROOM_ID) return
    void clearExecutionMode(target).catch((failure) => {
      error.value = t('permissions.executionMode.setError', {
        label: EXECUTION_MODE_INFO[modeOf(target.projectId)].label,
        error: String(failure),
      })
      if (previous && !(key in modeByScreen.value)) {
        modeByScreen.value = { ...modeByScreen.value, [key]: previous }
      }
    })
  }

  function transferRoomMode(fromRoomId: string, toRoomId: string): void {
    const from = executionTargetKey(roomExecutionTarget(fromRoomId, null))
    const existing = modeByScreen.value[from]
    if (fromRoomId === toRoomId || !existing) return
    const next = { ...modeByScreen.value, [executionTargetKey(roomExecutionTarget(toRoomId, null))]: existing }
    delete next[from]
    modeByScreen.value = next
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
        void saveExecutionMode({ projectId: pid }, mode).catch(() => {})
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
      await settingsLoaded
      const current = await fetchExecutionMode({ projectId })
      modeByProject.value[projectId] = current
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
    await save({ projectId }, mode)
  }

  async function save(target: ExecutionTarget, mode: ExecutionMode): Promise<boolean> {
    try {
      await saveExecutionMode(target, mode)
      error.value = null
      return true
    } catch (failure) {
      error.value = t('permissions.executionMode.setError', { label: EXECUTION_MODE_INFO[mode].label, error: String(failure) })
      return false
    }
  }

  // O evento do backend é a fonte da verdade: vale para qualquer origem da mudança.
  function apply(event: VokiaExecutionModeChanged): void {
    const key = executionTargetKey(event)
    if (key === executionTargetKey({ projectId: event.projectId })) modeByProject.value[event.projectId] = event.mode
    else modeByScreen.value = { ...modeByScreen.value, [key]: event.mode }
  }

  return {
    globalDefaultMode,
    projectDefaultByProject,
    modeByProject,
    warningAcknowledged,
    error,
    projectOverrideOf,
    hasScreenOverride,
    modeOf,
    modeForTarget,
    setForTarget,
    clearScreenOverride,
    transferRoomMode,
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

import { ref } from 'vue'
import { defineStore } from 'pinia'
import type { StageProgress } from '../taskCard/taskRunView'

export interface ThreadStepItem {
  id: string
  title: string
  progress: StageProgress
  source: 'card' | 'plan' | 'custom'
  isCriteria?: boolean
}

export interface CustomThreadStep {
  id: string
  title: string
  progress: StageProgress
}

export interface ThreadStepsOverride {
  added: CustomThreadStep[]
  removed: string[]
  statusOverrides: Record<string, StageProgress>
}

const STORAGE_KEY = 'vokia:thread-steps:v1'
const MAX_THREADS = 80

function loadOverrides(): Record<string, ThreadStepsOverride> {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY)
    if (!raw) return {}
    const parsed = JSON.parse(raw) as Record<string, ThreadStepsOverride>
    return parsed && typeof parsed === 'object' ? parsed : {}
  } catch {
    return {}
  }
}

function saveOverrides(map: Record<string, ThreadStepsOverride>): void {
  try {
    const entries = Object.entries(map).slice(-MAX_THREADS)
    if (entries.length === 0) {
      window.localStorage.removeItem(STORAGE_KEY)
      return
    }
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(Object.fromEntries(entries)))
  } catch {
    // Ignora falha de storage; estado permanece em memória.
  }
}

function emptyOverride(): ThreadStepsOverride {
  return { added: [], removed: [], statusOverrides: {} }
}

export function mergeThreadSteps(
  baseSteps: readonly ThreadStepItem[],
  override: ThreadStepsOverride | undefined,
): ThreadStepItem[] {
  const removed = new Set(override?.removed ?? [])
  const statusMap = override?.statusOverrides ?? {}
  const kept = baseSteps
    .filter((step) => !removed.has(step.id))
    .map((step) => ({
      ...step,
      progress: statusMap[step.id] ?? step.progress,
    }))
  const custom: ThreadStepItem[] = (override?.added ?? []).map((step) => ({
    id: step.id,
    title: step.title,
    progress: statusMap[step.id] ?? step.progress,
    source: 'custom',
  }))
  return [...kept, ...custom]
}

export function nextStepProgress(current: StageProgress): StageProgress {
  if (current === 'done' || current === 'review') return 'pending'
  if (current === 'pending') return 'running'
  return 'done'
}

export const useThreadSteps = defineStore('threadSteps', () => {
  const overrides = ref<Record<string, ThreadStepsOverride>>(loadOverrides())

  function updateKey(
    key: string,
    mutate: (current: ThreadStepsOverride) => ThreadStepsOverride,
  ): void {
    const current = overrides.value[key] ?? emptyOverride()
    const next = { ...overrides.value, [key]: mutate(current) }
    overrides.value = next
    saveOverrides(next)
  }

  function addStep(key: string, title: string): void {
    const clean = title.trim()
    if (!clean) return
    const id = `custom:${Date.now()}:${Math.random().toString(36).slice(2, 6)}`
    updateKey(key, (current) => ({
      ...current,
      added: [...current.added, { id, title: clean, progress: 'pending' }],
    }))
  }

  function removeStep(key: string, stepId: string): void {
    updateKey(key, (current) => {
      const isCustom = current.added.some((s) => s.id === stepId)
      const nextStatus = { ...current.statusOverrides }
      delete nextStatus[stepId]
      if (isCustom) {
        return {
          ...current,
          added: current.added.filter((s) => s.id !== stepId),
          statusOverrides: nextStatus,
        }
      }
      return {
        ...current,
        removed: current.removed.includes(stepId) ? current.removed : [...current.removed, stepId],
        statusOverrides: nextStatus,
      }
    })
  }

  function toggleStep(key: string, stepId: string, currentProgress: StageProgress): void {
    const nextProgress = nextStepProgress(currentProgress)
    updateKey(key, (current) => ({
      ...current,
      added: current.added.map((s) => (s.id === stepId ? { ...s, progress: nextProgress } : s)),
      statusOverrides: { ...current.statusOverrides, [stepId]: nextProgress },
    }))
  }

  function mergedFor(key: string, baseSteps: readonly ThreadStepItem[]): ThreadStepItem[] {
    return mergeThreadSteps(baseSteps, overrides.value[key])
  }

  return {
    overrides,
    addStep,
    removeStep,
    toggleStep,
    mergedFor,
  }
})

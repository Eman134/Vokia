import { invoke } from '@tauri-apps/api/core'
import type { ExecutionMode } from './executionModes'
import type { ExecutionTarget } from './executionTarget'

export function fetchExecutionMode(target: ExecutionTarget): Promise<ExecutionMode> {
  return invoke<ExecutionMode>('get_execution_mode', { origin: target })
}

export function saveExecutionMode(target: ExecutionTarget, mode: ExecutionMode): Promise<void> {
  return invoke<void>('set_execution_mode', { origin: target, mode })
}

export function clearExecutionMode(target: ExecutionTarget): Promise<void> {
  return invoke<void>('set_execution_mode', { origin: target, mode: null })
}

export function savePrototypeMode(projectId: number, active: boolean): Promise<void> {
  return invoke<void>('set_prototype_mode', { projectId, active })
}

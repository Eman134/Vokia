import { getVersion } from '@tauri-apps/api/app'
import { check, type DownloadEvent, type Update } from '@tauri-apps/plugin-updater'
import { relaunch } from '@tauri-apps/plugin-process'

export type { DownloadEvent, Update }

export function getAppVersion(): Promise<string> {
  return getVersion()
}

export function checkForUpdate(timeoutMs: number): Promise<Update | null> {
  return check({ timeout: timeoutMs })
}

export function relaunchApp(): Promise<void> {
  return relaunch()
}

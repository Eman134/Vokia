import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { saveSetting } from '../settings/settingsApi'

export const WHISPER_CONFIG_SETTING_KEY = 'whisper_config'
const DOWNLOAD_PROGRESS_EVENT = 'whisper://download-progress'

export type WhisperModelId = 'tiny' | 'base' | 'small' | 'medium' | 'large-v3-turbo'
export type WhisperLanguage = 'auto' | 'pt' | 'en' | 'es'

export interface WhisperConfig {
  model: WhisperModelId
  language: WhisperLanguage
  livePreview: boolean
}

export interface WhisperModelInfo {
  id: WhisperModelId
  label: string
  sizeMb: number
  downloaded: boolean
  fileSizeBytes: number | null
}

export interface WhisperStatus {
  binaryInstalled: boolean
  activeModel: WhisperModelId
  language: WhisperLanguage
  livePreview: boolean
  ready: boolean
  models: WhisperModelInfo[]
}

export interface WhisperDownloadProgress {
  stage: 'binary' | 'model'
  modelId: string
  downloadedBytes: number
  totalBytes: number | null
  percent: number | null
}

export interface TranscribeResult {
  text: string
  durationMs: number
  model: string
  language: string
}

export function getWhisperStatus(): Promise<WhisperStatus> {
  return invoke<WhisperStatus>('whisper_status')
}

export function downloadWhisperModel(model: WhisperModelId): Promise<WhisperStatus> {
  return invoke<WhisperStatus>('whisper_download', { model })
}

export function deleteWhisperModel(model: WhisperModelId): Promise<WhisperStatus> {
  return invoke<WhisperStatus>('whisper_delete_model', { model })
}

export function transcribeAudio(params: {
  audioBase64?: string
  filePath?: string
  attachmentId?: string
  hintExt?: string
  model?: WhisperModelId
  language?: WhisperLanguage
}): Promise<TranscribeResult> {
  return invoke<TranscribeResult>('transcribe_audio', params)
}

export function saveWhisperConfig(config: WhisperConfig): Promise<void> {
  return saveSetting(WHISPER_CONFIG_SETTING_KEY, JSON.stringify(config))
}

export function listenWhisperDownloadProgress(
  handler: (progress: WhisperDownloadProgress) => void,
): Promise<UnlistenFn> {
  return listen<WhisperDownloadProgress>(DOWNLOAD_PROGRESS_EVENT, (event) => handler(event.payload))
}

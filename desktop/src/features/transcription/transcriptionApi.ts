import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { saveSetting } from '../settings/settingsApi'
import type { CallIntent } from '../team/bar/voiceCall/callIntent'

export const WHISPER_CONFIG_SETTING_KEY = 'whisper_config'
const DOWNLOAD_PROGRESS_EVENT = 'whisper://download-progress'

export type WhisperModelId = 'tiny' | 'base' | 'small' | 'medium' | 'large-v3-turbo'
export const SPOKEN_LANGUAGES = ['pt', 'en', 'es'] as const
export type WhisperLanguage = 'app' | 'auto' | (typeof SPOKEN_LANGUAGES)[number]

export interface WhisperConfig {
  model: WhisperModelId
  language: WhisperLanguage
  livePreview: boolean
  // Vazio usa o microfone padrão do sistema.
  microphoneId: string
  callIntent: CallIntent
}

export interface WhisperModelInfo {
  id: WhisperModelId
  label: string
  sizeMb: number
  downloaded: boolean
  fileSizeBytes: number | null
}

export interface WhisperStatus extends Omit<WhisperConfig, 'model'> {
  binaryInstalled: boolean
  activeModel: WhisperModelId
  appLanguage: string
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

async function saveWhisperPatch(patch: Partial<WhisperConfig>): Promise<WhisperStatus> {
  const { activeModel, language, livePreview, microphoneId, callIntent } = await getWhisperStatus()
  const config: WhisperConfig = { model: activeModel, language, livePreview, microphoneId, callIntent, ...patch }
  await saveSetting(WHISPER_CONFIG_SETTING_KEY, JSON.stringify(config))
  return getWhisperStatus()
}

let lastSave: Promise<unknown> = Promise.resolve()

// Uma gravação por vez: cada uma lê e reescreve a configuração inteira, e duas juntas perderiam uma escolha.
export function updateWhisperConfig(patch: Partial<WhisperConfig>): Promise<WhisperStatus> {
  const save = lastSave.then(() => saveWhisperPatch(patch))
  lastSave = save.catch(() => undefined)
  return save
}

export function listenWhisperDownloadProgress(
  handler: (progress: WhisperDownloadProgress) => void,
): Promise<UnlistenFn> {
  return listen<WhisperDownloadProgress>(DOWNLOAD_PROGRESS_EVENT, (event) => handler(event.payload))
}

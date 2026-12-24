import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { saveSetting } from '../settings/settingsApi'
import type { CallIntent } from '../team/bar/voiceCall/callIntent'

export const WHISPER_CONFIG_SETTING_KEY = 'whisper_config'
const DOWNLOAD_PROGRESS_EVENT = 'whisper://download-progress'

export type WhisperModelId = 'tiny' | 'base' | 'small' | 'medium' | 'large-v3-turbo'
export const TRANSCRIPTION_ENGINES = ['whisper', 'hex', 'openai-compatible', 'deepgram', 'custom-cli'] as const
export type TranscriptionEngine = (typeof TRANSCRIPTION_ENGINES)[number]

export interface SttApiPreset {
  id: 'groq' | 'openai' | 'speaches' | 'localai'
  label: string
  apiUrl: string
  apiModel: string
}

export const STT_API_PRESETS: readonly SttApiPreset[] = [
  { id: 'groq', label: 'Groq', apiUrl: 'https://api.groq.com/openai/v1', apiModel: 'whisper-large-v3-turbo' },
  { id: 'openai', label: 'OpenAI', apiUrl: 'https://api.openai.com/v1', apiModel: 'whisper-1' },
  { id: 'speaches', label: 'Speaches', apiUrl: 'http://127.0.0.1:8000/v1', apiModel: 'Systran/faster-whisper-small' },
  { id: 'localai', label: 'LocalAI', apiUrl: 'http://127.0.0.1:8080/v1', apiModel: 'whisper-1' },
]

export const SPOKEN_LANGUAGES = ['pt', 'en', 'es'] as const
export type WhisperLanguage = 'app' | 'auto' | (typeof SPOKEN_LANGUAGES)[number]

export interface WhisperConfig {
  engine: TranscriptionEngine
  model: WhisperModelId
  language: WhisperLanguage
  livePreview: boolean
  // Vazio usa o microfone padrão do sistema.
  microphoneId: string
  callIntent: CallIntent
  hexPath: string
  customCliCommand: string
  apiUrl: string
  apiModel: string
  apiKey: string
  deepgramApiKey: string
  deepgramModel: string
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
  hexInstalled: boolean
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
  const {
    engine,
    activeModel,
    language,
    livePreview,
    microphoneId,
    callIntent,
    hexPath,
    customCliCommand,
    apiUrl,
    apiModel,
    apiKey,
    deepgramApiKey,
    deepgramModel,
  } = await getWhisperStatus()
  const config: WhisperConfig = {
    engine,
    model: activeModel,
    language,
    livePreview,
    microphoneId,
    callIntent,
    hexPath,
    customCliCommand,
    apiUrl,
    apiModel,
    apiKey,
    deepgramApiKey,
    deepgramModel,
    ...patch,
  }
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

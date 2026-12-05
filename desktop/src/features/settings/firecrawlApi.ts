import { invoke } from '@tauri-apps/api/core'

const GET_STATUS_COMMAND = 'get_firecrawl_status'
const SAVE_SETTINGS_COMMAND = 'save_firecrawl_settings'

export type FirecrawlConsent = 'pending' | 'granted' | 'declined'
export type FirecrawlBackend = 'api_key' | 'local' | 'keyless'

export interface FirecrawlStatus {
  consent: FirecrawlConsent
  backend: FirecrawlBackend
  hasApiKey: boolean
  localAvailable: boolean
  npxAvailable: boolean
}

export function fetchFirecrawlStatus(): Promise<FirecrawlStatus> {
  return invoke<FirecrawlStatus>(GET_STATUS_COMMAND)
}

/** `apiKey` ausente mantém a chave gravada; texto vazio a remove. */
export function saveFirecrawlSettings(consent: FirecrawlConsent, apiKey?: string): Promise<FirecrawlStatus> {
  return invoke<FirecrawlStatus>(SAVE_SETTINGS_COMMAND, { consent, apiKey })
}

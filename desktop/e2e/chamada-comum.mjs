// Apoio dos E2E de chamada de voz: Whisper local no app isolado e leitura do que chegou aos agentes (CLI falsa).
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const APP_DATA = join(process.env.APPDATA, process.env.IDENTIFIER)
const WHISPER_BIN = process.env.E2E_WHISPER_BIN ?? join(process.env.APPDATA, 'com.vokia.desktop', 'whisper', 'bin')
const WHISPER_MODEL = process.env.E2E_WHISPER_MODEL
const MODEL_URL = 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin'

export async function installWhisper() {
  cpSync(WHISPER_BIN, join(APP_DATA, 'whisper', 'bin'), { recursive: true })
  const models = join(APP_DATA, 'whisper', 'models')
  mkdirSync(models, { recursive: true })
  const target = join(models, 'ggml-base.bin')
  if (WHISPER_MODEL) return copyFileSync(WHISPER_MODEL, target)
  const response = await fetch(MODEL_URL)
  if (!response.ok) throw new Error(`download do modelo falhou: ${response.status}`)
  writeFileSync(target, Buffer.from(await response.arrayBuffer()))
}

// Tudo que chegou aos agentes, na ordem.
export function agentTurns() {
  const path = join(process.env.FAKE_CLAUDE_DIR, 'fake-log.jsonl')
  if (!existsSync(path)) return []
  return readFileSync(path, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line))
}

export const agentMessages = () => agentTurns().map((turn) => turn.message ?? '')

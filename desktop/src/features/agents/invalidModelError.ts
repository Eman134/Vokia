// Frases que os CLIs devolvem quando o modelo configurado não existe no provedor.
const INVALID_MODEL_PHRASES = ['invalid model selection', 'is not recognized as a known model']
const AGENT_TAG = /\[agent:([^\]]+)\]/i

export function isInvalidModelError(message: string): boolean {
  const lower = message.toLowerCase()
  return INVALID_MODEL_PHRASES.some((phrase) => lower.includes(phrase))
}

export function invalidModelAgentId(message: string): string | undefined {
  return AGENT_TAG.exec(message)?.[1]?.trim() || undefined
}

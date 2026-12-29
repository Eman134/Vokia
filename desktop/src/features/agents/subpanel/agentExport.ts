import type { AgentProfile } from '../../team/teamApi'

const JSON_INDENT = 2
const JSON_MIME = 'application/json'

// Perfil portátil do agente: só o que outro Vokia precisa para recriá-lo, sem id nem estado.
export function exportedProfileJson(agent: AgentProfile): string {
  const payload = {
    name: agent.name,
    role: agent.role,
    title: agent.title ?? null,
    description: agent.description ?? null,
    avatar: agent.avatar,
    chatColor: agent.chatColor ?? null,
    cli: agent.cli,
    model: agent.model,
    modelTier: agent.modelTier ?? null,
    reasoningEffort: agent.reasoningEffort ?? null,
    followDefaultLlm: agent.followDefaultLlm,
    fallback: agent.fallback,
    economyModel: agent.economyModel ?? null,
    extraInstructions: agent.extraInstructions,
    extraDirs: agent.extraDirs ?? [],
    notificationMode: agent.notificationMode ?? 'default',
    backupMode: agent.backupMode ?? 'global',
  }
  return JSON.stringify(payload, null, JSON_INDENT)
}

export function downloadJson(json: string, fileName: string): void {
  const url = URL.createObjectURL(new Blob([json], { type: JSON_MIME }))
  const link = document.createElement('a')
  link.href = url
  link.download = fileName
  link.click()
  URL.revokeObjectURL(url)
}

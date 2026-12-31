import type { AgentDraft, AgentProfile } from '../../team/teamApi'

export function buildDraft(agent: AgentProfile, changes: Partial<AgentDraft> = {}): AgentDraft {
  return {
    name: agent.name,
    role: agent.role,
    roleId: agent.roleId ?? null,
    avatar: agent.avatar,
    cli: agent.cli,
    model: agent.model,
    modelTier: agent.modelTier ?? null,
    reasoningEffort: agent.reasoningEffort ?? null,
    command: agent.command,
    followDefaultLlm: agent.followDefaultLlm,
    fallback: agent.fallback,
    economyModel: agent.economyModel ?? null,
    title: agent.title ?? null,
    description: agent.description ?? null,
    chatColor: agent.chatColor ?? null,
    extraDirs: agent.extraDirs ?? [],
    notificationMode: agent.notificationMode ?? null,
    backupMode: agent.backupMode ?? null,
    ...changes,
  }
}

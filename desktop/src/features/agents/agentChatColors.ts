import { t } from '../../i18n'

export interface AgentChatColorOption {
  id: string
  label: string
  swatchClass: string
  borderClass: string
}

export const AGENT_CHAT_COLORS: readonly AgentChatColorOption[] = [
  { id: 'accent', get label() { return t('agents.chatColors.accent') }, swatchClass: 'bg-accent', borderClass: 'border-accent' },
  { id: 'project-rose', get label() { return t('agents.chatColors.projectRose') }, swatchClass: 'bg-project-rose', borderClass: 'border-project-rose' },
  { id: 'project-peach', get label() { return t('agents.chatColors.projectPeach') }, swatchClass: 'bg-project-peach', borderClass: 'border-project-peach' },
  { id: 'project-yellow', get label() { return t('agents.chatColors.projectYellow') }, swatchClass: 'bg-project-yellow', borderClass: 'border-project-yellow' },
  { id: 'project-green', get label() { return t('agents.chatColors.projectGreen') }, swatchClass: 'bg-project-green', borderClass: 'border-project-green' },
  { id: 'project-teal', get label() { return t('agents.chatColors.projectTeal') }, swatchClass: 'bg-project-teal', borderClass: 'border-project-teal' },
  { id: 'project-blue', get label() { return t('agents.chatColors.projectBlue') }, swatchClass: 'bg-project-blue', borderClass: 'border-project-blue' },
  { id: 'project-purple', get label() { return t('agents.chatColors.projectPurple') }, swatchClass: 'bg-project-purple', borderClass: 'border-project-purple' },
  { id: 'project-pink', get label() { return t('agents.chatColors.projectPink') }, swatchClass: 'bg-project-pink', borderClass: 'border-project-pink' },
]

export function findChatColor(id: string | null | undefined): AgentChatColorOption | null {
  if (!id) return null
  return AGENT_CHAT_COLORS.find((option) => option.id === id) ?? null
}

import type { AvatarExpression } from '../identities/avatarProfiles'
import type { AgentState } from './events'

export type AgentEmotion = 'base' | 'pensando' | 'atento' | 'sonolento' | 'preocupado' | 'comemorando'

export interface AgentEmotionInput {
  paused: boolean
  hasError: boolean
  needsUser: boolean
  state: AgentState
  justFinished: boolean
}

export function resolveAgentEmotion(input: AgentEmotionInput): AgentEmotion {
  if (input.paused) return 'sonolento'
  if (input.hasError) return 'preocupado'
  if (input.needsUser) return 'atento'
  if (input.state === 'thinking' || input.state === 'sending') return 'pensando'
  if (input.state === 'waiting') return 'atento'
  if (input.justFinished) return 'comemorando'
  return 'base'
}

export function emotionToExpression(emotion: AgentEmotion, baseExpression: AvatarExpression): AvatarExpression {
  return emotion === 'base' ? baseExpression : emotion
}

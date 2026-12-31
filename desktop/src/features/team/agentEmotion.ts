import type { AvatarExpression } from '../identities/avatarProfiles'
import {
  resolveAgentVisualState,
  type AgentVisualState,
  type AgentVisualStateInput,
} from './agentVisualState'
import type { AgentState } from './events'

export {
  resolveAgentVisualState,
  type AgentVisualState,
  type AgentVisualStateInput,
}

export type AgentEmotion = 'base' | 'pensando' | 'atento' | 'sonolento' | 'preocupado' | 'comemorando'

export interface AgentEmotionInput {
  paused: boolean
  hasError: boolean
  needsUser: boolean
  state: AgentState
  justFinished: boolean
}

const VISUAL_TO_EMOTION: Record<AgentVisualState['kind'], AgentEmotion> = {
  paused: 'sonolento',
  error: 'preocupado',
  permission: 'atento',
  decision: 'atento',
  stalled: 'preocupado',
  tool: 'pensando',
  responding: 'pensando',
  thinking: 'pensando',
  sending: 'pensando',
  waiting: 'atento',
  done: 'comemorando',
  idle: 'base',
}

export function resolveAgentEmotion(input: AgentEmotionInput): AgentEmotion {
  return VISUAL_TO_EMOTION[resolveAgentVisualState(input).kind]
}

export function emotionToExpression(emotion: AgentEmotion, baseExpression: AvatarExpression): AvatarExpression {
  return emotion === 'base' ? baseExpression : emotion
}

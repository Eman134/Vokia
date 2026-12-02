import type { StatusRule } from './types'

export const pausedRule: StatusRule = {
  status: 'paused',
  applies: (input) => Boolean(input.allPaused),
}

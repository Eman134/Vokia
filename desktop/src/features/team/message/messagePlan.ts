import type { TurnPlan, VokiaMessage } from '../events'

export function messagePlanOf(message: VokiaMessage): TurnPlan | undefined {
  if (message.from === 'user') return undefined
  const plan = message.activity?.plan
  return plan && plan.steps.length > 0 ? plan : undefined
}

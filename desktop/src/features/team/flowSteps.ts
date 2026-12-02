import { i18n, t } from '../../i18n'

export type FlowId = 'onboarding' | 'novo-projeto'

export function flowSteps(id: FlowId): readonly string[] {
  const locale = i18n.global.locale.value
  const messages = i18n.global.getLocaleMessage(locale) as {
    team?: { flow?: { steps?: Record<FlowId, readonly string[]> } }
  }
  return messages.team?.flow?.steps?.[id] ?? []
}

export function flowPlaceholder(id: FlowId): string {
  return t(`team.flow.placeholders.${id}`)
}

export function flowLabel(id: FlowId): string {
  return t(`team.flow.labels.${id}`)
}

export const FLOW_STEPS: Record<FlowId, readonly string[]> = {
  get onboarding() {
    return flowSteps('onboarding')
  },
  get 'novo-projeto'() {
    return flowSteps('novo-projeto')
  },
}

export const FLOW_PLACEHOLDER: Record<FlowId, string> = {
  get onboarding() {
    return flowPlaceholder('onboarding')
  },
  get 'novo-projeto'() {
    return flowPlaceholder('novo-projeto')
  },
}

export const FLOW_LABEL: Record<FlowId, string> = {
  get onboarding() {
    return flowLabel('onboarding')
  },
  get 'novo-projeto'() {
    return flowLabel('novo-projeto')
  },
}

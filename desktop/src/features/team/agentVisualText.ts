import { formatVisualStateText, type AgentVisualState, type VisualTextParams } from './agentVisualState'

type VisualWithParams = Pick<AgentVisualState, 'textParams'>

export function textNamesAgent(visual: VisualWithParams, agentName: string): boolean {
  return visual.textParams?.name === agentName
}

export function withAgentName(agentName: string, visual: VisualWithParams, text: string, separator: string): string {
  return textNamesAgent(visual, agentName) ? text : `${agentName}${separator}${text}`
}

// O leitor de tela relê a região a cada mudança de texto: o tempo de Travado? fica só na tela.
export function announcementTextOf(
  visual: AgentVisualState,
  agentName: string,
  translate: (key: string, params?: VisualTextParams) => string,
): string {
  const text = visual.kind === 'stalled' ? translate(visual.labelKey) : formatVisualStateText(visual, translate)
  return withAgentName(agentName, visual, text, ': ')
}

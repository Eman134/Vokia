import { i18n } from '../../i18n'
import type { DecisionKind, DecisionQuestion } from '../team/events'

const t = (key: string, params?: Record<string, unknown>) =>
  params ? i18n.global.t(key, params) : i18n.global.t(key)

export type CardKind = DecisionKind | 'permissao'

export const UNDO_WINDOW_MS = 8000

export function panelTitleFor(count: number): string {
  return count === 1 ? t('decisions.panelTitleSingular') : t('decisions.panelTitle')
}

export const DECISIONS_COPY = {
  get resolvedTitle() { return t('decisions.resolvedTitle') },
  get undo() { return t('decisions.undo') },
  get emptyTitle() { return t('decisions.emptyTitle') },
  get emptyText() { return t('decisions.emptyText') },
  get chooseHint() { return t('decisions.chooseHint') },
  get choose() { return t('decisions.choose') },
  get answer() { return t('decisions.answer') },
  get otherFieldLabel() { return t('decisions.otherFieldLabel') },
}

export const PERMISSION_ALLOW = 'allow'
export const PERMISSION_DENY = 'deny'
export const PERMISSION_ALWAYS = 'always'

export const KIND_LABELS: Record<CardKind, string> = {
  get aprovacao() { return t('decisions.kind.aprovacao') },
  get escolha() { return t('decisions.kind.escolha') },
  get pergunta() { return t('decisions.kind.pergunta') },
  get revisao() { return t('decisions.kind.revisao') },
  get validacao() { return t('decisions.kind.validacao') },
  get consentimento() { return t('decisions.kind.consentimento') },
  get acao_manual() { return t('decisions.kind.acao_manual') },
  get plano() { return t('decisions.kind.plano') },
  get fast_path() { return t('decisions.kind.fast_path') },
  get permissao() { return t('decisions.kind.permissao') },
}

export const VALIDATION_RETURN_MESSAGE = (agent: string): string => t('decisions.returnedTo', { agent })

export type ActionVariant = 'approve' | 'danger' | 'quiet'

export interface CardAction {
  id: string
  readonly label: string
  variant: ActionVariant
  readonly answer: string
  message: (agent: string, subject: string) => string
  disabled?: boolean
  // Ação que exige motivo: a resposta vai como "<answer>: <motivo>".
  motive?: boolean
}

const APPROVE_ACTION: CardAction = {
  id: 'approve',
  get label() { return t('decisions.approve') },
  variant: 'approve',
  get answer() { return t('decisions.approvedAnswer') },
  message: (agent, subject) => t('decisions.approvedMessage', { agent, subject }),
}

const DENY_ACTION: CardAction = {
  id: 'deny',
  get label() { return t('decisions.deny') },
  variant: 'danger',
  get answer() { return t('decisions.deniedAnswer') },
  message: (agent, subject) => t('decisions.deniedMessage', { agent, subject }),
}

const ALWAYS_ACTION: CardAction = {
  id: 'always',
  get label() { return t('decisions.alwaysInProject') },
  variant: 'quiet',
  get answer() { return t('decisions.alwaysAnswer') },
  message: (_agent, subject) => t('decisions.alwaysMessage', { subject }),
}

// Espelham CONSENT_ALLOW/CONSENT_DENY de src-tauri/src/orchestrator/firecrawl_consent.rs: o backend compara o texto exato.
export const CONSENT_ALLOW_ANSWER = 'Ativar Firecrawl'
export const CONSENT_DENY_ANSWER = 'Não ativar'
// Espelham COMMAND_CONFIRM_ALLOW/COMMAND_CONFIRM_DENY de src-tauri/src/orchestrator/command_consent.rs.
export const COMMAND_CONFIRM_ALLOW_ANSWER = 'Confirmar ação'
export const COMMAND_CONFIRM_DENY_ANSWER = 'Cancelar'

export function isCommandConfirmation(kind: CardKind, options: readonly string[]): boolean {
  return (
    kind === 'consentimento' &&
    options.includes(COMMAND_CONFIRM_ALLOW_ANSWER) &&
    options.includes(COMMAND_CONFIRM_DENY_ANSWER)
  )
}

const COMMAND_CONFIRM_ACTIONS: readonly CardAction[] = [
  {
    id: 'command-confirm-allow',
    get label() { return t('decisions.commandConfirmAllow') },
    variant: 'approve',
    answer: COMMAND_CONFIRM_ALLOW_ANSWER,
    message: (agent, subject) => t('decisions.commandConfirmedMessage', { agent, subject }),
  },
  {
    id: 'command-confirm-deny',
    get label() { return t('decisions.commandConfirmDeny') },
    variant: 'danger',
    answer: COMMAND_CONFIRM_DENY_ANSWER,
    message: (agent, subject) => t('decisions.commandCancelledMessage', { agent, subject }),
  },
]

const CONSENT_ACTIONS: readonly CardAction[] = [
  {
    id: 'consent-allow',
    get label() { return t('decisions.consentAllow') },
    variant: 'approve',
    answer: CONSENT_ALLOW_ANSWER,
    message: (agent) => t('decisions.consentAllowedMessage', { agent }),
  },
  {
    id: 'consent-deny',
    get label() { return t('decisions.consentDeny') },
    variant: 'danger',
    answer: CONSENT_DENY_ANSWER,
    message: (agent) => t('decisions.consentDeniedMessage', { agent }),
  },
]

// Espelham CHECKPOINT_APPROVE/CHECKPOINT_ADJUST de src-tauri/src/orchestrator/checkpoint.rs: o backend compara o texto exato.
export const CHECKPOINT_APPROVE_ANSWER = 'Aprovar'
export const CHECKPOINT_ADJUST_ANSWER = 'Ajustar'
// A resposta da ação manual volta como texto ao agente, que trabalha em português.
const MANUAL_DONE_ANSWER = 'Feito'
const MANUAL_BLOCKED_ANSWER = 'Não consigo'

// Ponto de revisão de etapa: o backend abre a revisão com exatamente estas duas opções.
export function isCheckpoint(kind: CardKind, options: readonly string[]): boolean {
  return kind === 'revisao' && options.includes(CHECKPOINT_APPROVE_ANSWER) && options.includes(CHECKPOINT_ADJUST_ANSWER)
}

const CHECKPOINT_ACTIONS: readonly CardAction[] = [
  {
    id: 'checkpoint-approve',
    get label() { return t('decisions.checkpointApprove') },
    variant: 'approve',
    answer: CHECKPOINT_APPROVE_ANSWER,
    message: (agent, subject) => t('decisions.checkpointApprovedMessage', { agent, subject }),
  },
  {
    id: 'checkpoint-adjust',
    get label() { return t('decisions.checkpointAdjust') },
    variant: 'quiet',
    answer: CHECKPOINT_ADJUST_ANSWER,
    message: (agent, subject) => t('decisions.checkpointAdjustMessage', { agent, subject }),
    motive: true,
  },
]

const MANUAL_ACTIONS: readonly CardAction[] = [
  {
    id: 'manual-done',
    get label() { return t('decisions.manualDone') },
    variant: 'approve',
    answer: MANUAL_DONE_ANSWER,
    message: (agent, subject) => t('decisions.manualDoneMessage', { agent, subject }),
  },
  {
    id: 'manual-blocked',
    get label() { return t('decisions.manualBlocked') },
    variant: 'quiet',
    answer: MANUAL_BLOCKED_ANSWER,
    message: (agent, subject) => t('decisions.manualBlockedMessage', { agent, subject }),
    motive: true,
  },
]

// Espelham PLAN_APPROVE/PLAN_ADJUST de src-tauri/src/orchestrator/plan_approval.rs: o backend compara o texto exato.
export const PLAN_APPROVE_ANSWER = 'Aprovar plano'
export const PLAN_ADJUST_ANSWER = 'Ajustar'

const PLAN_ACTIONS: readonly CardAction[] = [
  {
    id: 'plan-approve',
    get label() { return t('decisions.planApprove') },
    variant: 'approve',
    answer: PLAN_APPROVE_ANSWER,
    message: (agent, subject) => t('decisions.planApprovedMessage', { agent, subject }),
  },
  {
    id: 'plan-adjust',
    get label() { return t('decisions.planAdjust') },
    variant: 'quiet',
    answer: PLAN_ADJUST_ANSWER,
    message: (agent, subject) => t('decisions.planAdjustMessage', { agent, subject }),
    motive: true,
  },
]

const PERMISSION_ACTIONS: readonly CardAction[] = [
  { ...APPROVE_ACTION, answer: PERMISSION_ALLOW },
  { ...DENY_ACTION, answer: PERMISSION_DENY },
  { ...ALWAYS_ACTION, answer: PERMISSION_ALWAYS },
]

export function actionsFor(kind: CardKind, _agent: string, options: readonly string[] = []): CardAction[] {
  if (isCheckpoint(kind, options)) return [...CHECKPOINT_ACTIONS]
  if (isCommandConfirmation(kind, options)) return [...COMMAND_CONFIRM_ACTIONS]
  switch (kind) {
    case 'aprovacao':
      return [APPROVE_ACTION, DENY_ACTION, ALWAYS_ACTION]
    case 'permissao':
      return [...PERMISSION_ACTIONS]
    case 'consentimento':
      return [...CONSENT_ACTIONS]
    case 'acao_manual':
      return [...MANUAL_ACTIONS]
    case 'plano':
      return [...PLAN_ACTIONS]
    case 'revisao':
    case 'validacao':
      return []
    case 'escolha':
    case 'pergunta':
    case 'fast_path':
      return []
  }
}

export function optionMessage(kind: DecisionKind, agent: string, answer: string): string {
  return kind === 'escolha'
    ? t('decisions.choiceMessage', { agent, answer })
    : t('decisions.questionMessage', { agent, answer })
}

export function acceptsTypedAnswer(kind: CardKind, _optionCount: number): boolean {
  return kind === 'escolha' || kind === 'pergunta' || kind === 'fast_path'
}

export function motiveAnswer(action: CardAction, motive: string): string {
  return `${action.answer}: ${motive.trim()}`
}

export function chosenAnswer(selected: string | null, typed: string): string {
  return typed.trim() || (selected ?? '')
}

// Resposta de uma pergunta da rodada: opções marcadas e texto livre se somam.
export interface RoundAnswer {
  selected: string[]
  text: string
}

export function emptyRoundAnswers(questions: readonly DecisionQuestion[]): RoundAnswer[] {
  return questions.map(() => ({ selected: [], text: '' }))
}

// Seleção única troca a opção; múltipla liga e desliga.
export function toggleRoundOption(question: DecisionQuestion, answer: RoundAnswer, option: string): RoundAnswer {
  if (!question.multi) {
    return { ...answer, selected: answer.selected.includes(option) ? [] : [option] }
  }
  const selected = answer.selected.includes(option)
    ? answer.selected.filter((chosen) => chosen !== option)
    : question.options.filter((candidate) => candidate === option || answer.selected.includes(candidate))
  return { ...answer, selected }
}

// wants_promotion (src-tauri/src/orchestrator/flow/fast_path.rs) reconhece a promoção pela palavra "card", nos dois idiomas.
const fastPathOptions = (): readonly string[] => [t('decisions.fastPathRun'), t('decisions.fastPathPromote')]

export function choiceOptions(kind: CardKind, options: readonly string[]): readonly string[] {
  return kind === 'fast_path' && options.length === 0 ? fastPathOptions() : options
}

// A resposta da rodada é gravada como JSON; na tela ela volta a ser texto.
export function answerLabel(questions: readonly DecisionQuestion[], answer: string): string {
  if (questions.length === 0) return answer
  try {
    const parsed = JSON.parse(answer) as RoundAnswer[]
    return parsed.map(roundAnswerSummary).filter(Boolean).join(' · ')
  } catch {
    // Rodada respondida direto na conversa guarda o texto do usuário, não JSON.
    return answer
  }
}

export function roundAnswerSummary(answer: RoundAnswer): string {
  const typed = answer.text.trim()
  return [...answer.selected, ...(typed ? [typed] : [])].join(', ')
}

// O backend valida este JSON contra as perguntas da rodada antes de fechar a decisão.
export function roundAnswerPayload(answers: readonly RoundAnswer[]): string {
  return JSON.stringify(answers.map((answer) => ({ selected: answer.selected, text: answer.text.trim() })))
}

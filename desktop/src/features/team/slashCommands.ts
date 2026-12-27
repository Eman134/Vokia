import { t } from '../../i18n'
import { findTrigger, type TriggerMatch } from './composerMentions'

// O que a lista do campo mostra: comando do Vokia ou do provedor da thread.
export interface MenuCommand {
  id: string
  description: string
  enabled: boolean
  argumentHint?: string | null
}

export interface SlashCommand extends MenuCommand {
  id: 'plano' | 'revisar' | 'pausar' | 'lembrar' | 'setup' | 'triar' | 'iniciar' | 'btw'
  prompt?: string
  action?: 'setup' | 'triar' | 'iniciar' | 'btw' | 'pausar' | 'lembrar'
}

export const SLASH_COMMANDS: readonly SlashCommand[] = [
  {
    id: 'btw',
    get description() {
      return t('team.slashCommands.btw.description')
    },
    enabled: true,
    action: 'btw',
  },
  {
    id: 'plano',
    get description() {
      return t('team.slashCommands.plano.description')
    },
    enabled: true,
    get prompt() {
      return t('team.slashCommands.plano.prompt')
    },
  },
  {
    id: 'revisar',
    get description() {
      return t('team.slashCommands.revisar.description')
    },
    enabled: true,
    get prompt() {
      return t('team.slashCommands.revisar.prompt')
    },
  },
  {
    id: 'pausar',
    get description() {
      return t('team.slashCommands.pausar.description')
    },
    enabled: true,
    action: 'pausar',
  },
  {
    id: 'lembrar',
    get description() {
      return t('team.slashCommands.lembrar.description')
    },
    enabled: true,
    action: 'lembrar',
  },
  {
    id: 'setup',
    get description() {
      return t('team.slashCommands.setup.description')
    },
    enabled: true,
    action: 'setup',
  },
  {
    id: 'triar',
    get description() {
      return t('team.slashCommands.triar.description')
    },
    enabled: true,
    action: 'triar',
  },
  {
    id: 'iniciar',
    get description() {
      return t('team.slashCommands.iniciar.description')
    },
    enabled: true,
    action: 'iniciar',
  },
]

export const COMMAND_TRIGGER = '/'

const COMMAND_PATTERN = /^\/(\S+)(?:\s+([\s\S]*))?$/

export function findCommandTrigger(text: string, caret: number): TriggerMatch | null {
  const match = findTrigger(text, caret, COMMAND_TRIGGER)
  return match?.start === 0 ? match : null
}

export function parseLocalCommand(
  text: string,
): { action: 'setup' | 'triar' | 'iniciar' | 'btw' | 'pausar' | 'lembrar'; arg: string } | null {
  const match = COMMAND_PATTERN.exec(text.trim())
  if (match === null) return null
  const cmd = match[1]
  if (
    cmd !== 'setup' &&
    cmd !== 'triar' &&
    cmd !== 'iniciar' &&
    cmd !== 'btw' &&
    cmd !== 'pausar' &&
    cmd !== 'lembrar'
  ) {
    return null
  }
  return { action: cmd, arg: (match[2] ?? '').trim() }
}

export function parseBtwTarget(
  arg: string,
  agents: readonly { id: string; name: string }[],
): { agentId: string | null; question: string } {
  const trimmed = arg.trim()
  if (!trimmed.startsWith('@')) {
    return { agentId: null, question: trimmed }
  }
  const afterAt = trimmed.slice(1)
  const lowerAfterAt = afterAt.toLowerCase()
  const candidates = agents
    .flatMap((agent) => [
      { id: agent.id, token: agent.name.trim() },
      { id: agent.id, token: agent.id.trim() },
    ])
    .filter((entry) => entry.token.length > 0)
    .sort((a, b) => b.token.length - a.token.length)

  for (const candidate of candidates) {
    const tokenLower = candidate.token.toLowerCase()
    if (!lowerAfterAt.startsWith(tokenLower)) continue
    const boundary = afterAt[candidate.token.length]
    if (boundary === undefined || /[\s:,]/.test(boundary)) {
      const rest = afterAt
        .slice(candidate.token.length)
        .replace(/^[\s:,]+/, '')
        .trim()
      return { agentId: candidate.id, question: rest }
    }
  }
  return { agentId: null, question: trimmed }
}

export function expandCommand(text: string): { text: string } | null {
  const match = COMMAND_PATTERN.exec(text.trim())
  if (match === null) {
    return null
  }
  const command = SLASH_COMMANDS.find((candidate) => candidate.id === match[1])
  if (command?.enabled !== true || command.prompt === undefined) {
    return null
  }
  return { text: `${command.prompt}${match[2] ?? ''}`.trimEnd() }
}

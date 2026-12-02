import { t } from '../../i18n'
import { findTrigger, type TriggerMatch } from './composerMentions'

export interface SlashCommand {
  id: 'plano' | 'revisar' | 'pausar' | 'lembrar' | 'setup' | 'triar' | 'iniciar' | 'btw'
  description: string
  enabled: boolean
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

import { t } from '../../i18n'

// Mesmo prefixo de BRANCH_PREFIX em src-tauri/src/projects/worktree.rs.
const WORKTREE_BRANCH_PREFIX = 'vokia/'
// Texto de WorktreeError::NameConflict; o nome do item vem no grupo.
const NAME_CONFLICT_PATTERN = /Outro item já usa o nome (\S+) para branch e pasta/

export const FIX_LABEL = 'Fix'
export function fixSentText(): string {
  return t('balloon.worktreeFix.sent')
}

export function worktreeConflictName(message: string): string | undefined {
  return NAME_CONFLICT_PATTERN.exec(message)?.[1]
}

export function buildWorktreeFixPrompt(name: string, message: string): string {
  return t('balloon.worktreeFix.prompt', {
    message,
    prefix: WORKTREE_BRANCH_PREFIX,
    name,
  })
}

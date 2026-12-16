import type { WorkspaceDiffLine, WorkspaceGitFileStatus } from '../../workspaceTree/workspaceTreeApi'

export const DIFF_STATUS_BADGE: Record<WorkspaceGitFileStatus, { code: string; cls: string }> = {
  modified: { code: 'M', cls: 'bg-warn-soft text-warn-text' },
  added: { code: 'A', cls: 'bg-ok-soft text-ok' },
  deleted: { code: 'D', cls: 'bg-danger/15 text-danger' },
  renamed: { code: 'R', cls: 'bg-accent-soft text-accent' },
  untracked: { code: 'U', cls: 'bg-surface-2 text-muted' },
}

export const DIFF_LINE_CLASSES: Record<WorkspaceDiffLine['kind'], string> = {
  add: 'bg-ok-soft/75 text-ink',
  del: 'bg-danger/12 text-ink',
  hunk: 'bg-accent-soft/60 text-accent font-medium',
  ctx: 'text-muted',
}

export const DIFF_LINE_SIGN: Record<WorkspaceDiffLine['kind'], string> = { add: '+', del: '−', hunk: ' ', ctx: ' ' }

export const SELECTED_ROW_CLASSES = 'bg-accent-soft text-ink font-medium'
export const IDLE_ROW_CLASSES = 'text-muted hover:bg-hover hover:text-ink'
export const PICKER_LABEL_CLASSES = 'inline-flex items-center gap-1.5 rounded-sm border border-line bg-surface px-2 py-1 text-small text-muted'
export const FIELD_CLASSES = 'rounded-sm border border-line bg-surface px-2.5 py-1.5 text-small text-ink outline-none focus:border-accent'

export function causeMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause)
}

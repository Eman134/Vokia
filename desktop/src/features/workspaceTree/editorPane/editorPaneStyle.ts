import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import type { WorkspaceGitFileStatus } from '../workspaceTreeApi'

export const ICONS = {
  split: 'M2 2.5h12v11H2zM8 2.5v11',
  full: 'M2.5 5.5v-3h3M10.5 2.5h3v3M13.5 10.5v3h-3M5.5 13.5h-3v-3',
  collapse: 'M3.5 8h9M9 4.5 12.5 8 9 11.5',
  close: 'M4.5 4.5 11.5 11.5M11.5 4.5 4.5 11.5',
  edit: 'M11.2 2.6 13.4 4.8 5.6 12.6 3 13.2 3.6 10.6Z',
  discard: 'M4 6.5h6.2a3.2 3.2 0 1 1 0 6.4H7M6.4 4.1 4 6.5l2.4 2.4',
  save: 'M3 2.5h8.2l2.3 2.3v8.7H3zM5.2 2.5v3.3h4.8V2.5M5.2 13.5V9.2h5.6v4.3',
  pin: 'M5.5 2.5h5M6 2.5v4L4.5 9h7L10 6.5v-4M8 9v4.5',
} as const

export const ICON_BUTTON_CLASSES = `grid size-7 cursor-pointer place-items-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`
export const CODE_SCROLL_CLASSES = 'h-full overflow-auto py-3 font-mono text-small leading-relaxed'
export const NOTICE_CLASSES = 'flex h-full items-center justify-center p-6 text-caption text-muted'

// Letra da aba e selo do cabeçalho: a letra segue a convenção do git, igual nos dois idiomas.
export const STATUS_BADGE: Record<WorkspaceGitFileStatus, { letter: string; className: string; pillClassName: string }> = {
  modified: { letter: 'M', className: 'text-warn', pillClassName: 'bg-warn/15 text-warn' },
  added: { letter: 'A', className: 'text-ok', pillClassName: 'bg-ok-soft text-ok' },
  untracked: { letter: 'U', className: 'text-ok', pillClassName: 'bg-ok-soft text-ok' },
  deleted: { letter: 'D', className: 'text-danger', pillClassName: 'bg-danger/15 text-danger' },
  renamed: { letter: 'R', className: 'text-accent', pillClassName: 'bg-accent-soft text-accent' },
}

const BYTES_PER_KB = 1024
const BYTES_PER_MB = BYTES_PER_KB * 1024

export function formatBytes(bytes: number): string {
  if (bytes < BYTES_PER_KB) return `${bytes} B`
  if (bytes < BYTES_PER_MB) return `${(bytes / BYTES_PER_KB).toFixed(1)} KB`
  return `${(bytes / BYTES_PER_MB).toFixed(1)} MB`
}

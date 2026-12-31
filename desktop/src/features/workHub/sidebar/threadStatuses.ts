// Conversa sem card é "chat"; as demais seguem a coluna do card. A ordem é a do filtro.
export const THREAD_STATUSES = ['chat', 'in-progress', 'in-review', 'ready', 'backlog', 'done'] as const
export type SidebarStatus = (typeof THREAD_STATUSES)[number]

export interface StatusLook {
  labelKey: string
  path: string
  colorClass: string
}

export const STATUS_LOOKS: Record<SidebarStatus, StatusLook> = {
  chat: {
    labelKey: 'sidebar.status.chat',
    path: 'M2.5 3.5h11v7.5H7.5L4.5 13.5V11h-2z',
    colorClass: 'text-muted',
  },
  'in-progress': {
    labelKey: 'sidebar.status.inProgress',
    path: 'M4.5 3.5l7 4.5-7 4.5z',
    colorClass: 'text-accent',
  },
  'in-review': {
    labelKey: 'sidebar.status.inReview',
    path: 'M2 8s2.4-4 6-4 6 4 6 4-2.4 4-6 4-6-4-6-4z M8 6.3a1.7 1.7 0 1 0 0 3.4 1.7 1.7 0 0 0 0-3.4z',
    colorClass: 'text-warn',
  },
  ready: {
    labelKey: 'sidebar.status.ready',
    path: 'M8 3.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9z M6.2 8.2l1.3 1.3 2.5-2.7',
    colorClass: 'text-project-teal',
  },
  backlog: {
    labelKey: 'sidebar.status.backlog',
    path: 'M8 3.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9z',
    colorClass: 'text-muted',
  },
  done: {
    labelKey: 'sidebar.status.done',
    path: 'M3.5 8.5l3 3 6-6.5',
    colorClass: 'text-ok',
  },
}

export const WORKING_ICON_PATH = 'M8 2.5A5.5 5.5 0 1 1 2.5 8'
export const RECENT_ICON_PATH = 'M8 3.5a4.5 4.5 0 1 0 4.5 4.5A4.5 4.5 0 0 0 8 3.5z M8 5.5v2.7l1.8 1.1'

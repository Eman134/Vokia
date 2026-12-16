import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useBacklog } from '../useBacklog'
import { useItemPlan } from '../useItemPlan'
import { useRunItem } from '../useRunItem'
import type { TaskItemState } from './useTaskItem'

export type TaskConfirmKind = 'archive' | 'delete' | 'discard-plan'

export interface TaskConfirmMeta {
  title: string
  message: string
  confirmLabel: string
  variant: 'primary' | 'danger'
}

// Confirmação das ações destrutivas do card; devolve o foco a quem pediu a ação.
export function useTaskConfirm(task: TaskItemState, closeModal: () => void) {
  const { t } = useI18n()
  const backlog = useBacklog()
  const itemPlan = useItemPlan()
  const runItem = useRunItem()
  const pending = ref<TaskConfirmKind | null>(null)
  let origin: HTMLElement | null = null

  function open(kind: TaskConfirmKind): void {
    origin = document.activeElement instanceof HTMLElement ? document.activeElement : null
    pending.value = kind
  }

  function close(): void {
    pending.value = null
    origin?.focus()
    origin = null
  }

  async function accept(): Promise<void> {
    const kind = pending.value
    const current = task.item.value
    close()
    if (!kind || !current) return
    if (kind === 'discard-plan') {
      itemPlan.discard(current.id)
      return
    }
    if (task.isPlanBusy.value) itemPlan.cancel(current.id)
    if (task.isActiveRun.value) await runItem.stop(current.id)
    const cascade = Boolean(current.plan)
    closeModal()
    if (kind === 'archive') backlog.archive(current.id)
    else backlog.remove(current.id, cascade)
  }

  const meta = computed<TaskConfirmMeta | null>(() => {
    const withPlan = Boolean(task.item.value?.plan)
    switch (pending.value) {
      case 'archive':
        return {
          title: t('backlog.modal.archiveLabel'),
          message: t('backlog.modal.archiveMessage'),
          confirmLabel: t('backlog.modal.archiveConfirm'),
          variant: 'primary',
        }
      case 'delete':
        return {
          title: t('backlog.modal.deleteLabel'),
          message: withPlan ? t('backlog.modal.deleteCascadeMessage') : t('backlog.modal.deleteMessage'),
          confirmLabel: withPlan ? t('backlog.modal.deleteCascadeConfirm') : t('backlog.modal.deleteConfirm'),
          variant: 'danger',
        }
      case 'discard-plan':
        return {
          title: t('backlog.modal.discardPlanLabel'),
          message: t('backlog.modal.discardPlanMessage'),
          confirmLabel: t('backlog.modal.discardPlanLabel'),
          variant: 'danger',
        }
      default:
        return null
    }
  })

  return { pending, meta, open, close, accept }
}

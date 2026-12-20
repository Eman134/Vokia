<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useFeed } from '../../team/useFeed'
import { CONVERSATIONS_LABEL } from '../backlogTypes'
import { HEADER_PILL_CLASSES, MENU_ITEM_CLASSES, MENU_ITEM_DANGER_CLASSES, POPOVER_CLASSES } from './taskModalClasses'
import type { TaskConfirmKind } from './useTaskConfirm'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'

const props = defineProps<{ identifier: string; canDiscardPlan: boolean }>()
const emit = defineEmits<{ confirm: [kind: TaskConfirmKind]; openConversations: []; duplicate: [] }>()

const { t } = useI18n()
const feed = useFeed()
const root = ref<HTMLElement>()
const trigger = ref<HTMLButtonElement>()
const menu = usePopoverMenu(root, trigger)

async function copyIdentifier(): Promise<void> {
  menu.close()
  try {
    await navigator.clipboard.writeText(props.identifier)
    feed.notify(t('backlog.modal.idCopied', { id: props.identifier }))
  } catch {
    feed.notify(t('backlog.modal.idCopyFailed', { id: props.identifier }))
  }
}

function confirm(kind: TaskConfirmKind): void {
  menu.close()
  emit('confirm', kind)
}

function duplicate(): void {
  menu.close()
  emit('duplicate')
}

function openConversations(): void {
  menu.open.value = false
  emit('openConversations')
}
</script>

<template>
  <div ref="root" class="relative" @keydown.esc="menu.onEscape">
    <button
      ref="trigger"
      type="button"
      :aria-expanded="menu.open.value"
      aria-haspopup="menu"
      :aria-label="t('backlog.modal.moreActionsAria')"
      :title="t('backlog.modal.moreActionsTitle')"
      data-testid="task-more-actions"
      :class="HEADER_PILL_CLASSES"
      @click="menu.toggle()"
    >
      <svg viewBox="0 0 16 16" class="size-3.5" fill="currentColor" aria-hidden="true">
        <circle cx="3.5" cy="8" r="1.2" />
        <circle cx="8" cy="8" r="1.2" />
        <circle cx="12.5" cy="8" r="1.2" />
      </svg>
    </button>
    <div v-if="menu.open.value" role="menu" class="right-0 w-52" :class="POPOVER_CLASSES">
      <button type="button" role="menuitem" data-testid="task-copy-id" :class="MENU_ITEM_CLASSES" @click="copyIdentifier()">
        {{ t('backlog.modal.copyId') }}
      </button>
      <button type="button" role="menuitem" :class="MENU_ITEM_CLASSES" @click="openConversations()">
        {{ CONVERSATIONS_LABEL }}
      </button>
      <button type="button" role="menuitem" data-testid="task-duplicate" :class="MENU_ITEM_CLASSES" @click="duplicate()">
        {{ t('backlog.modal.duplicateLabel') }}
      </button>
      <button v-if="canDiscardPlan" type="button" role="menuitem" :class="MENU_ITEM_CLASSES" @click="confirm('discard-plan')">
        {{ t('backlog.modal.discardPlanLabel') }}
      </button>
      <div class="my-1 border-t border-line" />
      <button type="button" role="menuitem" :class="MENU_ITEM_CLASSES" @click="confirm('archive')">
        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" class="shrink-0 text-muted" aria-hidden="true">
          <rect x="1.8" y="2.5" width="12.4" height="3.2" rx="0.8" />
          <path d="M3 5.7v7.1c0 .5.4.9.9.9h8.2c.5 0 .9-.4.9-.9V5.7" />
          <path d="M6.3 8.8h3.4" />
        </svg>
        <span>{{ t('backlog.modal.archiveLabel') }}</span>
      </button>
      <button type="button" role="menuitem" :class="MENU_ITEM_DANGER_CLASSES" @click="confirm('delete')">
        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" class="shrink-0" aria-hidden="true">
          <path d="M2.5 4.2h11" />
          <path d="M5.8 4.2V2.9c0-.4.3-.7.7-.7h3c.4 0 .7.3.7.7v1.3" />
          <path d="M4.2 4.2l.6 8.8c0 .5.4.8.9.8h4.6c.5 0 .9-.3.9-.8l.6-8.8" />
          <path d="M6.7 7v4.2M9.3 7v4.2" />
        </svg>
        <span>{{ t('backlog.modal.deleteLabel') }}</span>
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import { useFeed } from '../useFeed'
import { ICON_BUTTON_CLASSES } from './conversationClasses'

const TRASH_PATHS = ['M3 6h18', 'M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2', 'M19 6v13a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6', 'M10 11v6', 'M14 11v6']
const POPUP_CLASSES = 'absolute right-0 top-full z-30 mt-1.5 flex w-64 flex-col gap-2.5 rounded-md border border-line bg-surface p-3 shadow-paper'

const emit = defineEmits<{ failed: [message: string] }>()

const { t } = useI18n()
const feed = useFeed()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const popup = usePopoverMenu(root, trigger)

// Trocar de conversa fecha a confirmação: ela valia para o fio anterior.
watch(() => feed.screen, () => (popup.open.value = false))

async function clear(): Promise<void> {
  popup.open.value = false
  try {
    await feed.clearFeed()
  } catch (error) {
    emit('failed', t('team.clearError', { error: String(error) }))
  }
}
</script>

<template>
  <div ref="root" class="relative flex items-center" @keydown.escape="popup.onEscape">
    <button
      ref="trigger"
      type="button"
      :class="ICON_BUTTON_CLASSES"
      :title="t('team.clearConversation')"
      :aria-label="t('team.clearConversation')"
      :aria-expanded="popup.open.value"
      data-testid="confirm-open"
      @click="popup.toggle"
    >
      <svg class="size-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path v-for="path in TRASH_PATHS" :key="path" :d="path" />
      </svg>
    </button>
    <div v-if="popup.open.value" role="dialog" :aria-label="t('team.clearConversation')" :class="POPUP_CLASSES">
      <div class="flex flex-col gap-0.5">
        <p class="text-caption font-semibold text-ink">{{ t('team.clearConversationTitle') }}</p>
        <p class="text-small text-muted">{{ t('team.clearConversationMessage') }}</p>
      </div>
      <div class="flex items-center justify-end gap-2">
        <UiButton variant="quiet" size="sm" data-testid="confirm-cancel" @press="popup.close">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="danger" size="sm" data-testid="confirm-accept" @press="clear">{{ t('team.clearAction') }}</UiButton>
      </div>
    </div>
  </div>
</template>

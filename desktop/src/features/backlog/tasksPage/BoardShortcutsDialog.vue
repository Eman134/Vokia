<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiModal from '../../../ui/UiModal.vue'
import { KBD_CLASSES } from './tasksPageClasses'

const SHORTCUTS: readonly { keys: readonly string[]; labelKey: string }[] = [
  { keys: ['N'], labelKey: 'backlog.modal.shortcutNew' },
  { keys: ['/'], labelKey: 'backlog.modal.shortcutSearch' },
  { keys: ['J', 'K'], labelKey: 'backlog.modal.shortcutNextPrev' },
  { keys: ['Enter'], labelKey: 'backlog.modal.shortcutOpen' },
  { keys: ['Ctrl+Shift+K'], labelKey: 'backlog.modal.shortcutQuickRun' },
  { keys: ['?'], labelKey: 'backlog.modal.shortcutHelp' },
]

defineEmits<{ close: [] }>()
const { t } = useI18n()
</script>

<template>
  <UiModal
    open
    size="sm"
    :title="t('backlog.modal.shortcutsTitle')"
    test-id="board-shortcuts-dialog"
    @close="$emit('close')"
  >
    <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-small">
      <template v-for="shortcut in SHORTCUTS" :key="shortcut.labelKey">
        <dt>
          <template v-for="(key, index) in shortcut.keys" :key="key">
            <template v-if="index > 0"> / </template>
            <kbd :class="KBD_CLASSES">{{ key }}</kbd>
          </template>
        </dt>
        <dd class="text-muted">{{ t(shortcut.labelKey) }}</dd>
      </template>
    </dl>
  </UiModal>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { KBD_CLASSES } from './tasksPageClasses'

const SHORTCUTS: readonly { keys: readonly string[]; labelKey: string }[] = [
  { keys: ['N'], labelKey: 'backlog.modal.shortcutNew' },
  { keys: ['/'], labelKey: 'backlog.modal.shortcutSearch' },
  { keys: ['J', 'K'], labelKey: 'backlog.modal.shortcutNextPrev' },
  { keys: ['Enter'], labelKey: 'backlog.modal.shortcutOpen' },
  { keys: ['Ctrl+Shift+K'], labelKey: 'backlog.modal.shortcutQuickRun' },
  { keys: ['?'], labelKey: 'backlog.modal.shortcutHelp' },
]
const ESCAPE_KEY_LABEL = 'Esc'

defineEmits<{ close: [] }>()
const { t } = useI18n()
</script>

<template>
  <Teleport to="body">
    <div
      class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4"
      role="dialog"
      aria-modal="true"
      data-testid="board-shortcuts-dialog"
      @click.self="$emit('close')"
      @keydown.esc.window="$emit('close')"
    >
      <div class="w-full max-w-sm rounded-md border border-line bg-surface p-4 shadow-paper">
        <div class="mb-3 flex items-center justify-between">
          <h3 class="text-body font-semibold text-ink">{{ t('backlog.modal.shortcutsTitle') }}</h3>
          <button type="button" class="cursor-pointer text-small text-muted hover:text-ink" @click="$emit('close')">
            {{ ESCAPE_KEY_LABEL }}
          </button>
        </div>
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
      </div>
    </div>
  </Teleport>
</template>

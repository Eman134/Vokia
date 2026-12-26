<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES, SELECTED_CHOICE_CLASSES } from '../../../ui/handDrawn'
import type { AgentNotificationMode } from '../../team/teamApi'
import { NOTIFICATION_NOTE } from '../agentesCopy'
import type { AgentPatch, SubpanelProps } from './subpanelTypes'

const DEFAULT_MODE: AgentNotificationMode = 'default'
const CHOICE_CLASSES = 'flex cursor-pointer flex-col gap-0.5 rounded-md border px-3.5 py-2.5 text-left disabled:cursor-not-allowed'
const CHOICE_ACTIVE_CLASSES = SELECTED_CHOICE_CLASSES
const CHOICE_IDLE_CLASSES = 'border-line bg-surface hover:bg-surface-2'

defineProps<SubpanelProps>()
const emit = defineEmits<{ patch: [changes: AgentPatch] }>()
const { t } = useI18n()

const options = computed<{ label: string; value: AgentNotificationMode; hint: string }[]>(() => [
  { label: t('agents.panel.notifyDefault'), value: 'default', hint: t('agents.subpanel.notifyDefaultHint') },
  { label: t('agents.panel.notifyNeedsMe'), value: 'needs_me', hint: t('agents.subpanel.notifyNeedsMeHint') },
  { label: t('agents.panel.notifyMute'), value: 'mute', hint: t('agents.subpanel.notifyMuteHint') },
])
</script>

<template>
  <div class="flex flex-col gap-3">
    <div class="flex flex-col gap-1.5">
      <button
        v-for="option in options"
        :key="option.value"
        type="button"
        :class="[
          CHOICE_CLASSES,
          INK_FOCUS_CLASSES,
          (agent.notificationMode ?? DEFAULT_MODE) === option.value ? CHOICE_ACTIVE_CLASSES : CHOICE_IDLE_CLASSES,
        ]"
        :disabled="saving || agent.builtin"
        @click="emit('patch', { notificationMode: option.value })"
      >
        <span class="text-control font-medium text-ink">{{ option.label }}</span>
        <span class="text-small text-muted">{{ option.hint }}</span>
      </button>
    </div>
    <p class="text-caption text-muted">{{ NOTIFICATION_NOTE }}</p>
  </div>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES, SELECTED_CHOICE_CLASSES } from '../../../ui/handDrawn'
import { AGENT_CHAT_COLORS, findChatColor } from '../agentChatColors'
import type { AgentPatch, SubpanelProps } from './subpanelTypes'

const OPTION_CLASSES = 'flex cursor-pointer disabled:cursor-not-allowed items-center gap-2.5 rounded-md border px-3 py-2 text-left text-caption text-ink'
const ACTIVE_CLASSES = SELECTED_CHOICE_CLASSES
const IDLE_CLASSES = 'border-line bg-surface hover:bg-surface-2'

const props = defineProps<SubpanelProps>()
const emit = defineEmits<{ patch: [changes: AgentPatch] }>()
const { t } = useI18n()

function optionClass(active: boolean): string[] {
  return [OPTION_CLASSES, INK_FOCUS_CLASSES, active ? ACTIVE_CLASSES : IDLE_CLASSES]
}

const isCurrent = (id: string) => findChatColor(props.agent.chatColor)?.id === id
</script>

<template>
  <div class="flex flex-col gap-3">
    <p class="text-caption text-muted">{{ t('agents.subpanel.chatColorHint') }}</p>
    <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
      <button type="button" :class="optionClass(!agent.chatColor)" :disabled="agent.builtin || saving" @click="emit('patch', { chatColor: null })">
        <span class="size-3.5 rounded-full border border-line bg-surface-2" aria-hidden="true" />
        <span>{{ t('common.none') }}</span>
      </button>
      <button
        v-for="color in AGENT_CHAT_COLORS"
        :key="color.id"
        type="button"
        :class="optionClass(isCurrent(color.id))"
        :disabled="agent.builtin || saving"
        @click="emit('patch', { chatColor: color.id })"
      >
        <span class="size-3.5 shrink-0 rounded-full border border-project-line" :class="color.swatchClass" aria-hidden="true" />
        <span class="truncate">{{ color.label }}</span>
      </button>
    </div>
  </div>
</template>

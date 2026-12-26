<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Play } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { useRoster } from '../../team/useRoster'
import type { EphemeralRuntimeTurn } from './ephemeralApi'

const props = defineProps<{
  turn: EphemeralRuntimeTurn
  providerLabel: string
  model?: string | null
}>()

const emit = defineEmits<{
  resume: []
  discard: []
}>()

const { t } = useI18n()
const roster = useRoster()

const agentId = computed(() => props.turn.agentId || props.turn.providerId || 'claude')
const agentName = computed(
  () => roster.nameOf(agentId.value) || props.turn.agentName || props.providerLabel,
)
const modelMeta = computed(() => {
  const model = props.turn.model || props.model
  if (model) return `${props.providerLabel} · ${model}`
  return agentName.value.toLowerCase() === props.providerLabel.toLowerCase() ? '' : props.providerLabel
})
</script>

<template>
  <div
    role="status"
    data-testid="ephemeral-turn-interrupted"
    class="flex min-w-0 items-start gap-2"
  >
    <span class="relative mt-0.5 flex shrink-0" aria-hidden="true">
      <AgentPortrait :who="agentId" :size="28" />
    </span>
    <div class="flex min-w-0 flex-1 flex-col gap-1.5">
      <div class="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-caption text-muted">
        <span class="font-semibold text-ink">{{ agentName }}</span>
        <span v-if="modelMeta" class="text-small text-muted">· {{ modelMeta }}</span>
        <span class="rounded-sm border border-warn/40 bg-warn/15 px-1.5 py-0.5 font-mono text-tiny font-semibold text-warn">
          {{ t('workHub.interruptedBadge') }}
        </span>
      </div>
      <div class="flex flex-wrap items-center gap-2 rounded-md border border-line bg-surface px-3 py-2 text-small text-muted">
        <span class="min-w-0 flex-1">{{ t('workHub.interruptedDescription') }}</span>
        <div class="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            data-testid="ephemeral-resume-turn"
            :class="[
              'inline-flex cursor-pointer items-center gap-1 rounded-sm border border-ink-pen/40 bg-accent-soft px-2 py-1 text-tiny font-medium text-ink-pen transition-colors hover:bg-hover active:translate-y-px',
              INK_FOCUS_CLASSES,
            ]"
            @click="emit('resume')"
          >
            <Play class="size-3" />
            <span>{{ t('workHub.resumeTurn') }}</span>
          </button>
          <button
            type="button"
            data-testid="ephemeral-discard-interrupted"
            :class="[
              'inline-flex cursor-pointer items-center rounded-sm px-2 py-1 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink',
              INK_FOCUS_CLASSES,
            ]"
            @click="emit('discard')"
          >
            {{ t('workHub.discard') }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import ProviderIcon from '../../providers/ProviderIcon.vue'
import EffortSlider from '../../providers/modelPicker/EffortSlider.vue'
import type { ReasoningEffort } from '../../team/teamApi'

defineProps<{
  providerId: string
  providerLabel?: string
  name: string
  active: boolean
  effort: ReasoningEffort
  levels: readonly ReasoningEffort[]
  compact: boolean
  effortHighlighted?: boolean
  effortTargetKey?: string
}>()

const emit = defineEmits<{
  pick: []
  effort: [effort: ReasoningEffort]
  confirmEffort: []
}>()
</script>

<template>
  <div
    role="option"
    tabindex="0"
    :aria-selected="active"
    class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover"
    :class="[active ? SELECTED_ROW_CLASSES : 'text-ink', compact ? 'flex-wrap' : '']"
    @click="emit('pick')"
    @keydown.enter.self="emit('pick')"
    @keydown.space.self.prevent="emit('pick')"
  >
    <div :class="['flex min-w-0 items-center gap-2.5', compact ? 'w-full' : '']">
      <ProviderIcon :provider-id="providerId" :label="providerLabel" :size="15" />
      <span class="truncate text-caption font-medium">{{ name }}</span>
    </div>
    <Transition
      enter-active-class="transition-all duration-150 ease-out"
      enter-from-class="opacity-0 scale-95"
      enter-to-class="opacity-100 scale-100"
      leave-active-class="transition-all duration-100 ease-in"
      leave-from-class="opacity-100 scale-100"
      leave-to-class="opacity-0 scale-95"
    >
      <EffortSlider
        v-if="active && levels.length > 0"
        :model-value="effort"
        :levels="levels"
        :highlighted="effortHighlighted"
        :data-effort-target="effortTargetKey"
        inline
        @change="emit('effort', $event)"
        @confirm="emit('confirmEffort')"
      />
    </Transition>
    <UiSelectionMark v-if="active" />
  </div>
</template>

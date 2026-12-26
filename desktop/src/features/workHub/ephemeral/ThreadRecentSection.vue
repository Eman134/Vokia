<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import EffortSlider from '../../providers/modelPicker/EffortSlider.vue'
import ProviderIcon from '../../providers/ProviderIcon.vue'
import { EFFORT_LABELS } from '../../providers/providerModelCatalog'
import AgentPortrait from '../../team/AgentPortrait.vue'
import type { ReasoningEffort } from '../../team/teamApi'
import type { RecentTargetEntry } from './recentTargets'

const props = defineProps<{
  items: readonly RecentTargetEntry[]
  compact: boolean
  highlightedEffortKey: string | null
  isActive: (item: RecentTargetEntry) => boolean
  levelsFor: (item: RecentTargetEntry) => readonly ReasoningEffort[]
  effortFor: (levels: readonly ReasoningEffort[]) => ReasoningEffort
  effortTargetKey: (item: RecentTargetEntry) => string
}>()

const emit = defineEmits<{
  pick: [item: RecentTargetEntry]
  effort: [item: RecentTargetEntry, effort: ReasoningEffort]
  confirmEffort: []
}>()

const { t } = useI18n()

function shortEffortLabel(effort: ReasoningEffort): string {
  const raw = EFFORT_LABELS[effort] ?? effort
  return raw === 'Maximum' ? 'Max' : raw
}
</script>

<template>
  <p class="px-2 pt-0.5 text-micro font-semibold tracking-wider text-faint uppercase">
    {{ t('workHub.target.recent') }}
  </p>
  <div
    v-for="item in props.items"
    :key="item.key"
    role="option"
    tabindex="0"
    :aria-selected="props.isActive(item)"
    class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover"
    :class="[
      props.isActive(item) ? SELECTED_ROW_CLASSES : 'text-ink',
      props.compact && props.isActive(item) && props.levelsFor(item).length > 0 ? 'flex-wrap' : '',
    ]"
    @click="emit('pick', item)"
    @keydown.enter.self="emit('pick', item)"
    @keydown.space.self.prevent="emit('pick', item)"
  >
    <div :class="['flex min-w-0 items-center gap-2.5', props.compact && props.isActive(item) && props.levelsFor(item).length > 0 ? 'w-full' : '']">
      <span v-if="item.kind === 'team' && item.members.length > 1" class="flex shrink-0 items-center -space-x-1.5">
        <span
          v-for="m in item.members.slice(0, 3)"
          :key="`${m.projectId}-${m.agentId}`"
          class="inline-flex shrink-0 overflow-hidden rounded-full border border-surface bg-surface-2"
        >
          <AgentPortrait :who="m.agentId" :size="18" />
        </span>
      </span>
      <AgentPortrait
        v-else-if="item.kind === 'agent' && item.members[0]"
        :who="item.members[0].agentId"
        :size="18"
        class="shrink-0"
      />
      <ProviderIcon v-else-if="item.providerId" :provider-id="item.providerId" :size="15" />
      <div class="flex min-w-0 flex-col">
        <span class="truncate text-caption font-medium">{{ item.label }}</span>
        <span v-if="item.subtitle" class="truncate text-micro text-faint">{{ item.subtitle }}</span>
      </div>
    </div>

    <template v-if="item.kind === 'model' && props.levelsFor(item).length > 0">
      <Transition
        enter-active-class="transition-all duration-150 ease-out"
        enter-from-class="opacity-0 scale-95"
        enter-to-class="opacity-100 scale-100"
        leave-active-class="transition-all duration-100 ease-in"
        leave-from-class="opacity-100 scale-100"
        leave-to-class="opacity-0 scale-95"
      >
        <EffortSlider
          v-if="props.isActive(item)"
          :model-value="props.effortFor(props.levelsFor(item))"
          :levels="props.levelsFor(item)"
          :highlighted="props.highlightedEffortKey === props.effortTargetKey(item)"
          :data-effort-target="props.effortTargetKey(item)"
          inline
          @change="emit('effort', item, $event)"
          @confirm="emit('confirmEffort')"
        />
      </Transition>
      <span
        v-if="!props.isActive(item) && item.effort"
        class="shrink-0 rounded-full border border-line/70 bg-paper px-2 py-0.5 font-mono text-micro font-medium text-muted"
      >
        {{ shortEffortLabel(item.effort) }}
      </span>
    </template>

    <UiSelectionMark v-if="props.isActive(item)" />
  </div>
</template>

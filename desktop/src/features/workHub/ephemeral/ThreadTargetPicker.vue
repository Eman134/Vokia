<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Search } from 'lucide-vue-next'
import { useAnchoredPopover } from '../../../ui/useAnchoredPopover'
import ProviderIcon from '../../providers/ProviderIcon.vue'
import { useProviders } from '../../providers/useProviders'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { COMPOSER_LABEL_CLASSES } from '../../team/composer/composerLabel'
import type { EphemeralMember } from './ephemeralApi'
import ThreadTargetList from './ThreadTargetList.vue'
import ThreadTargetRail from './ThreadTargetRail.vue'
import type { ThreadModelSelection } from './useThreadTargetCatalog'
import { useThreadTargetPicker } from './useThreadTargetPicker'

const POPOVER_WIDE_CLASSES = 'h-[380px] w-[460px]'
const POPOVER_COMPACT_CLASSES = 'h-[340px] w-72'

const { t } = useI18n()
const props = withDefaults(
  defineProps<{
    projectId?: number | null
    providerId?: string | null
    model?: string | null
    effort?: string | null
    members?: EphemeralMember[]
  }>(),
  {
    projectId: undefined,
    providerId: 'claude',
    model: null,
    effort: null,
    members: () => [],
  },
)

const emit = defineEmits<{
  select: [payload: ThreadModelSelection]
}>()

const providersStore = useProviders()
const rootEl = ref<HTMLElement>()
const triggerEl = ref<HTMLElement | null>(null)
const labelEl = ref<HTMLElement>()
const popoverEl = ref<HTMLElement | null>(null)
const searchEl = ref<HTMLInputElement>()
const { style: popoverStyle } = useAnchoredPopover(triggerEl, popoverEl, () => 'right')

const picker = useThreadTargetPicker(
  props,
  { rootEl, triggerEl, labelEl, popoverEl, searchEl },
  (payload) => emit('select', payload),
)
</script>

<template>
  <div ref="rootEl" class="relative inline-flex">
    <button
      ref="triggerEl"
      type="button"
      data-testid="thread-target-trigger"
      class="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-transparent px-2.5 py-1 text-tiny font-medium text-ink transition-colors hover:border-line hover:bg-hover"
      :title="picker.triggerTitle.value"
      :aria-label="picker.triggerTitle.value"
      :aria-expanded="picker.open.value"
      @click="picker.toggle"
    >
      <span v-if="members.length > 1" class="flex items-center -space-x-1">
        <span
          v-for="m in members.slice(0, 3)"
          :key="`${m.projectId}-${m.agentId}`"
          class="inline-flex shrink-0 overflow-hidden rounded-full border border-surface bg-surface-2"
        >
          <AgentPortrait :who="m.agentId" :size="15" />
        </span>
      </span>
      <AgentPortrait
        v-else-if="members.length === 1"
        :who="members[0].agentId"
        :size="16"
        class="shrink-0"
      />
      <ProviderIcon v-else :provider-id="providerId ?? 'claude'" :size="14" />

      <span ref="labelEl" :class="['max-w-44 truncate', COMPOSER_LABEL_CLASSES]">{{ picker.triggerLabel.value }}</span>
      <span v-if="picker.showsEffort.value" :class="['text-faint', COMPOSER_LABEL_CLASSES]">{{ picker.activeEffortLabel.value }}</span>
    </button>

    <Teleport to="body">
      <div
        v-if="picker.open.value"
        ref="popoverEl"
        data-testid="thread-target-popover"
        role="dialog"
        :aria-label="t('workHub.target.select')"
        :style="popoverStyle"
        :class="[
          'fixed z-50 flex max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper',
          picker.compact.value ? POPOVER_COMPACT_CLASSES : POPOVER_WIDE_CLASSES,
        ]"
      >
        <div :class="['flex min-h-0 flex-1 overflow-hidden', picker.compact.value ? 'flex-col' : '']">
          <ThreadTargetRail
            :active="picker.activeRail.value"
            :providers="picker.providerGroups.value"
            :compact="picker.compact.value"
            @switch="picker.switchRail"
            @add-provider="() => { picker.close(); providersStore.openAddProvider() }"
          />

          <div class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
            <div class="px-3 pt-2 pb-1">
              <div class="flex items-center gap-2 border-b border-line pb-2 transition-colors focus-within:border-feature-blue">
                <Search class="size-3.5 shrink-0 text-muted" />
                <input
                  ref="searchEl"
                  v-model="picker.query.value"
                  type="search"
                  :placeholder="t('workHub.target.search')"
                  class="w-full border-0 bg-transparent text-caption text-ink outline-none placeholder:text-faint"
                />
              </div>
            </div>

            <ThreadTargetList
              :active-rail="picker.activeRail.value"
              :normalized-query="picker.normalizedQuery.value"
              :compact="picker.compact.value"
              :recent-targets="picker.recentTargets.value"
              :filtered-teams="picker.filteredTeams.value"
              :filtered-agents="picker.filteredAgents.value"
              :visible-provider-groups="picker.visibleProviderGroups.value"
              :active-provider-models="picker.activeProviderModels.value"
              :has-more-models="picker.hasMoreModels.value"
              :highlighted-effort-key="picker.highlightedEffortKey.value"
              :agent-count-label="picker.agentCountLabel"
              :is-recent-active="picker.isRecentActive"
              :levels-for-recent="picker.levelsForRecent"
              :effective-effort-for="picker.effectiveEffortFor"
              :is-team-active="picker.isTeamActive"
              :is-agent-active="picker.isAgentActive"
              :is-model-active="picker.isModelActive"
              @pick-recent="picker.pickRecent"
              @pick-recent-effort="picker.pickRecentEffort"
              @pick-team="picker.pickTeam"
              @pick-agent="picker.pickAgent"
              @pick-model="picker.pickModel"
              @pick-effort="picker.pickEffort"
              @show-more="picker.showAllModels.value = true"
              @confirm-effort="picker.close"
            />
          </div>
        </div>

        <footer class="flex items-center justify-end gap-2 border-t border-line bg-surface-2/30 px-3 py-1.5 text-tiny">
          <button
            type="button"
            class="cursor-pointer rounded-sm px-2 py-0.5 text-muted transition-colors hover:bg-hover hover:text-ink"
            @click="() => { picker.close(); providersStore.openSetup() }"
          >
            {{ t('workHub.target.manageProviders') }}
          </button>
        </footer>
      </div>
    </Teleport>
  </div>
</template>

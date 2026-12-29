<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import AgentPortrait from '../../team/AgentPortrait.vue'
import type { ReasoningEffort } from '../../team/teamApi'
import type { RecentTargetEntry } from './recentTargets'
import ThreadModelRow from './ThreadModelRow.vue'
import ThreadRecentSection from './ThreadRecentSection.vue'
import type { ThreadAgentOption, ThreadProviderGroup, ThreadTeamOption } from './useThreadTargetCatalog'
import { effortTargetKey, recentEffortKey } from './useThreadTargetPicker'

const { t } = useI18n()

defineProps<{
  activeRail: string
  normalizedQuery: string
  compact: boolean
  recentTargets: readonly RecentTargetEntry[]
  filteredTeams: readonly ThreadTeamOption[]
  filteredAgents: readonly ThreadAgentOption[]
  visibleProviderGroups: readonly ThreadProviderGroup[]
  activeProviderModels: readonly ThreadProviderGroup['models'][number][]
  hasMoreModels: boolean
  highlightedEffortKey: string | null
  agentCountLabel: (count: number) => string
  isRecentActive: (entry: RecentTargetEntry) => boolean
  levelsForRecent: (entry: RecentTargetEntry) => readonly ReasoningEffort[]
  effectiveEffortFor: (levels: readonly ReasoningEffort[], preferred?: ReasoningEffort | null) => ReasoningEffort
  isTeamActive: (team: ThreadTeamOption) => boolean
  isAgentActive: (item: ThreadAgentOption) => boolean
  isModelActive: (providerId: string, modelId: string) => boolean
}>()

const emit = defineEmits<{
  pickRecent: [entry: RecentTargetEntry]
  pickRecentEffort: [entry: RecentTargetEntry, effort: ReasoningEffort]
  pickTeam: [team: ThreadTeamOption]
  pickAgent: [item: ThreadAgentOption]
  pickModel: [providerId: string, modelId: string, displayName: string, effort: ReasoningEffort | null]
  pickEffort: [providerId: string, modelId: string, displayName: string, effort: ReasoningEffort]
  showMore: []
  confirmEffort: []
}>()
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto px-2 py-1.5">
    <ThreadRecentSection
      v-if="activeRail === 'all' && !normalizedQuery && recentTargets.length > 0"
      :items="recentTargets"
      :compact="compact"
      :highlighted-effort-key="highlightedEffortKey"
      :is-active="isRecentActive"
      :levels-for="levelsForRecent"
      :effort-for="effectiveEffortFor"
      :effort-target-key="recentEffortKey"
      @pick="emit('pickRecent', $event)"
      @effort="(entry, effort) => emit('pickRecentEffort', entry, effort)"
      @confirm-effort="emit('confirmEffort')"
    />

    <template v-if="(activeRail === 'all' || activeRail === 'teams') && filteredTeams.length > 0">
      <p class="px-2 pt-0.5 text-micro font-semibold tracking-wider text-faint uppercase">{{ t('workHub.target.flows') }}</p>
      <button
        v-for="team in filteredTeams"
        :key="team.key"
        type="button"
        class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover"
        :class="isTeamActive(team) ? SELECTED_ROW_CLASSES : 'text-ink'"
        @click="emit('pickTeam', team)"
      >
        <div class="flex min-w-0 items-center gap-2.5">
          <span class="flex shrink-0 items-center -space-x-1.5">
            <span
              v-for="m in team.members.slice(0, 3)"
              :key="`${m.projectId}-${m.agentId}`"
              class="inline-flex shrink-0 overflow-hidden rounded-full border border-surface bg-surface-2"
            >
              <AgentPortrait :who="m.agentId" :size="20" />
            </span>
            <span
              v-if="team.members.length > 3"
              class="inline-flex size-5 items-center justify-center rounded-full border border-surface bg-surface-2 text-micro font-semibold text-muted"
            >
              +{{ team.members.length - 3 }}
            </span>
          </span>
          <div class="flex min-w-0 flex-col">
            <span class="truncate text-caption font-medium">{{ team.name }}</span>
            <span class="truncate text-micro text-faint">{{ team.projectName }} · {{ agentCountLabel(team.agentCount) }}</span>
          </div>
        </div>
        <UiSelectionMark v-if="isTeamActive(team)" />
      </button>
    </template>

    <template v-if="(activeRail === 'all' || activeRail === 'agents') && filteredAgents.length > 0">
      <p class="px-2 pt-1.5 text-micro font-semibold tracking-wider text-faint uppercase">{{ t('workHub.target.agents') }}</p>
      <button
        v-for="item in filteredAgents"
        :key="item.key"
        type="button"
        class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover"
        :class="isAgentActive(item) ? SELECTED_ROW_CLASSES : 'text-ink'"
        @click="emit('pickAgent', item)"
      >
        <div class="flex min-w-0 items-center gap-2.5">
          <AgentPortrait :who="item.member.agentId" :size="20" class="shrink-0" />
          <div class="flex min-w-0 flex-col">
            <span class="truncate text-caption font-medium">{{ item.agent.name }}</span>
            <span class="truncate text-micro text-faint">{{ item.agent.role || item.projectName }}</span>
          </div>
        </div>
        <UiSelectionMark v-if="isAgentActive(item)" />
      </button>
    </template>

    <template v-if="activeRail === 'all'">
      <template v-for="group in visibleProviderGroups" :key="group.id">
        <p class="px-2 pt-1.5 text-micro font-semibold tracking-wider text-faint uppercase">
          {{ group.label }}
        </p>
        <ThreadModelRow
          v-for="m in group.models.slice(0, normalizedQuery ? 30 : 4)"
          :key="`${group.id}:${m.baseModelId}`"
          :provider-id="group.id"
          :provider-label="group.label"
          :name="m.displayName"
          :active="isModelActive(group.id, m.baseModelId)"
          :effort="effectiveEffortFor(m.supportedEfforts)"
          :levels="m.supportedEfforts"
          :compact="compact"
          :effort-highlighted="highlightedEffortKey === effortTargetKey('provider', group.id, m.baseModelId)"
          :effort-target-key="effortTargetKey('provider', group.id, m.baseModelId)"
          @pick="emit('pickModel', group.id, m.baseModelId, m.displayName, m.tierEffort)"
          @effort="emit('pickEffort', group.id, m.baseModelId, m.displayName, $event)"
          @confirm-effort="emit('confirmEffort')"
        />
      </template>
    </template>

    <template v-else-if="activeRail !== 'teams' && activeRail !== 'agents'">
      <ThreadModelRow
        v-for="m in activeProviderModels"
        :key="`${activeRail}:${m.baseModelId}`"
        :provider-id="activeRail"
        :name="m.displayName"
        :active="isModelActive(activeRail, m.baseModelId)"
        :effort="effectiveEffortFor(m.supportedEfforts)"
        :levels="m.supportedEfforts"
        :compact="compact"
        :effort-highlighted="highlightedEffortKey === effortTargetKey('provider', activeRail, m.baseModelId)"
        :effort-target-key="effortTargetKey('provider', activeRail, m.baseModelId)"
        @pick="emit('pickModel', activeRail, m.baseModelId, m.displayName, m.tierEffort)"
        @effort="emit('pickEffort', activeRail, m.baseModelId, m.displayName, $event)"
        @confirm-effort="emit('confirmEffort')"
      />
      <button
        v-if="hasMoreModels"
        type="button"
        class="cursor-pointer px-2 py-1.5 text-left text-caption text-muted hover:text-ink"
        @click="emit('showMore')"
      >
        {{ t('workHub.target.showMore') }}
      </button>
    </template>

    <p
      v-if="
        (activeRail === 'teams' && filteredTeams.length === 0) ||
        (activeRail === 'agents' && filteredAgents.length === 0)
      "
      class="py-8 text-center text-tiny text-muted"
    >
      {{ t('workHub.target.empty') }}
    </p>
  </div>
</template>

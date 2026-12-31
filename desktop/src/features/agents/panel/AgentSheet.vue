<script setup lang="ts">
import { ArrowUpRight, ChevronDown, ChevronRight, GitBranch, Info } from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import UiSwitch from '../../../ui/UiSwitch.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { useLearningSuggestions } from '../../memory/useLearningSuggestions'
import { useOrchestration } from '../../orchestration/useOrchestration'
import { DEFAULT_MODEL_TIER, type AgentProfile, type ModelTier } from '../../team/teamApi'
import { useUsageAnalytics } from '../../usage/useUsageAnalytics'
import { EFFORT_LEVEL_OPTIONS } from '../agentFormCopy'
import AgentEconomyModelField from '../AgentEconomyModelField.vue'
import AgentSettingsRow from '../AgentSettingsRow.vue'
import type { AgentSubpanelId } from '../AgentSettingsSubpanel.vue'
import { isPinnedAgent } from '../agentSections'
import { useAgentSections } from '../useAgentSections'
import { useRoles } from '../useRoles'
import AgentAdvancedModal from './AgentAdvancedModal.vue'
import AgentIdentityForm from './AgentIdentityForm.vue'
import { SECTION_CARD_CLASSES } from './agentPanelClasses'
import type { AgentEditing } from './useAgentEditing'
import type { AgentSummaries } from './useAgentSummaries'

const UNASSIGNED_SECTION_VALUE = ''
const MORE_OPTIONS_BASE_COUNT = 4

const props = defineProps<{ agent: AgentProfile; editing: AgentEditing; summaries: AgentSummaries }>()
const emit = defineEmits<{
  subpanel: [id: AgentSubpanelId, event: MouseEvent]
  pickModel: []
  pickEconomyModel: []
  openFlow: [teamId: string]
  openRole: [roleName: string]
}>()

const { t } = useI18n()
const sections = useAgentSections()
const navigation = useNavigation()
const usageAnalytics = useUsageAnalytics()
const learning = useLearningSuggestions()
const orchestration = useOrchestration()
const rolesStore = useRoles()

const agentFlows = computed(() => {
  const snapshot = orchestration.snapshot
  if (!snapshot) return []
  const teamIds = new Set(
    snapshot.placements.filter((placement) => placement.agentId === props.agent.id).map((placement) => placement.teamId),
  )
  return snapshot.teams.filter((team) => teamIds.has(team.id))
})

const hasLinkedRole = computed(() =>
  rolesStore.roles.some((role) => role.name.toLowerCase() === props.agent.role.toLowerCase()),
)

const showMore = ref(false)
const showAdvanced = ref(false)

watch(
  () => props.agent.id,
  () => {
    showMore.value = false
    showAdvanced.value = false
  },
)

// A escolha de seção não vale para os agentes fixos no Vokia Team, e conta como mais uma opção.
const canChangeSection = computed(() => !isPinnedAgent(props.agent.id))
const moreOptionsCount = computed(() => MORE_OPTIONS_BASE_COUNT + (canChangeSection.value ? 1 : 0))

const sectionOptions = computed(() => [
  { label: t('agents.sections.uncategorized'), value: UNASSIGNED_SECTION_VALUE },
  ...sections.sections.map((section) => ({ label: section.name, value: section.id })),
])

const agentSection = computed<string>({
  get: () => sections.sectionOf(props.agent.id) ?? UNASSIGNED_SECTION_VALUE,
  set: (value) => sections.assignAgent(props.agent.id, value === UNASSIGNED_SECTION_VALUE ? null : value),
})

const followTier = computed<string>({
  get: () => props.agent.modelTier ?? DEFAULT_MODEL_TIER,
  set: (value) => void props.editing.setFollowTier(value as ModelTier),
})

function openUsage(): void {
  void usageAnalytics.setAgentFilter(props.agent.id)
  navigation.goTo('estatisticas')
}

function openMemories(): void {
  learning.setAgentFilter(props.agent.id)
  navigation.goTo('memoria')
}

function fromAdvanced(action: () => void): void {
  showAdvanced.value = false
  action()
}
</script>

<template>
  <aside class="flex w-full min-w-0 flex-col gap-2.5 rounded-md border border-line bg-surface p-3.5 @3xl/page:sticky @3xl/page:top-0 @3xl/page:max-h-[calc(100vh-10rem)] @3xl/page:overflow-y-auto">
    <AgentIdentityForm :agent="agent" :editing="editing" @edit-avatar="emit('subpanel', 'avatar', $event)" />

    <div class="flex flex-wrap items-center gap-1.5 border-t border-line/70 pt-2.5 text-tiny">
      <span class="text-muted">{{ t('agents.activeFlowsLabel') }}:</span>
      <template v-if="agentFlows.length > 0">
        <button
          v-for="flow in agentFlows"
          :key="flow.id"
          type="button"
          class="inline-flex cursor-pointer items-center gap-1 rounded-full border border-line bg-surface-2/70 px-2 py-0.5 text-tiny font-medium text-ink transition-colors hover:border-graphite-soft hover:bg-hover"
          @click="emit('openFlow', flow.id)"
        >
          <UiIcon :icon="GitBranch" :size="11" class="text-muted" />
          <span class="max-w-32 truncate">{{ flow.name }}</span>
          <UiIcon :icon="ArrowUpRight" :size="11" class="text-faint" />
        </button>
      </template>
      <span v-else class="text-faint">{{ t('agents.noActiveFlows') }}</span>
      <button
        v-if="hasLinkedRole"
        type="button"
        class="ml-auto inline-flex cursor-pointer items-center gap-0.5 text-tiny font-medium text-accent hover:underline"
        @click="emit('openRole', agent.role)"
      >
        <span>{{ t('agents.viewRole') }}</span>
        <UiIcon :icon="ArrowUpRight" :size="11" />
      </button>
    </div>

    <section class="flex flex-col gap-2 border-t border-line/70 pt-2.5">
      <div class="flex items-center justify-between gap-2 rounded-md border border-line bg-surface-2/50 px-3 py-2">
        <div class="flex min-w-0 items-center gap-1.5">
          <span class="truncate text-caption font-medium text-ink">{{ t('agents.subpanel.followGlobalLlm') }}</span>
          <UiTooltip :text="t('agents.subpanel.followGlobalLlmHint')">
            <UiIcon :icon="Info" :size="13" class="shrink-0 text-faint" />
          </UiTooltip>
        </div>
        <UiSwitch
          :label="t('agents.subpanel.followGlobalLlm')"
          :model-value="agent.followDefaultLlm"
          :disabled="editing.saving.value"
          data-testid="agent-follow-global"
          @update:model-value="editing.setFollowPrimary"
        />
      </div>
      <div v-if="agent.followDefaultLlm" class="flex flex-col gap-1 rounded-md border border-line bg-surface px-3 py-2">
        <span class="text-tiny font-medium text-muted">{{ t('agents.subpanel.followTierLabel') }}</span>
        <UiSelect
          v-model="followTier"
          :options="EFFORT_LEVEL_OPTIONS"
          :label="t('agents.subpanel.followTierLabel')"
          :disabled="editing.saving.value"
          data-testid="agent-follow-tier-select"
        />
      </div>
      <div :class="SECTION_CARD_CLASSES">
        <AgentSettingsRow :label="t('agents.panel.modelLabel')" :summary="summaries.model.value" chevron="down" @press="emit('pickModel')" />
        <AgentEconomyModelField
          v-if="!agent.followDefaultLlm"
          :economy-model="agent.economyModel"
          :disabled="editing.saving.value"
          @pick="emit('pickEconomyModel')"
          @clear="void editing.clearEconomyModel()"
        />
        <AgentSettingsRow :label="t('agents.panel.instructionsLabel')" :summary="summaries.instructions.value" @press="emit('subpanel', 'instructions', $event)" />
      </div>

      <button
        type="button"
        class="flex w-full cursor-pointer items-center justify-between rounded-md border border-line bg-surface px-3 py-2 text-caption font-medium text-muted transition-colors hover:bg-surface-2 hover:text-ink"
        :aria-expanded="showMore"
        data-testid="agent-more-options-toggle"
        @click="showMore = !showMore"
      >
        <span>{{ t('agents.panel.moreOptions', { count: moreOptionsCount }) }}</span>
        <UiIcon :icon="showMore ? ChevronDown : ChevronRight" :size="14" class="text-faint" />
      </button>

      <template v-if="showMore">
        <div v-if="canChangeSection" class="flex flex-col gap-1 rounded-md border border-line bg-surface px-3 py-2">
          <span class="text-tiny font-medium text-muted">{{ t('agents.sections.fieldLabel') }}</span>
          <UiSelect v-model="agentSection" :options="sectionOptions" :label="t('agents.sections.fieldLabel')" data-testid="agent-section-select" />
        </div>
        <div :class="SECTION_CARD_CLASSES">
          <AgentSettingsRow :label="t('agents.panel.backupModelsLabel')" :summary="summaries.backup.value" @press="emit('subpanel', 'backup', $event)" />
          <AgentSettingsRow :label="t('agents.panel.usageLabel')" :summary="t('agents.panel.viewStats')" @press="openUsage" />
          <AgentSettingsRow :label="t('agents.panel.permissionsLabel')" :summary="summaries.permissions.value" @press="emit('subpanel', 'permissions', $event)" />
          <AgentSettingsRow :label="t('agents.panel.skillsLabel')" :summary="t('agents.panel.skillsSummary')" @press="emit('subpanel', 'skills', $event)" />
        </div>
      </template>
    </section>

    <button
      type="button"
      class="flex cursor-pointer items-center justify-between rounded-md border border-line bg-surface px-3 py-2 text-caption font-medium text-ink transition-colors hover:bg-surface-2"
      :class="INK_FOCUS_CLASSES"
      aria-haspopup="dialog"
      :aria-expanded="showAdvanced"
      data-testid="agent-advanced-toggle"
      @click="showAdvanced = true"
    >
      <span>{{ t('agents.panel.advancedLabel') }}</span>
      <UiIcon :icon="ChevronRight" :size="14" class="text-faint" />
    </button>
    <AgentAdvancedModal
      v-if="showAdvanced"
      :agent="agent"
      :summaries="summaries"
      @close="showAdvanced = false"
      @subpanel="(id, event) => fromAdvanced(() => emit('subpanel', id, event))"
      @memories="fromAdvanced(openMemories)"
    />
  </aside>
</template>

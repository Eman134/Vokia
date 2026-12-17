<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import UiButton from '../../../ui/UiButton.vue'
import UiCreateButton from '../../../ui/UiCreateButton.vue'
import UiField from '../../../ui/UiField.vue'
import { PROVIDERS_SECTION_TITLE } from '../../settings/configuracoesSample'
import { normalizeName, useRoster } from '../../team/useRoster'
import { groupAgentsBySection, SECTION_NAME_MAX_CHARS } from '../agentSections'
import { useAgentSections } from '../useAgentSections'
import { countByDomain, DOMAIN_FILTERS, matchesDomain, type DomainFilter } from './agentDomains'
import AgentMiniCard from './AgentMiniCard.vue'
import {
  IDENTITY_INPUT_CLASSES,
  MINI_CARDS_GRID_CLASSES,
  ROW_ACTIVE_CLASSES,
  ROW_BASE_CLASSES,
  ROW_INACTIVE_CLASSES,
} from './agentPanelClasses'
import AgentSectionGroup from './AgentSectionGroup.vue'
import { sectionDropKey, type AgentSectionDrag } from './useAgentSectionDrag'
import { useSectionEditing } from './useSectionEditing'
import type { AgentSummaries } from './useAgentSummaries'

const CHIP_CLASSES = 'inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-1 text-tiny font-medium transition-colors'
const CHIP_ACTIVE_CLASSES = 'border-ink bg-ink text-paper'
const CHIP_IDLE_CLASSES = 'border-line bg-surface-2/60 text-muted hover:bg-surface-2 hover:text-ink'
const ROUTE_SEPARATOR = ' → '
const NEW_SECTION_PREFIX = '+ '

const props = defineProps<{ selectedId: string | null; drag: AgentSectionDrag; summaries: AgentSummaries }>()
const emit = defineEmits<{ select: [agentId: string]; newAgent: [] }>()

const { t } = useI18n()
const roster = useRoster()
const sections = useAgentSections()
const navigation = useNavigation()
const editing = useSectionEditing()

const query = ref('')
const domainFilter = ref<DomainFilter>('all')

const domainChips = computed(() => {
  const counts = countByDomain(roster.agents)
  return DOMAIN_FILTERS.map((filter) => ({ ...filter, count: counts[filter.id] })).filter((chip) => chip.id === 'all' || chip.count > 0)
})

const visible = computed(() => {
  const key = normalizeName(query.value.trim())
  return roster.agents.filter(
    (agent) =>
      matchesDomain(agent, domainFilter.value) &&
      (key === '' || [agent.name, agent.role, agent.title ?? ''].some((text) => normalizeName(text).includes(key))),
  )
})

const groups = computed(() =>
  groupAgentsBySection(visible.value, sections.state, {
    searching: query.value.trim() !== '' || domainFilter.value !== 'all',
    keepEmptyUncategorized: props.drag.draggingId.value !== null,
  }),
)

const backupRoute = computed(() =>
  props.summaries.backupProviders.value.length > 0
    ? t('agents.panel.backupRoute', { route: props.summaries.backupProviders.value.join(ROUTE_SEPARATOR) })
    : undefined,
)
</script>

<template>
  <div class="@container flex w-full min-w-0 flex-col gap-3 rounded-md bg-surface p-3 @lg/page:p-4">
    <div class="flex flex-wrap items-end gap-2">
      <UiField v-model="query" class="min-w-[min(180px,100%)] flex-1" :label="t('agents.searchLabel')" />
      <div class="flex flex-wrap items-center gap-2">
        <span :ref="editing.newButtonWrap">
          <UiButton variant="quiet" size="sm" data-testid="new-agent-section-btn" @press="editing.openCreate">
            {{ NEW_SECTION_PREFIX }}{{ t('agents.sections.newButton') }}
          </UiButton>
        </span>
        <UiCreateButton @press="emit('newAgent')">{{ t('agents.newAgent') }}</UiCreateButton>
      </div>
    </div>
    <form
      v-if="editing.creating.value"
      class="flex items-center gap-2 rounded-md border border-line bg-surface-2/60 p-2"
      data-testid="new-agent-section-form"
      @submit.prevent="editing.submitCreate"
    >
      <input
        :ref="editing.newInput"
        v-model="editing.newName.value"
        type="text"
        :maxlength="SECTION_NAME_MAX_CHARS"
        :placeholder="t('agents.sections.placeholder')"
        :aria-label="t('agents.sections.newButton')"
        :class="IDENTITY_INPUT_CLASSES"
        @keydown.esc.prevent="editing.cancelCreate"
      />
      <UiButton variant="primary" size="sm" :disabled="!editing.newName.value.trim()" @press="editing.submitCreate">
        {{ t('agents.sections.createAction') }}
      </UiButton>
      <UiButton variant="quiet" size="sm" @press="editing.cancelCreate">{{ t('common.cancel') }}</UiButton>
    </form>
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-1.5" role="group" :aria-label="t('agents.panel.filterAll')">
        <button
          v-for="chip in domainChips"
          :key="chip.id"
          type="button"
          :class="[CHIP_CLASSES, domainFilter === chip.id ? CHIP_ACTIVE_CLASSES : CHIP_IDLE_CLASSES]"
          :aria-pressed="domainFilter === chip.id"
          :data-testid="`agents-domain-chip-${chip.id}`"
          @click="domainFilter = chip.id"
        >
          <span>{{ t(chip.labelKey) }}</span>
          <span class="opacity-70">{{ chip.count }}</span>
        </button>
      </div>
      <button
        type="button"
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-line bg-surface-2/60 px-2.5 py-1 text-tiny text-muted transition-colors hover:bg-surface-2 hover:text-ink"
        :title="backupRoute"
        data-testid="agents-primary-provider"
        @click="navigation.openSettingsSection(PROVIDERS_SECTION_TITLE)"
      >
        <span>{{ t('agents.panel.primaryCompact') }}</span>
        <b class="font-semibold text-ink">{{ summaries.primaryProvider.value }}</b>
      </button>
    </div>
    <p v-if="visible.length === 0 && !sections.hasSections" class="text-caption text-muted">{{ t('agents.noAgents') }}</p>
    <div v-else-if="sections.hasSections" class="flex flex-col gap-3.5" data-testid="agents-sectioned-list">
      <p v-if="groups.length === 0" class="text-caption text-muted">{{ t('agents.noAgents') }}</p>
      <AgentSectionGroup
        v-for="(group, index) in groups"
        :key="sectionDropKey(group.id)"
        :group="group"
        :index="index"
        :selected-id="selectedId"
        :drag="drag"
        :editing="editing"
        @select="emit('select', $event)"
      />
    </div>
    <div v-else :class="MINI_CARDS_GRID_CLASSES" data-testid="agents-mini-cards">
      <button
        v-for="agent in visible"
        :key="agent.id"
        type="button"
        :class="[ROW_BASE_CLASSES, selectedId === agent.id ? ROW_ACTIVE_CLASSES : ROW_INACTIVE_CLASSES]"
        :aria-pressed="selectedId === agent.id"
        @click="emit('select', agent.id)"
      >
        <AgentMiniCard :agent="agent" />
      </button>
    </div>
  </div>
</template>

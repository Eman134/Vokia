<script setup lang="ts">
import { FolderPlus, Search, Sparkles, X } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiCreateButton from '../../../ui/UiCreateButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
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

const CHIP_CLASSES = 'inline-flex cursor-pointer items-center gap-1 rounded-full border px-2.5 py-1 text-tiny font-medium transition-colors'
const CHIP_ACTIVE_CLASSES = 'border-ink bg-ink text-paper'
const CHIP_IDLE_CLASSES = 'border-line bg-surface text-muted hover:bg-surface-2 hover:text-ink'
const SEARCH_CLASSES = `h-8 w-full min-w-0 rounded-md border border-line bg-surface pl-8 pr-7 text-caption text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const ROUTE_SEPARATOR = ' → '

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
  <div class="@container flex w-full min-w-0 flex-col gap-3 rounded-md border border-line bg-surface p-3">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-1" role="group" :aria-label="t('agents.panel.filterAll')">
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
          <span class="tabular-nums opacity-70">{{ chip.count }}</span>
        </button>
      </div>

      <div class="flex min-w-0 flex-wrap items-center gap-1.5">
        <div class="relative w-48 max-w-full @lg:w-56">
          <UiIcon :icon="Search" :size="13" class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-faint" />
          <input
            v-model="query"
            type="text"
            :class="SEARCH_CLASSES"
            :aria-label="t('agents.searchLabel')"
            :placeholder="t('agents.searchLabel')"
          />
          <button
            v-if="query"
            type="button"
            class="absolute right-1.5 top-1/2 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-sm text-muted hover:text-ink"
            :aria-label="t('common.cancel')"
            @click="query = ''"
          >
            <UiIcon :icon="X" :size="12" />
          </button>
        </div>

        <UiTooltip :text="backupRoute || `${t('agents.panel.primaryCompact')} ${summaries.primaryProvider.value}`">
          <button
            type="button"
            class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md border border-line bg-surface-2/60 px-2 text-tiny text-muted transition-colors hover:bg-surface-2 hover:text-ink"
            data-testid="agents-primary-provider"
            @click="navigation.openSettingsSection(PROVIDERS_SECTION_TITLE)"
          >
            <UiIcon :icon="Sparkles" :size="12" class="text-accent" />
            <b class="max-w-28 truncate font-medium text-ink">{{ summaries.primaryProvider.value }}</b>
          </button>
        </UiTooltip>

        <span :ref="editing.newButtonWrap">
          <UiTooltip :text="t('agents.sections.newButton')">
            <UiButton
              variant="quiet"
              size="sm"
              class="px-2"
              :aria-label="t('agents.sections.newButton')"
              data-testid="new-agent-section-btn"
              @press="editing.openCreate"
            >
              <UiIcon :icon="FolderPlus" :size="14" />
            </UiButton>
          </UiTooltip>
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

    <p v-if="visible.length === 0 && !sections.hasSections" class="py-4 text-center text-caption text-muted">{{ t('agents.noAgents') }}</p>
    <div v-else-if="sections.hasSections" class="flex flex-col gap-3" data-testid="agents-sectioned-list">
      <p v-if="groups.length === 0" class="py-4 text-center text-caption text-muted">{{ t('agents.noAgents') }}</p>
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

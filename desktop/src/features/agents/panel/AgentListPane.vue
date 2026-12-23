<script setup lang="ts">
import { FolderPlus, Search, X } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiCreateButton from '../../../ui/UiCreateButton.vue'
import UiEmpty from '../../../ui/UiEmpty.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { normalizeName, useRoster } from '../../team/useRoster'
import { groupAgentsBySection, SECTION_NAME_MAX_CHARS } from '../agentSections'
import { useAgentSections } from '../useAgentSections'
import { countByDomain, DOMAIN_FILTERS, matchesDomain, type DomainFilter } from './agentDomains'
import { IDENTITY_INPUT_CLASSES } from './agentPanelClasses'
import AgentSectionGroup from './AgentSectionGroup.vue'
import { sectionDropKey, type AgentSectionDrag } from './useAgentSectionDrag'
import { useSectionEditing } from './useSectionEditing'

const CHIP_CLASSES = 'inline-flex cursor-pointer items-center gap-1 rounded-full border px-2.5 py-1 text-tiny font-medium transition-colors'
const CHIP_ACTIVE_CLASSES = 'border-ink bg-ink text-paper'
const CHIP_IDLE_CLASSES = 'border-line bg-surface text-muted hover:bg-surface-2 hover:text-ink'
const SEARCH_CLASSES = `h-8 w-full min-w-0 rounded-md border border-line bg-surface pl-8 pr-7 text-caption text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`

const props = defineProps<{ selectedId: string | null; drag: AgentSectionDrag }>()
const emit = defineEmits<{ select: [agentId: string]; newAgent: [] }>()

const { t } = useI18n()
const roster = useRoster()
const sections = useAgentSections()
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

const hasActiveFilters = computed(() => query.value.trim() !== '' || domainFilter.value !== 'all')

function clearFilters(): void {
  query.value = ''
  domainFilter.value = 'all'
}

const groups = computed(() =>
  groupAgentsBySection(visible.value, sections.state, {
    searching: hasActiveFilters.value,
    keepEmptyUncategorized: props.drag.draggingId.value !== null,
  }),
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
            @keydown.esc.prevent="query = ''"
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

    <div class="flex flex-col gap-3" data-testid="agents-sectioned-list">
      <UiEmpty v-if="groups.length === 0" class="py-6" :title="t('agents.noAgents')">
        <template #action>
          <UiButton v-if="hasActiveFilters" variant="quiet" size="sm" @press="clearFilters">
            {{ t('agents.clearFilters') }}
          </UiButton>
          <UiCreateButton v-else @press="emit('newAgent')">{{ t('agents.newAgent') }}</UiCreateButton>
        </template>
      </UiEmpty>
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
  </div>
</template>

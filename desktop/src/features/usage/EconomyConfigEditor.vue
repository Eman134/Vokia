<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiDeleteButton from '../../ui/UiDeleteButton.vue'
import UiSelect from '../../ui/UiSelect.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import AgentPortrait from '../team/AgentPortrait.vue'
import { useRoster } from '../team/useRoster'
import type { ModelTier } from '../team/teamApi'
import {
  fetchEconomyConfig,
  saveEconomyConfig,
  type AgentEconomy,
  type EconomyConfig,
  type WorktreeOverride,
} from './economyApi'

const NO_CAP = 'none'
const EXEMPT = 'exempt'
const INHERIT = 'inherit'
const TIER_VALUES: readonly ModelTier[] = ['basic', 'intermediate', 'advanced']
const EFFORT_VALUES = ['low', 'medium', 'high', 'xhigh', 'max'] as const
const WORKTREE_VALUES: readonly WorktreeOverride[] = ['paralelo', 'nunca']
const MIN_MEMORY_CHARS = 400
const MAX_MEMORY_CHARS = 2200
const PORTRAIT_SIZE = 22
const ADD_PORTRAIT_CLASSES = `cursor-pointer rounded-full opacity-70 transition-opacity hover:opacity-100 focus-visible:opacity-100 ${INK_FOCUS_CLASSES}`
const NUMBER_INPUT_CLASSES =
  'w-24 rounded-sm border border-line bg-surface px-2 py-1 text-small text-ink focus-visible:outline-2 focus-visible:outline-ink'

const { t } = useI18n()
const roster = useRoster()
const config = ref<EconomyConfig | null>(null)
const error = ref<string | null>(null)

const tierOptions = computed(() => [
  { label: t('economy.config.noCap'), value: NO_CAP },
  ...TIER_VALUES.map((value) => ({ label: t(`routing.tier.${value}`), value })),
])
const effortOptions = computed(() => [
  { label: t('economy.config.noCap'), value: NO_CAP },
  ...EFFORT_VALUES.map((value) => ({ label: t(`economy.config.effort.${value}`), value })),
])
const agentTierOptions = computed(() => [{ label: t('economy.config.exempt'), value: EXEMPT }, ...tierOptions.value])
// Só quem foge da regra geral aparece com linha própria; o resto segue os tetos acima sem ocupar espaço.
const exceptionAgents = computed(() => roster.agents.filter((agent) => config.value?.agents[agent.id]))
const regularAgents = computed(() => roster.agents.filter((agent) => !config.value?.agents[agent.id]))
const worktreeOptions = computed(() => [
  { label: t('economy.config.worktree.inherit'), value: INHERIT },
  ...WORKTREE_VALUES.map((value) => ({ label: t(`economy.config.worktree.${value}`), value })),
])

onMounted(async () => {
  try {
    config.value = await fetchEconomyConfig()
    if (roster.agents.length === 0) await roster.load()
  } catch (failure) {
    error.value = t('economy.config.readError', { error: String(failure) })
  }
})

async function persist(next: EconomyConfig): Promise<void> {
  const previous = config.value
  config.value = next
  try {
    config.value = await saveEconomyConfig(next)
    error.value = null
  } catch (failure) {
    config.value = previous
    error.value = t('economy.config.saveError', { error: String(failure) })
  }
}

function patch(change: Partial<EconomyConfig>): void {
  if (config.value) void persist({ ...config.value, ...change })
}

const capOf = (value: string): string | null => (value === NO_CAP ? null : value)

function readCount(event: Event): number | null {
  const raw = (event.target as HTMLInputElement).value.trim()
  return raw === '' ? null : Math.max(1, Math.floor(Number(raw)))
}

function readInteger(event: Event, min: number, max: number, fallback: number): number {
  const value = Math.floor(Number((event.target as HTMLInputElement).value))
  return Number.isFinite(value) ? Math.min(max, Math.max(min, value)) : fallback
}

function agentValue(rule: AgentEconomy | undefined): string {
  if (!rule || rule.exempt) return EXEMPT
  return rule.tierCap ?? NO_CAP
}

function setAgent(id: string, value: string): void {
  if (!config.value) return
  const agents = { ...config.value.agents }
  if (value === INHERIT) {
    delete agents[id]
  } else {
    agents[id] = {
      exempt: value === EXEMPT,
      tierCap: value === EXEMPT || value === NO_CAP ? null : (value as ModelTier),
      effortCap: agents[id]?.effortCap ?? config.value.effortCap,
    }
  }
  patch({ agents })
}
</script>

<template>
  <div v-if="config" class="flex flex-col gap-3" data-testid="economy-config-editor">
    <div class="flex flex-wrap items-center gap-2">
      <span class="w-44 text-caption font-semibold text-ink">{{ t('economy.config.tierCap') }}</span>
      <UiSelect
        class="w-44"
        :options="tierOptions"
        :model-value="config.tierCap ?? NO_CAP"
        :label="t('economy.config.tierCap')"
        data-testid="economy-tier-cap"
        @update:model-value="(value) => patch({ tierCap: capOf(value ?? NO_CAP) as ModelTier | null })"
      />
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <span class="w-44 text-caption font-semibold text-ink">{{ t('economy.config.effortCap') }}</span>
      <UiSelect
        class="w-44"
        :options="effortOptions"
        :model-value="config.effortCap ?? NO_CAP"
        :label="t('economy.config.effortCap')"
        data-testid="economy-effort-cap"
        @update:model-value="(value) => patch({ effortCap: capOf(value ?? NO_CAP) })"
      />
    </div>
    <label class="flex flex-wrap items-center gap-2">
      <span class="w-44 text-caption font-semibold text-ink">{{ t('economy.config.maxParallel') }}</span>
      <input
        :value="config.maxParallel ?? ''"
        type="number"
        min="1"
        :placeholder="t('economy.config.unlimited')"
        :class="NUMBER_INPUT_CLASSES"
        data-testid="economy-max-parallel"
        @change="(event) => patch({ maxParallel: readCount(event) })"
      />
    </label>
    <label class="flex flex-wrap items-center gap-2">
      <span class="w-44 text-caption font-semibold text-ink">{{ t('economy.config.maxInstances') }}</span>
      <input
        :value="config.maxInstances ?? ''"
        type="number"
        min="1"
        :placeholder="t('economy.config.unlimited')"
        :class="NUMBER_INPUT_CLASSES"
        data-testid="economy-max-instances"
        @change="(event) => patch({ maxInstances: readCount(event) })"
      />
    </label>
    <label class="flex flex-wrap items-center gap-2">
      <span class="w-44 text-caption font-semibold text-ink">{{ t('economy.config.turnGap') }}</span>
      <input
        :value="config.turnGapSecs"
        type="number"
        min="0"
        :class="NUMBER_INPUT_CLASSES"
        data-testid="economy-turn-gap"
        @change="(event) => patch({ turnGapSecs: readInteger(event, 0, 60, config!.turnGapSecs) })"
      />
      <span class="text-caption text-muted">{{ t('economy.config.seconds') }}</span>
    </label>
    <label class="flex flex-wrap items-center gap-2">
      <span class="w-44 text-caption font-semibold text-ink">{{ t('economy.config.memoryChars') }}</span>
      <input
        :value="config.memoryContextChars"
        type="number"
        :min="MIN_MEMORY_CHARS"
        :max="MAX_MEMORY_CHARS"
        :class="NUMBER_INPUT_CLASSES"
        data-testid="economy-memory-chars"
        @change="(event) => patch({ memoryContextChars: readInteger(event, MIN_MEMORY_CHARS, MAX_MEMORY_CHARS, config!.memoryContextChars) })"
      />
    </label>
    <div class="flex flex-wrap items-center gap-2">
      <span class="w-44 text-caption font-semibold text-ink">{{ t('economy.config.worktree.label') }}</span>
      <UiSelect
        class="w-64"
        :options="worktreeOptions"
        :model-value="config.worktreePolicy ?? INHERIT"
        :label="t('economy.config.worktree.label')"
        data-testid="economy-worktree"
        @update:model-value="(value) => patch({ worktreePolicy: value === INHERIT || !value ? null : (value as WorktreeOverride) })"
      />
    </div>
    <div v-if="roster.agents.length > 0" class="flex flex-col gap-2 border-t border-line pt-3" data-testid="economy-agent-rules">
      <span class="text-caption font-semibold text-ink">{{ t('economy.config.agentsHeading') }}</span>
      <div v-for="agent in exceptionAgents" :key="agent.id" class="flex flex-wrap items-center gap-2">
        <AgentPortrait :who="agent.id" :size="PORTRAIT_SIZE" />
        <span class="w-32 truncate text-caption text-ink">{{ agent.name }}</span>
        <UiSelect
          class="w-56"
          :options="agentTierOptions"
          :model-value="agentValue(config.agents[agent.id])"
          :label="t('economy.config.agentLabel', { agent: agent.name })"
          :data-testid="`economy-agent-${agent.id}`"
          @update:model-value="(value) => setAgent(agent.id, value ?? EXEMPT)"
        />
        <UiDeleteButton
          :label="t('economy.config.removeException', { agent: agent.name })"
          :data-testid="`economy-agent-remove-${agent.id}`"
          @press="setAgent(agent.id, INHERIT)"
        />
      </div>
      <p v-if="exceptionAgents.length === 0" class="text-caption text-muted">{{ t('economy.config.noExceptions') }}</p>
      <div v-if="regularAgents.length > 0" class="flex flex-wrap items-center gap-1.5">
        <span class="text-caption text-muted">{{ t('economy.config.addException') }}</span>
        <button
          v-for="agent in regularAgents"
          :key="agent.id"
          type="button"
          :class="ADD_PORTRAIT_CLASSES"
          :title="agent.name"
          :aria-label="t('economy.config.addExceptionFor', { agent: agent.name })"
          :data-testid="`economy-agent-add-${agent.id}`"
          @click="setAgent(agent.id, EXEMPT)"
        >
          <AgentPortrait :who="agent.id" :size="PORTRAIT_SIZE" />
        </button>
      </div>
    </div>
    <p v-if="error" role="alert" class="text-caption text-danger">{{ error }}</p>
  </div>
  <p v-else-if="error" role="alert" class="text-caption text-danger">{{ error }}</p>
</template>

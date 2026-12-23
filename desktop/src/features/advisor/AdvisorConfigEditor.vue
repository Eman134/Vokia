<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSelect from '../../ui/UiSelect.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import UiButton from '../../ui/UiButton.vue'
import { useProjects } from '../projects/useProjects'
import type { ModelTier } from '../team/teamApi'
import {
  fetchAdvisorConfig,
  saveAdvisorConfig,
  type AdvisorConfig,
  type AdvisorMode,
  type AdvisorSettings,
} from './advisorApi'

const APP_SCOPE = 'app'
const MODE_VALUES: readonly AdvisorMode[] = ['off', 'ask', 'auto']
const TIER_VALUES: readonly ModelTier[] = ['basic', 'intermediate', 'advanced']
const ROLE_KEYS = ['delegationReview', 'review', 'handoffQa', 'reevaluate', 'triage'] as const
const MIN_CONSULTS = 1
const MAX_CONSULTS = 10
const MIN_REVIEW_ROUNDS = 1
const MAX_REVIEW_ROUNDS = 5
const NUMBER_INPUT_CLASSES =
  'w-24 rounded-sm border border-line bg-surface px-2 py-1 text-small text-ink focus-visible:outline-2 focus-visible:outline-ink'
const LABEL_CLASSES = 'w-52 text-caption font-semibold text-ink'

const { t } = useI18n()
const projects = useProjects()
const config = ref<AdvisorConfig | null>(null)
const scope = ref(APP_SCOPE)
const error = ref<string | null>(null)

const projectId = computed(() => (scope.value === APP_SCOPE ? null : Number(scope.value)))
const hasOverride = computed(() => projectId.value !== null && String(projectId.value) in (config.value?.projects ?? {}))
const current = computed((): AdvisorSettings | null => {
  if (!config.value) return null
  return projectId.value === null ? config.value.defaults : (config.value.projects[String(projectId.value)] ?? config.value.defaults)
})
const scopeOptions = computed(() => [
  { label: t('advisor.scope.app'), value: APP_SCOPE },
  ...projects.projects.map((project) => ({ label: project.name, value: String(project.id) })),
])
const modeOptions = computed(() => MODE_VALUES.map((value) => ({ label: t(`advisor.mode.${value}`), value })))
const tierOptions = computed(() => TIER_VALUES.map((value) => ({ label: t(`routing.tier.${value}`), value })))

onMounted(async () => {
  try {
    config.value = await fetchAdvisorConfig()
    if (!projects.loaded) await projects.load()
  } catch (failure) {
    error.value = t('advisor.readError', { error: String(failure) })
  }
})

async function persist(settings: AdvisorSettings | null): Promise<void> {
  try {
    config.value = await saveAdvisorConfig(projectId.value, settings)
    error.value = null
  } catch (failure) {
    error.value = t('advisor.saveError', { error: String(failure) })
  }
}

function patch(change: Partial<AdvisorSettings>): void {
  if (current.value) void persist({ ...current.value, ...change })
}

function readConsults(event: Event): number {
  const value = Math.floor(Number((event.target as HTMLInputElement).value))
  const fallback = current.value?.maxConsultsPerStep ?? MIN_CONSULTS
  return Number.isFinite(value) ? Math.min(MAX_CONSULTS, Math.max(MIN_CONSULTS, value)) : fallback
}

function readReviewRounds(event: Event): number {
  const value = Math.floor(Number((event.target as HTMLInputElement).value))
  const fallback = current.value?.maxReviewRounds ?? MIN_REVIEW_ROUNDS
  return Number.isFinite(value) ? Math.min(MAX_REVIEW_ROUNDS, Math.max(MIN_REVIEW_ROUNDS, value)) : fallback
}
</script>

<template>
  <div v-if="current" class="flex flex-col gap-3" data-testid="advisor-config-editor">
    <div class="flex flex-wrap items-center gap-2">
      <span :class="LABEL_CLASSES">{{ t('advisor.scope.label') }}</span>
      <UiSelect
        v-model="scope"
        class="w-56"
        :options="scopeOptions"
        :label="t('advisor.scope.label')"
        data-testid="advisor-scope"
      />
      <UiButton
        v-if="hasOverride"
        variant="quiet"
        size="sm"
        data-testid="advisor-reset-project"
        @press="persist(null)"
      >
        {{ t('advisor.scope.reset') }}
      </UiButton>
      <span v-else-if="projectId !== null" class="text-caption text-muted">{{ t('advisor.scope.inherited') }}</span>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <span :class="LABEL_CLASSES">{{ t('advisor.mode.label') }}</span>
      <UiSegmented
        :options="modeOptions"
        :model-value="current.mode"
        :label="t('advisor.mode.label')"
        data-testid="advisor-mode"
        @update:model-value="(value) => patch({ mode: value })"
      />
    </div>
    <p class="text-caption text-muted">{{ t(`advisor.mode.hint.${current.mode}`) }}</p>
    <div class="flex flex-col gap-2">
      <span class="text-caption font-semibold text-ink">{{ t('advisor.roles.heading') }}</span>
      <div v-for="role in ROLE_KEYS" :key="role" class="flex items-center gap-2">
        <UiSwitch
          :model-value="current[role]"
          :label="t(`advisor.roles.${role}`)"
          :data-testid="`advisor-role-${role}`"
          @update:model-value="(value) => patch({ [role]: value })"
        />
        <span class="text-caption text-ink">{{ t(`advisor.roles.${role}`) }}</span>
      </div>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <span :class="LABEL_CLASSES">{{ t('advisor.lightTier') }}</span>
      <UiSelect
        class="w-44"
        :options="tierOptions"
        :model-value="current.lightTier"
        :label="t('advisor.lightTier')"
        data-testid="advisor-light-tier"
        @update:model-value="(value) => patch({ lightTier: value as ModelTier })"
      />
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <span :class="LABEL_CLASSES">{{ t('advisor.consultTier') }}</span>
      <UiSelect
        class="w-44"
        :options="tierOptions"
        :model-value="current.consultTier"
        :label="t('advisor.consultTier')"
        data-testid="advisor-consult-tier"
        @update:model-value="(value) => patch({ consultTier: value as ModelTier })"
      />
    </div>
    <label class="flex flex-wrap items-center gap-2">
      <span :class="LABEL_CLASSES">{{ t('advisor.maxConsults') }}</span>
      <input
        :value="current.maxConsultsPerStep"
        type="number"
        :min="MIN_CONSULTS"
        :max="MAX_CONSULTS"
        :class="NUMBER_INPUT_CLASSES"
        data-testid="advisor-max-consults"
        @change="(event) => patch({ maxConsultsPerStep: readConsults(event) })"
      />
    </label>
    <label class="flex flex-wrap items-center gap-2">
      <span :class="LABEL_CLASSES">{{ t('advisor.maxReviewRounds') }}</span>
      <input
        :value="current.maxReviewRounds"
        type="number"
        :min="MIN_REVIEW_ROUNDS"
        :max="MAX_REVIEW_ROUNDS"
        :class="NUMBER_INPUT_CLASSES"
        data-testid="advisor-max-review-rounds"
        @change="(event) => patch({ maxReviewRounds: readReviewRounds(event) })"
      />
      <span class="text-caption text-muted">{{ t('advisor.maxReviewRoundsHint') }}</span>
    </label>
    <p v-if="error" role="alert" class="text-caption text-danger">{{ error }}</p>
  </div>
  <p v-else-if="error" role="alert" class="text-caption text-danger">{{ error }}</p>
</template>

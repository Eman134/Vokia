<script setup lang="ts">
import { computed, onMounted, reactive } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiSelect from '../../ui/UiSelect.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import { useProjects } from '../projects/useProjects'
import type { LearningSuggestion, SkillScope, SuggestionKind, SuggestionOperation } from './learningApi'
import { useLearningSuggestions } from './useLearningSuggestions'

const props = defineProps<{
  filterKind?: SuggestionKind
  title?: string
}>()

const { t } = useI18n()
const store = useLearningSuggestions()
const projects = useProjects()
const selectedScopes = reactive<Record<string, SkillScope>>({})

const SCOPE_OPTIONS = computed((): readonly { label: string; value: SkillScope }[] => [
  { label: t('memory.suggestions.scopeProject'), value: 'project' },
  { label: t('memory.suggestions.scopeGlobal'), value: 'global' },
])

const OPERATION_LABELS = computed<Record<SuggestionOperation, string>>(() => ({
  add: t('memory.suggestions.opAdd'),
  update: t('memory.suggestions.opUpdate'),
  forget: t('memory.suggestions.opForget'),
  create: t('memory.suggestions.opCreate'),
}))

const KIND_LABELS = computed<Record<SuggestionKind, string>>(() => ({
  memory: t('memory.suggestions.kindMemory'),
  skill: t('memory.suggestions.kindSkill'),
}))

const CARD_CLASSES = 'flex flex-col gap-3 rounded-md border border-line bg-surface p-4'
const HEADER_CLASSES = 'flex flex-wrap items-center justify-between gap-2'
const BADGE_CLASSES =
  'inline-flex items-center rounded-full bg-accent-soft px-2 py-0.5 text-tiny font-semibold text-accent'
const KIND_PILL_CLASSES =
  'inline-flex items-center rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 text-tiny font-medium text-muted'
const DIFF_BEFORE_CLASSES =
  'rounded-sm border border-line bg-surface-2 px-2.5 py-2 font-mono text-small text-muted whitespace-pre-wrap break-words'
const DIFF_AFTER_CLASSES =
  'rounded-sm border border-line bg-ok-soft px-2.5 py-2 font-mono text-small text-ink whitespace-pre-wrap break-words'
const PREVIEW_CLASSES =
  'rounded-sm border border-line bg-surface-2 px-2.5 py-2 font-mono text-small text-ink whitespace-pre-wrap break-words'

const visibleSuggestions = computed<LearningSuggestion[]>(() => {
  const list = store.pendingSuggestions
  if (!props.filterKind) return list
  return list.filter((item) => item.kind === props.filterKind)
})

const currentProjectId = computed(() => projects.selected?.id)

function scopeFor(item: LearningSuggestion): SkillScope {
  return selectedScopes[item.id] ?? item.skillScope ?? 'project'
}

function setScope(id: string, value: string): void {
  selectedScopes[id] = value === 'global' ? 'global' : 'project'
}

function isBusy(id: string): boolean {
  return store.busyIds.has(id)
}

onMounted(() => {
  void store.bindEvents()
  void store.load(currentProjectId.value)
})
</script>

<template>
  <section
    :aria-label="props.title ?? t('memory.suggestions.title')"
    class="flex flex-col gap-3 rounded-md border border-line bg-surface p-4"
    data-testid="learning-suggestions-panel"
  >
    <div :class="HEADER_CLASSES">
      <div class="flex items-center gap-2">
        <h2 class="text-lead text-ink">{{ props.title ?? t('memory.suggestions.title') }}</h2>
        <span
          v-if="visibleSuggestions.length > 0"
          :class="BADGE_CLASSES"
          data-testid="learning-suggestions-badge"
          :aria-label="t('memory.suggestions.pendingAria', { count: visibleSuggestions.length }, visibleSuggestions.length)"
        >
          {{ visibleSuggestions.length }}
        </span>
      </div>
      <UiButton
        v-if="currentProjectId !== undefined"
        variant="quiet"
        size="sm"
        :disabled="store.reviewing"
        @press="store.triggerReview(currentProjectId)"
      >
        {{ store.reviewing ? t('memory.suggestions.analyzing') : t('memory.suggestions.reviewNow') }}
      </UiButton>
    </div>

    <p v-if="store.error" role="alert" class="text-small text-danger">
      {{ store.error }}
    </p>

    <UiSkeleton v-if="store.loading && visibleSuggestions.length === 0" type="list-item-two-line" :count="2" />

    <p v-else-if="visibleSuggestions.length === 0" class="text-caption text-muted">
      {{ t('memory.suggestions.empty') }}
    </p>

    <ul v-else class="flex flex-col gap-3">
      <li
        v-for="item in visibleSuggestions"
        :key="item.id"
        :class="CARD_CLASSES"
        :data-testid="`learning-suggestion-${item.id}`"
      >
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex flex-wrap items-center gap-2">
            <span :class="KIND_PILL_CLASSES">{{ KIND_LABELS[item.kind] }}</span>
            <span :class="KIND_PILL_CLASSES">{{ OPERATION_LABELS[item.operation] }}</span>
            <span class="text-control font-semibold text-ink">{{ item.title }}</span>
            <span v-if="item.skillSlug" class="font-mono text-small text-muted">
              {{ item.skillSlug }}
            </span>
          </div>
          <span v-if="item.model" class="font-mono text-tiny text-muted">
            {{ item.providerId }} · {{ item.model }}
          </span>
        </div>

        <p v-if="item.rationale" class="text-caption text-muted">
          {{ item.rationale }}
        </p>

        <div v-if="item.previousContent" class="flex flex-col gap-1.5">
          <span class="text-tiny font-medium text-muted">{{ t('memory.suggestions.before') }}</span>
          <pre :class="DIFF_BEFORE_CLASSES">{{ item.previousContent }}</pre>
          <span class="text-tiny font-medium text-ok">{{ t('memory.suggestions.after') }}</span>
          <pre :class="DIFF_AFTER_CLASSES">{{ item.content }}</pre>
        </div>
        <pre v-else :class="PREVIEW_CLASSES">{{ item.content }}</pre>

        <div class="flex flex-wrap items-center justify-between gap-2 pt-1">
          <UiSelect
            v-if="item.kind === 'skill'"
            :model-value="scopeFor(item)"
            :options="SCOPE_OPTIONS"
            :label="t('memory.suggestions.skillScopeAria')"
            @update:model-value="(val) => val && setScope(item.id, val)"
          />
          <span v-else class="text-tiny text-muted">
            {{ item.sourceCardId ? t('memory.suggestions.sourceCard', { id: item.sourceCardId }) : t('memory.suggestions.backgroundReview') }}
          </span>

          <div class="ml-auto flex items-center gap-2">
            <UiButton
              variant="quiet"
              size="sm"
              :disabled="isBusy(item.id)"
              @press="store.dismiss(item.id)"
            >
              {{ t('memory.suggestions.discard') }}
            </UiButton>
            <UiButton
              variant="primary"
              size="sm"
              :disabled="isBusy(item.id)"
              @press="store.apply(item.id, item.kind === 'skill' ? scopeFor(item) : undefined)"
            >
              {{ isBusy(item.id) ? t('memory.suggestions.applying') : t('memory.suggestions.apply') }}
            </UiButton>
          </div>
        </div>
      </li>
    </ul>
  </section>
</template>

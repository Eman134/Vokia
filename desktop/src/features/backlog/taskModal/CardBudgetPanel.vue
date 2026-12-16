<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import { setCardBudgetAndModel, type CardUsageSummary } from '../cardUsageApi'
import { useBacklog } from '../useBacklog'
import { SMALL_INPUT_CLASSES } from './taskModalClasses'

const props = defineProps<{ itemId: string; summary: CardUsageSummary }>()
const emit = defineEmits<{ saved: [] }>()

const { t, locale } = useI18n()
const backlog = useBacklog()
const budgetDraft = ref('')
const modelDraft = ref('')
const saving = ref(false)
const savedMessage = ref<string | null>(null)

watch(
  () => props.summary,
  (summary) => {
    budgetDraft.value = summary.budgetUsd !== null ? String(summary.budgetUsd) : ''
    modelDraft.value = summary.preferredModel ?? ''
  },
  { immediate: true },
)

function parsedBudget(): number | null {
  const raw = budgetDraft.value.trim()
  const value = raw ? Number(raw) : null
  return value !== null && Number.isFinite(value) && value > 0 ? value : null
}

async function save(): Promise<void> {
  const projectId = backlog.loadedProjectId
  if (projectId === null || saving.value) return
  saving.value = true
  savedMessage.value = null
  try {
    await setCardBudgetAndModel({
      projectId,
      itemId: props.itemId,
      budgetUsd: parsedBudget(),
      preferredProvider: null,
      preferredModel: modelDraft.value.trim() || null,
    })
    emit('saved')
    savedMessage.value = t('backlog.modal.budgetSaved')
  } finally {
    saving.value = false
  }
}

function formatCount(value: number): string {
  return value.toLocaleString(locale.value)
}
</script>

<template>
  <div class="mt-2 flex flex-col gap-2 border-t border-line/60 pt-2 text-tiny" data-testid="task-card-budget-telemetry">
    <div class="flex flex-wrap items-center justify-between gap-2 text-muted">
      <span>{{ t('backlog.modal.tokensSummary') }}</span>
      <span class="font-mono text-ink tabular-nums">
        {{
          t('backlog.modal.tokensUsage', {
            input: formatCount(summary.inputTokens),
            output: formatCount(summary.outputTokens),
            turns: summary.turns,
          })
        }}
      </span>
    </div>
    <div class="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
      <label class="flex flex-col gap-0.5 text-muted">
        <span>{{ t('backlog.modal.budgetLabel') }}</span>
        <input
          v-model="budgetDraft"
          type="number"
          step="0.1"
          min="0"
          :class="SMALL_INPUT_CLASSES"
          :placeholder="t('backlog.modal.budgetPlaceholder')"
        />
      </label>
      <label class="flex flex-col gap-0.5 text-muted">
        <span>{{ t('backlog.modal.handoffModelLabel') }}</span>
        <input v-model="modelDraft" type="text" :class="SMALL_INPUT_CLASSES" :placeholder="t('backlog.modal.handoffModelPlaceholder')" />
      </label>
    </div>
    <div class="flex items-center justify-between gap-2">
      <span v-if="savedMessage" class="text-ok">{{ savedMessage }}</span>
      <span v-else />
      <UiButton variant="quiet" size="sm" :disabled="saving" @press="save">
        {{ t('backlog.modal.saveBudgetAndModel') }}
      </UiButton>
    </div>
  </div>
</template>

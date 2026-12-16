<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import { REOPEN_LABEL, REOPEN_MOTIVE_PLACEHOLDER } from '../backlogLabels'
import { DEFAULT_COLUMN, type BacklogItem } from '../backlogTypes'
import { useBacklog } from '../useBacklog'
import { TEXT_INPUT_CLASSES } from './taskModalClasses'
import { useCardPr } from './useCardPr'
import { useReturnTask } from './useReturnTask'
import { useTaskItem } from './useTaskItem'

const PR_LINK_CLASSES =
  'inline-flex items-center gap-1 rounded-md border border-line bg-surface-2 px-2.5 py-1 text-caption text-ink hover:border-accent'

const props = defineProps<{ item: BacklogItem }>()

const { t } = useI18n()
const backlog = useBacklog()
const task = useTaskItem(() => props.item)
const pr = useCardPr(() => props.item)
const returnTask = useReturnTask()
const reopening = ref(false)
const motive = ref('')

const ghUnavailable = computed(() => {
  const report = pr.report.value
  return report !== null && (!report.ghAvailable || !report.ghAuthenticated)
})

// O motivo é obrigatório; o líder recebe a task de volta e o card sai de Done.
async function reopenWithMotive(): Promise<void> {
  const text = motive.value.trim()
  if (text === '') return
  motive.value = ''
  reopening.value = false
  await returnTask(props.item.id, text)
}
</script>

<template>
  <UiButton
    v-if="item.branch && !pr.report.value?.prUrl"
    variant="primary"
    size="lg"
    :disabled="pr.opening.value || ghUnavailable"
    :title="pr.report.value?.ghReason ?? t('delivery.pr.openButton')"
    data-testid="open-card-pr"
    @press="void pr.open()"
  >
    {{ pr.opening.value ? t('delivery.pr.opening') : t('delivery.pr.openButton') }}
  </UiButton>
  <a v-if="pr.report.value?.prUrl" :href="pr.report.value.prUrl" target="_blank" rel="noopener noreferrer" :class="PR_LINK_CLASSES">
    {{ t('delivery.pr.linkLabel', { number: pr.report.value.prNumber, ci: pr.report.value.ciStatus }) }}
  </a>
  <span v-if="pr.error.value" class="text-caption text-danger">{{ pr.error.value }}</span>
  <template v-if="task.autoClosed.value">
    <input
      v-if="reopening"
      v-model="motive"
      :aria-label="REOPEN_MOTIVE_PLACEHOLDER"
      :placeholder="REOPEN_MOTIVE_PLACEHOLDER"
      :class="TEXT_INPUT_CLASSES"
      @keydown.enter.prevent="reopenWithMotive"
    />
    <UiButton v-if="!reopening" variant="quiet" size="lg" @press="reopening = true">{{ REOPEN_LABEL }}</UiButton>
    <UiButton v-else variant="primary" size="lg" :disabled="motive.trim() === ''" @press="reopenWithMotive">
      {{ REOPEN_LABEL }}
    </UiButton>
  </template>
  <UiButton v-else variant="quiet" size="lg" @press="backlog.moveTo(item.id, DEFAULT_COLUMN)">{{ REOPEN_LABEL }}</UiButton>
</template>

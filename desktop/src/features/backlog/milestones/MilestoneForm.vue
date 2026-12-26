<script setup lang="ts">
import { Calendar } from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiInput from '../../../ui/UiInput.vue'
import UiSwitch from '../../../ui/UiSwitch.vue'
import UiTextarea from '../../../ui/UiTextarea.vue'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import type { Sprint } from '../backlogTypes'
import {
  addDaysDateInput,
  endOfMonthDateInput,
  fromDateInput,
  toDateInput,
  todayDateInput,
} from './milestoneDates'

export interface MilestoneFormPayload {
  name: string
  goal: string
  startsAt: number | null
  endsAt: number | null
  activateOnCreate: boolean
}

const props = defineProps<{
  editing: Sprint | null
  hasActiveMilestone: boolean
  busy: boolean
}>()

const emit = defineEmits<{
  submit: [payload: MilestoneFormPayload]
  cancel: []
}>()

const PRESET_CHIP_CLASSES = `inline-flex h-6.5 cursor-pointer items-center rounded-sm border border-line bg-surface px-2 text-tiny text-muted transition-colors hover:border-graphite hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-45 ${INK_FOCUS_CLASSES}`

const { t } = useI18n()

const name = ref('')
const goal = ref('')
const startDate = ref('')
const endDate = ref('')
const activateOnCreate = ref(false)
const error = ref<string | null>(null)

const isEditing = computed(() => props.editing !== null)

watch(
  () => props.editing,
  (target) => {
    if (target) {
      name.value = target.name
      goal.value = target.goal
      startDate.value = toDateInput(target.startsAt)
      endDate.value = toDateInput(target.endsAt)
      activateOnCreate.value = false
    } else {
      name.value = ''
      goal.value = ''
      startDate.value = ''
      endDate.value = ''
      activateOnCreate.value = !props.hasActiveMilestone
    }
    error.value = null
  },
  { immediate: true },
)

function applyPreset(kind: '1w' | '2w' | '1m' | 'monthEnd' | 'clear'): void {
  error.value = null
  if (kind === 'clear') {
    startDate.value = ''
    endDate.value = ''
    return
  }
  const baseStart = startDate.value || todayDateInput()
  startDate.value = baseStart
  const baseDate = new Date(`${baseStart}T00:00:00`)
  if (kind === '1w') endDate.value = addDaysDateInput(7, baseDate)
  else if (kind === '2w') endDate.value = addDaysDateInput(14, baseDate)
  else if (kind === '1m') endDate.value = addDaysDateInput(30, baseDate)
  else endDate.value = endOfMonthDateInput(baseDate)
}

function submit(): void {
  const trimmedName = name.value.trim()
  if (!trimmedName) {
    error.value = t('backlog.sprints.errMissingName')
    return
  }
  const startsAt = fromDateInput(startDate.value, false)
  const endsAt = fromDateInput(endDate.value, true)
  if (startsAt !== null && endsAt !== null && endsAt < startsAt) {
    error.value = t('backlog.sprints.errInvalidDates')
    return
  }
  error.value = null
  emit('submit', {
    name: trimmedName,
    goal: goal.value.trim(),
    startsAt,
    endsAt,
    activateOnCreate: !isEditing.value && activateOnCreate.value,
  })
}
</script>

<template>
  <form
    class="flex flex-col gap-3.5 rounded-md border border-line bg-surface-2 p-4"
    data-testid="sprint-form"
    @submit.prevent="submit()"
  >
    <div class="flex items-center justify-between gap-2">
      <h4 class="text-label font-semibold text-ink">
        {{ isEditing ? t('backlog.sprints.editSprint') : t('backlog.sprints.newSprint') }}
      </h4>
    </div>

    <label class="flex flex-col gap-1">
      <span class="text-caption font-medium text-ink">{{ t('backlog.sprints.nameLabel') }}</span>
      <UiInput
        v-model="name"
        maxlength="120"
        :placeholder="t('backlog.sprints.namePlaceholder')"
        :disabled="busy"
        :error="Boolean(error && !name.trim())"
        data-autofocus
        data-testid="sprint-name-input"
      />
    </label>

    <label class="flex flex-col gap-1">
      <span class="text-caption font-medium text-ink">{{ t('backlog.sprints.goalLabel') }}</span>
      <UiTextarea
        v-model="goal"
        :rows="2"
        maxlength="1000"
        :placeholder="t('backlog.sprints.goalPlaceholder')"
        :disabled="busy"
        data-testid="sprint-goal-input"
      />
    </label>

    <div class="flex flex-col gap-2">
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label class="flex flex-col gap-1">
          <span class="text-caption font-medium text-ink">{{ t('backlog.sprints.startLabel') }}</span>
          <UiInput v-model="startDate" type="date" :disabled="busy" data-testid="sprint-start-input" />
        </label>
        <label class="flex flex-col gap-1">
          <span class="text-caption font-medium text-ink">{{ t('backlog.sprints.endLabel') }}</span>
          <UiInput v-model="endDate" type="date" :disabled="busy" data-testid="sprint-end-input" />
        </label>
      </div>

      <div class="flex flex-wrap items-center gap-1.5" :aria-label="t('backlog.sprints.presetsLabel')">
        <UiIcon :icon="Calendar" :size="12" class="text-muted" />
        <button type="button" :disabled="busy" :class="PRESET_CHIP_CLASSES" @click="applyPreset('1w')">
          {{ t('backlog.sprints.preset1w') }}
        </button>
        <button type="button" :disabled="busy" :class="PRESET_CHIP_CLASSES" @click="applyPreset('2w')">
          {{ t('backlog.sprints.preset2w') }}
        </button>
        <button type="button" :disabled="busy" :class="PRESET_CHIP_CLASSES" @click="applyPreset('1m')">
          {{ t('backlog.sprints.preset1m') }}
        </button>
        <button type="button" :disabled="busy" :class="PRESET_CHIP_CLASSES" @click="applyPreset('monthEnd')">
          {{ t('backlog.sprints.presetMonthEnd') }}
        </button>
        <button
          v-if="startDate || endDate"
          type="button"
          :disabled="busy"
          :class="PRESET_CHIP_CLASSES"
          @click="applyPreset('clear')"
        >
          {{ t('backlog.sprints.presetClear') }}
        </button>
      </div>
    </div>

    <div v-if="!isEditing" class="flex items-center justify-between gap-3 rounded-sm border border-line bg-surface px-3 py-2">
      <div class="min-w-0">
        <p class="text-caption font-medium text-ink">{{ t('backlog.sprints.activateOnCreate') }}</p>
        <p v-if="hasActiveMilestone && activateOnCreate" class="text-tiny text-muted">
          {{ t('backlog.sprints.activateOnCreateHint') }}
        </p>
      </div>
      <UiSwitch v-model="activateOnCreate" :label="t('backlog.sprints.activateOnCreate')" :disabled="busy" />
    </div>

    <p v-if="error" role="alert" class="text-caption font-medium text-danger">{{ error }}</p>

    <div class="flex justify-end gap-2">
      <UiButton type="button" variant="quiet" size="sm" :disabled="busy" @press="emit('cancel')">
        {{ t('common.cancel') }}
      </UiButton>
      <UiButton type="submit" variant="primary" size="sm" :disabled="busy" data-testid="sprint-save-btn">
        {{ isEditing ? t('backlog.sprints.saveChanges') : t('backlog.sprints.createSprint') }}
      </UiButton>
    </div>
  </form>
</template>

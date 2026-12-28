<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useFlow } from './useFlow'

type StepState = 'feita' | 'atual' | 'depois'

const STEP_CLASSES: Record<StepState, string> = {
  feita: 'text-ink',
  atual: 'bg-ink text-bg font-semibold',
  depois: 'text-muted',
}
const DOT_CLASSES: Record<StepState, string> = {
  feita: 'bg-accent-soft text-accent',
  atual: 'bg-bg text-ink',
  depois: 'border border-line text-muted',
}

const { t } = useI18n()
const flow = useFlow()

function stateOf(index: number): StepState {
  const number = index + 1
  if (number < flow.step) {
    return 'feita'
  }
  return number === flow.step ? 'atual' : 'depois'
}

function stepTitle(name: string, index: number): string {
  const state = stateOf(index)
  const suffix = state === 'feita' ? t('team.flowSteps.doneSuffix') : state === 'atual' ? t('team.flowSteps.currentSuffix') : ''
  return `${index + 1}. ${name}${suffix}`
}
</script>

<template>
  <div class="flex max-w-full shrink-0 items-center overflow-hidden">
    <ol class="flex min-w-0 max-w-full items-center gap-1 max-md:gap-0.5">
      <li
        v-for="(name, index) in flow.names"
        :key="name"
        :class="stateOf(index) === 'atual' ? 'min-w-7.5 max-w-full' : 'shrink-0'"
      >
        <button
          type="button"
          class="flex h-7 max-w-full cursor-pointer items-center gap-1.5 rounded-full px-1 text-label transition-colors disabled:cursor-not-allowed"
          :class="[STEP_CLASSES[stateOf(index)], stateOf(index) === 'atual' ? 'min-w-0 pr-3 max-lg:pr-1' : '']"
          :title="stepTitle(name, index)"
          :aria-current="stateOf(index) === 'atual' ? 'step' : undefined"
          :disabled="stateOf(index) !== 'feita'"
          @click="flow.goTo(index + 1)"
        >
          <span
            class="grid size-5.5 shrink-0 place-items-center rounded-full text-small font-bold"
            :class="DOT_CLASSES[stateOf(index)]"
          >{{ stateOf(index) === 'feita' ? '✓' : index + 1 }}</span>
          <span v-if="stateOf(index) === 'atual'" class="max-w-36 truncate pr-0.5 max-lg:hidden">{{ name }}</span>
        </button>
      </li>
    </ol>
  </div>
</template>

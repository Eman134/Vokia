<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { DEFAULT_JITTER, sketchArrow, sketchCurvedArrow } from '../../ui/sketch/sketchPath'
import { useNovoProjeto } from './useNovoProjeto'

interface GuideStepItem {
  number: number
  title: string
  description: string
  iconPath: string
  current?: boolean
}

const { t } = useI18n()
const wizard = useNovoProjeto()
const { busy, error, linkedRepo, originKind } = storeToRefs(wizard)

const RIGHT_ARROW_PATH = sketchArrow(2, 10, 26, 10, 7, DEFAULT_JITTER)
const DOWN_ARROW_PATH = sketchArrow(10, 2, 10, 22, 9, DEFAULT_JITTER)
const ROW_RETURN_ARROW_PATH = sketchCurvedArrow(
  { x: 52, y: 2 },
  { x: 46, y: 18 },
  { x: 8, y: 24 },
  13,
  DEFAULT_JITTER,
  7,
)

const guideSteps = computed<GuideStepItem[]>(() => [
  {
    number: 1,
    title: t('projects.wizard.guideStep1Title'),
    description: t('projects.wizard.guideStep1Desc'),
    iconPath: 'M2.25 4.25h4.2l1.3 1.5h6a.75.75 0 0 1 .75.75v6a.75.75 0 0 1-.75.75H2.25a.75.75 0 0 1-.75-.75V5a.75.75 0 0 1 .75-.75Z',
    current: true,
  },
  {
    number: 2,
    title: t('projects.wizard.guideStep2Title'),
    description: t('projects.wizard.guideStep2Desc'),
    iconPath: 'M8 2.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5ZM3.5 13.5a4.5 4.5 0 0 1 9 0',
  },
  {
    number: 3,
    title: t('projects.wizard.guideStep3Title'),
    description: t('projects.wizard.guideStep3Desc'),
    iconPath: 'M3 4.5h10M3 8h7M3 11.5h5M11.5 9.5l1.5 1.5 2-2.5',
  },
  {
    number: 4,
    title: t('projects.wizard.guideStep4Title'),
    description: t('projects.wizard.guideStep4Desc'),
    iconPath: 'M5.5 6.5a2 2 0 1 1 0-4 2 2 0 0 1 0 4Zm5 1a2 2 0 1 1 0-4 2 2 0 0 1 0 4ZM2 13a3.5 3.5 0 0 1 7 0m-1 0a3.5 3.5 0 0 1 6 0',
  },
  {
    number: 5,
    title: t('projects.wizard.guideStep5Title'),
    description: t('projects.wizard.guideStep5Desc'),
    iconPath: 'M3.5 3h9a.75.75 0 0 1 .75.75v8.5a.75.75 0 0 1-.75.75h-9a.75.75 0 0 1-.75-.75v-8.5A.75.75 0 0 1 3.5 3Zm2 3.5h5m-5 3h3.5',
  },
  {
    number: 6,
    title: t('projects.wizard.guideStep6Title'),
    description: t('projects.wizard.guideStep6Desc'),
    iconPath: 'M5 3.5v9l7-4.5-7-4.5Z',
  },
])

const guideRows = computed(() => {
  const steps = guideSteps.value
  return [
    [steps[0], steps[1]],
    [steps[2], steps[3]],
    [steps[4], steps[5]],
  ]
})
</script>

<template>
  <div class="flex flex-col gap-5">
    <p v-if="originKind === 'folder' && linkedRepo" data-testid="linked-repo" class="text-caption text-muted">
      {{ t('projects.wizard.linkedRepo') }} · {{ linkedRepo }}
    </p>

    <p class="text-body text-muted">
      {{ t('projects.wizard.guideIntro') }}
    </p>

    <div class="flex flex-col gap-1.5" data-testid="wizard-getting-started-guide">
      <template v-for="(row, rowIdx) in guideRows" :key="rowIdx">
        <div class="grid grid-cols-1 items-stretch gap-1.5 sm:grid-cols-[1fr_auto_1fr] sm:gap-2">
          <!-- Left card -->
          <div
            class="flex flex-col gap-2 rounded-lg border p-3.5 transition-colors"
            :class="
              row[0].current
                ? 'border-accent/25 bg-accent-soft/15'
                : 'border-line/80 bg-surface-2/45'
            "
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex min-w-0 items-center gap-2">
                <span
                  class="grid size-6 shrink-0 place-items-center rounded-md text-tiny font-semibold"
                  :class="
                    row[0].current
                      ? 'border border-accent/25 bg-accent/12 text-accent'
                      : 'border border-line/80 bg-surface text-muted'
                  "
                >
                  {{ row[0].number }}
                </span>
                <svg
                  viewBox="0 0 16 16"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.4"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                  class="size-4 shrink-0"
                  :class="row[0].current ? 'text-accent/80' : 'text-muted/80'"
                >
                  <path :d="row[0].iconPath" />
                </svg>
                <span class="truncate text-caption font-semibold text-ink">{{ row[0].title }}</span>
              </div>

              <span
                v-if="row[0].current"
                class="shrink-0 rounded-full bg-accent/10 px-2 py-0.5 text-tiny font-medium text-accent/90"
              >
                {{ t('projects.wizard.guideStep1Badge') }}
              </span>
            </div>

            <p class="text-tiny leading-relaxed text-muted">
              {{ row[0].description }}
            </p>
          </div>

          <!-- Arrow between left and right card -->
          <div class="flex items-center justify-center text-graphite/65">
            <svg
              viewBox="0 0 28 20"
              width="28"
              height="20"
              fill="none"
              stroke="currentColor"
              aria-hidden="true"
              class="hidden sm:block"
            >
              <path :d="RIGHT_ARROW_PATH" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
            <svg
              viewBox="0 0 20 24"
              width="20"
              height="24"
              fill="none"
              stroke="currentColor"
              aria-hidden="true"
              class="block sm:hidden"
            >
              <path :d="DOWN_ARROW_PATH" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
          </div>

          <!-- Right card -->
          <div
            class="flex flex-col gap-2 rounded-lg border border-line/80 bg-surface-2/45 p-3.5 transition-colors"
          >
            <div class="flex min-w-0 items-center gap-2">
              <span
                class="grid size-6 shrink-0 place-items-center rounded-md border border-line/80 bg-surface text-tiny font-semibold text-muted"
              >
                {{ row[1].number }}
              </span>
              <svg
                viewBox="0 0 16 16"
                fill="none"
                stroke="currentColor"
                stroke-width="1.4"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
                class="size-4 shrink-0 text-muted/80"
              >
                <path :d="row[1].iconPath" />
              </svg>
              <span class="truncate text-caption font-semibold text-ink">{{ row[1].title }}</span>
            </div>

            <p class="text-tiny leading-relaxed text-muted">
              {{ row[1].description }}
            </p>
          </div>
        </div>

        <!-- Arrow between rows (2 -> 3, 4 -> 5) -->
        <div v-if="rowIdx < guideRows.length - 1" class="flex justify-center text-graphite/65">
          <svg
            viewBox="0 0 60 28"
            width="60"
            height="28"
            fill="none"
            stroke="currentColor"
            aria-hidden="true"
            class="hidden sm:block"
          >
            <path :d="ROW_RETURN_ARROW_PATH" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          <svg
            viewBox="0 0 20 24"
            width="20"
            height="24"
            fill="none"
            stroke="currentColor"
            aria-hidden="true"
            class="block sm:hidden"
          >
            <path :d="DOWN_ARROW_PATH" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </div>
      </template>
    </div>

    <div v-if="error?.field === 'general'" data-testid="create-error">
      <UiNotice :text="error.message" @close="error = null" />
    </div>

    <div class="flex flex-wrap items-center justify-end gap-2 pt-1">
      <UiButton variant="quiet" size="lg" data-testid="step-back" @press="wizard.back">
        {{ t('common.back') }}
      </UiButton>
      <UiButton
        variant="primary"
        size="lg"
        :disabled="busy"
        data-testid="step-create"
        @press="wizard.create(false)"
      >
        {{ t('projects.wizard.finish') }}
      </UiButton>
    </div>
  </div>
</template>

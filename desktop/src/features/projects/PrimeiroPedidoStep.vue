<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiNotice from '../../ui/UiNotice.vue'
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
</script>

<template>
  <div class="flex flex-col gap-5">
    <p v-if="originKind === 'folder' && linkedRepo" data-testid="linked-repo" class="text-caption text-muted">
      {{ t('projects.wizard.linkedRepo') }} · {{ linkedRepo }}
    </p>

    <p class="text-body text-muted">
      {{ t('projects.wizard.guideIntro') }}
    </p>

    <ol class="grid grid-cols-1 gap-3 sm:grid-cols-2" data-testid="wizard-getting-started-guide">
      <li
        v-for="item in guideSteps"
        :key="item.number"
        class="flex flex-col gap-2 rounded-lg border p-3.5 transition-colors"
        :class="
          item.current
            ? 'border-accent/40 bg-accent-soft/25'
            : 'border-line bg-surface-2/70'
        "
      >
        <div class="flex items-center justify-between gap-2">
          <div class="flex min-w-0 items-center gap-2">
            <span
              class="grid size-6 shrink-0 place-items-center rounded-md text-tiny font-semibold"
              :class="
                item.current
                  ? 'bg-accent text-white'
                  : 'border border-line bg-surface text-ink'
              "
            >
              {{ item.number }}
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
              :class="item.current ? 'text-accent' : 'text-muted'"
            >
              <path :d="item.iconPath" />
            </svg>
            <span class="truncate text-caption font-semibold text-ink">{{ item.title }}</span>
          </div>

          <span
            v-if="item.current"
            class="shrink-0 rounded-full bg-accent/15 px-2 py-0.5 text-tiny font-medium text-accent"
          >
            {{ t('projects.wizard.guideStep1Badge') }}
          </span>
        </div>

        <p class="text-tiny leading-relaxed text-muted">
          {{ item.description }}
        </p>
      </li>
    </ol>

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

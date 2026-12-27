<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import VokiaMascot from '../brand/VokiaMascot.vue'
import TourOpen from './TourOpen.vue'
import TourTrial from './TourTrial.vue'
import { useGuidedTour } from './useGuidedTour'
import { useTourPlacement } from './useTourPlacement'

const { t } = useI18n()
const tour = useGuidedTour()
const card = ref<HTMLElement | null>(null)
const { highlight, position } = useTourPlacement(() => tour.currentStep, card)

const HIGHLIGHT_PADDING = 4
const LEFT_CORNER_CLASSES = 'bottom-20 left-4'
const RIGHT_CORNER_CLASSES = 'bottom-20 right-6'
const SKIP_CLASSES = `cursor-pointer rounded-sm px-1 text-caption text-muted underline underline-offset-2 hover:text-ink ${INK_FOCUS_CLASSES}`

const cornerClasses = computed(() => (tour.currentStep?.side === 'left' && !highlight.value ? LEFT_CORNER_CLASSES : RIGHT_CORNER_CLASSES))
const cardStyle = computed(() => (position.value ? { left: `${position.value.left}px`, top: `${position.value.top}px` } : undefined))
const highlightStyle = computed(() =>
  highlight.value
    ? {
        left: `${highlight.value.left - HIGHLIGHT_PADDING}px`,
        top: `${highlight.value.top - HIGHLIGHT_PADDING}px`,
        width: `${highlight.value.width + HIGHLIGHT_PADDING * 2}px`,
        height: `${highlight.value.height + HIGHLIGHT_PADDING * 2}px`,
      }
    : undefined,
)
const nextLabel = computed(() => {
  // Criar o projeto retoma o tour: a etapa sem projeto encerra só a primeira parte.
  if (!tour.isGuidedSequence || tour.currentStep?.needs === 'no-project') return t('onboarding.tour.gotIt')
  return tour.isLastStep ? t('onboarding.tour.finish') : t('common.next')
})
</script>

<template>
  <template v-if="tour.currentStep">
    <!-- Só contorna: o elemento destacado continua clicável, e usá-lo faz o tour andar. -->
    <div
      v-if="highlightStyle"
      class="pointer-events-none fixed z-49 rounded-md border-2 border-dashed border-accent transition-[left,top,width,height] duration-200 ease-out motion-reduce:transition-none"
      :style="highlightStyle"
      aria-hidden="true"
      data-testid="guided-tour-highlight"
    />
    <aside
      ref="card"
      aria-live="polite"
      data-testid="guided-tour-card"
      :data-step="tour.currentStep.id"
      class="fixed z-49 flex w-72 max-w-[calc(100vw-1.5rem)] flex-col gap-3 rounded-md border border-line bg-surface p-4 shadow-paper"
      :class="position ? '' : cornerClasses"
      :style="cardStyle"
    >
      <header class="flex items-start gap-3">
        <VokiaMascot look="animado" :size="28" animated />
        <div class="min-w-0 flex-1">
          <p class="text-small text-muted">
            {{
              tour.isGuidedSequence
                ? t('onboarding.tour.stepOf', { current: tour.currentStepNumber, total: tour.totalSteps })
                : t('onboarding.tour.firstTimeHere')
            }}
          </p>
          <h3 class="text-control font-semibold text-ink">{{ t(`onboarding.tour.steps.${tour.currentStep.id}.title`) }}</h3>
        </div>
      </header>

      <p class="text-caption leading-relaxed text-muted">{{ t(`onboarding.tour.steps.${tour.currentStep.id}.description`) }}</p>
      <p class="text-caption text-ink">{{ t(`onboarding.tour.steps.${tour.currentStep.id}.firstActionHint`) }}</p>
      <TourTrial
        v-if="tour.currentStep.trial"
        :key="tour.currentStep.id"
        :destination="tour.currentStep.trial"
        :prompt="t(`onboarding.tour.steps.${tour.currentStep.id}.trialPrompt`)"
      />
      <TourOpen v-if="tour.currentStep.opens" :target="tour.currentStep.opens" />

      <footer class="flex flex-wrap items-center justify-between gap-2 border-t border-line pt-3">
        <button type="button" :class="SKIP_CLASSES" data-testid="guided-tour-skip" @click="tour.skipAll()">
          {{ t('onboarding.tour.skipOnboarding') }}
        </button>
        <div class="flex items-center gap-1.5">
          <UiButton v-if="tour.isGuidedSequence && tour.currentStepNumber > 1" variant="quiet" size="sm" data-testid="guided-tour-back" @press="tour.prevStep()">
            {{ t('common.back') }}
          </UiButton>
          <UiButton v-if="!tour.isGuidedSequence" variant="quiet" size="sm" data-testid="guided-tour-start" @press="tour.startTour()">
            {{ t('onboarding.tour.guidedTour') }}
          </UiButton>
          <UiButton variant="primary" size="sm" data-testid="guided-tour-next" @press="tour.nextStep()">{{ nextLabel }}</UiButton>
        </div>
      </footer>
    </aside>
  </template>
</template>

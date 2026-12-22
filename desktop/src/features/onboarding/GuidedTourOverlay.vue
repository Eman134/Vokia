<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import VokiaMascot from '../brand/VokiaMascot.vue'
import { useGuidedTour } from './useGuidedTour'

const { t } = useI18n()
const tour = useGuidedTour()
const navigation = useNavigation()

const SKIP_CLASSES = `cursor-pointer rounded-sm px-1 text-caption text-muted underline underline-offset-2 hover:text-ink ${INK_FOCUS_CLASSES}`
</script>

<template>
  <aside
    v-if="tour.currentStep"
    aria-live="polite"
    data-testid="guided-tour-card"
    class="fixed bottom-20 right-6 z-40 flex w-88 max-w-[calc(100vw-2rem)] flex-col gap-3 rounded-md border border-line bg-surface p-4 shadow-paper"
  >
    <header class="flex items-start gap-3">
      <VokiaMascot look="animado" :size="28" animated />
      <div class="min-w-0 flex-1">
        <p class="text-small text-muted">
          <template v-if="tour.isGuidedSequence">
            {{ t('onboarding.tour.stepOf', { current: tour.currentStepNumber, total: tour.totalSteps }) }}
          </template>
          <template v-else>
            {{ t('onboarding.tour.firstTimeHere') }}
          </template>
        </p>
        <h3 class="text-control font-semibold text-ink">{{ tour.currentStep.title }}</h3>
      </div>
    </header>

    <p class="text-caption leading-relaxed text-muted">
      {{ tour.currentStep.description }}
    </p>

    <div
      v-if="tour.currentStep.interactiveTest"
      class="flex flex-col gap-2 rounded-md bg-surface-2 p-3"
    >
      <p class="text-caption leading-relaxed text-ink">
        {{ tour.presetPrompt }}
      </p>
      <div class="flex items-center justify-between gap-2">
        <UiButton
          variant="primary"
          size="sm"
          :disabled="tour.testStatus === 'running'"
          @press="tour.runTestPrompt()"
        >
          {{ tour.testStatus === 'running' ? t('onboarding.tour.running') : t('onboarding.tour.run') }}
        </UiButton>
        <button
          v-if="tour.testStatus === 'done'"
          type="button"
          class="cursor-pointer text-caption font-medium text-ink underline underline-offset-2"
          @click="navigation.openConversation()"
        >
          {{ t('onboarding.tour.openConversation') }}
        </button>
      </div>
      <p v-if="tour.testStatus === 'running'" class="text-caption text-muted">
        {{ t('onboarding.tour.waitingOrchestrator') }}
      </p>
      <div
        v-else-if="tour.testStatus === 'done' && tour.testResultText"
        class="max-h-32 overflow-y-auto rounded-sm bg-surface p-2 text-caption leading-relaxed text-ink whitespace-pre-wrap"
      >
        {{ tour.testResultText }}
      </div>
      <p v-else-if="tour.testStatus === 'error' && tour.testError" class="text-caption text-danger">
        {{ tour.testError }}
      </p>
    </div>

    <p v-else class="text-caption text-ink">{{ tour.currentStep.firstActionHint }}</p>

    <footer class="flex items-center justify-between gap-2 border-t border-line pt-3">
      <button
        type="button"
        :class="SKIP_CLASSES"
        data-testid="guided-tour-skip"
        @click="tour.skipAll()"
      >
        {{ t('onboarding.tour.skipOnboarding') }}
      </button>
      <div class="flex items-center gap-1.5">
        <UiButton
          v-if="tour.isGuidedSequence && tour.currentStepNumber > 1"
          variant="quiet"
          size="lg"
          @press="tour.prevStep()"
        >
          {{ t('common.back') }}
        </UiButton>
        <UiButton
          v-if="!tour.isGuidedSequence"
          variant="quiet"
          size="lg"
          @press="tour.startTour()"
        >
          {{ t('onboarding.tour.guidedTour') }}
        </UiButton>
        <UiButton variant="primary" size="lg" @press="tour.nextStep()">
          <template v-if="tour.isGuidedSequence">
            {{ tour.currentStepNumber >= tour.totalSteps ? t('onboarding.tour.finish') : t('common.next') }}
          </template>
          <template v-else>
            {{ t('onboarding.tour.gotIt') }}
          </template>
        </UiButton>
      </div>
    </footer>
  </aside>
</template>

<script setup lang="ts">
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import VokiaMascot from '../brand/VokiaMascot.vue'
import { useGuidedTour } from './useGuidedTour'

const tour = useGuidedTour()
const navigation = useNavigation()
</script>

<template>
  <aside
    v-if="tour.currentStep"
    aria-live="polite"
    data-testid="guided-tour-card"
    class="fixed bottom-20 right-6 z-40 flex w-96 max-w-[calc(100vw-2rem)] flex-col gap-3 rounded-lg border border-line bg-surface p-4 shadow-paper"
  >
    <header class="flex items-start justify-between gap-2.5">
      <div class="flex min-w-0 items-center gap-2.5">
        <VokiaMascot look="animado" :size="30" animated />
        <div class="min-w-0">
          <p class="text-[11px] font-medium uppercase tracking-wide text-muted">
            <template v-if="tour.isGuidedSequence">
              Etapa {{ tour.currentStepNumber }} de {{ tour.totalSteps }}
            </template>
            <template v-else>
              Primeira vez aqui
            </template>
          </p>
          <h3 class="truncate text-control font-semibold text-ink">{{ tour.currentStep.title }}</h3>
        </div>
      </div>
      <button
        type="button"
        class="shrink-0 cursor-pointer rounded px-1.5 py-0.5 text-caption text-muted transition-colors hover:bg-hover hover:text-ink"
        @click="tour.skipAll()"
      >
        Pular onboarding
      </button>
    </header>

    <p class="text-caption leading-relaxed text-ink/90">
      {{ tour.currentStep.description }}
    </p>

    <div
      v-if="tour.currentStep.interactiveTest"
      class="flex flex-col gap-2 rounded-md border border-line bg-paper/80 p-2.5"
    >
      <span class="text-[11px] font-medium uppercase tracking-wide text-muted">
        Prompt pronto
      </span>
      <p class="text-caption leading-relaxed text-ink">
        {{ tour.presetPrompt }}
      </p>
      <div class="flex items-center justify-between gap-2 pt-0.5">
        <UiButton
          variant="primary"
          size="sm"
          :disabled="tour.testStatus === 'running'"
          @press="tour.runTestPrompt()"
        >
          {{ tour.testStatus === 'running' ? 'Executando...' : 'Executar' }}
        </UiButton>
        <button
          v-if="tour.testStatus === 'done'"
          type="button"
          class="cursor-pointer text-caption font-medium text-ink underline underline-offset-2"
          @click="navigation.goTo('conversas')"
        >
          Abrir conversa
        </button>
      </div>
      <p v-if="tour.testStatus === 'running'" class="text-caption text-muted">
        Aguardando resposta do orquestrador...
      </p>
      <div
        v-else-if="tour.testStatus === 'done' && tour.testResultText"
        class="max-h-32 overflow-y-auto rounded border border-line/70 bg-surface p-2 text-caption leading-relaxed text-ink whitespace-pre-wrap"
      >
        {{ tour.testResultText }}
      </div>
      <p v-else-if="tour.testStatus === 'error' && tour.testError" class="text-caption text-danger">
        {{ tour.testError }}
      </p>
    </div>

    <div
      v-else
      class="rounded-md border border-line/80 bg-paper/70 px-2.5 py-2 text-caption text-muted"
    >
      {{ tour.currentStep.firstActionHint }}
    </div>

    <div v-if="tour.isGuidedSequence" class="h-1 w-full overflow-hidden rounded-full bg-hover">
      <div
        class="h-full rounded-full bg-ink transition-all duration-200"
        :style="{ width: `${Math.round((tour.currentStepNumber / tour.totalSteps) * 100)}%` }"
      />
    </div>

    <footer class="flex items-center justify-between gap-2 pt-0.5">
      <UiButton variant="quiet" size="sm" @press="tour.skipCurrent()">
        Pular esta
      </UiButton>
      <div class="flex items-center gap-1.5">
        <UiButton
          v-if="tour.isGuidedSequence && tour.currentStepNumber > 1"
          variant="quiet"
          size="sm"
          @press="tour.prevStep()"
        >
          Voltar
        </UiButton>
        <UiButton
          v-if="!tour.isGuidedSequence"
          variant="quiet"
          size="sm"
          @press="tour.startTour()"
        >
          Tour guiado
        </UiButton>
        <UiButton variant="primary" size="sm" @press="tour.nextStep()">
          <template v-if="tour.isGuidedSequence">
            {{ tour.currentStepNumber >= tour.totalSteps ? 'Concluir' : 'Próximo' }}
          </template>
          <template v-else>
            Entendi
          </template>
        </UiButton>
      </div>
    </footer>
  </aside>
</template>

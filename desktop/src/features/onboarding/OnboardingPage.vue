<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import UiSketchBox from '../../ui/UiSketchBox.vue'
import UiStepDots from '../../ui/UiStepDots.vue'
import VokiaLogo from '../brand/VokiaLogo.vue'
import { useFlow } from '../team/useFlow'
import { useProjects } from '../projects/useProjects'
import { useProfileDraft } from '../profile/useProfileDraft'
import { useUserProfile } from '../profile/useUserProfile'
import BoasVindasStep from './steps/BoasVindasStep.vue'
import NomeStep from './steps/NomeStep.vue'
import FotoStep from './steps/FotoStep.vue'
import ProvedoresStep from './steps/ProvedoresStep.vue'
import ProntoStep from './steps/ProntoStep.vue'
import { useGuidedTour } from './useGuidedTour'
import { useOnboardingLlm } from './useOnboardingLlm'

type StepId = 'boas-vindas' | 'nome' | 'foto' | 'provedores' | 'pronto'

interface OnboardingStep {
  id: StepId
  view: Component
  forwardLabelKey: string
}

const STEPS: readonly OnboardingStep[] = [
  { id: 'boas-vindas', view: BoasVindasStep, forwardLabelKey: 'onboarding.steps.start' },
  { id: 'nome', view: NomeStep, forwardLabelKey: 'onboarding.steps.continue' },
  { id: 'foto', view: FotoStep, forwardLabelKey: 'onboarding.steps.continue' },
  { id: 'provedores', view: ProvedoresStep, forwardLabelKey: 'onboarding.steps.continue' },
  { id: 'pronto', view: ProntoStep, forwardLabelKey: 'onboarding.steps.startTour' },
]
// Último passo de perfil: é onde nome e foto são salvos juntos.
const SAVE_STEP_ID: StepId = 'foto'
const LAST_INDEX = STEPS.length - 1

const ARROW_SIZE = 14
const ARROW_PATH = 'M3 8h9M8.5 4.5 12 8l-3.5 3.5'

const { t } = useI18n()
const navigation = useNavigation()
const profile = useUserProfile()
const profileDraft = useProfileDraft()
const onboardingLlm = useOnboardingLlm()
const projects = useProjects()
const guidedTour = useGuidedTour()
profileDraft.begin()
const index = ref(firstStepIndex())
const flow = useFlow()
flow.start('onboarding', index.value + 1)
const current = computed(() => STEPS[index.value])
const isFirst = computed(() => index.value === 0)
const isLast = computed(() => index.value === LAST_INDEX)
const hasProjects = computed(() => projects.projects.length > 0)
const advancing = ref(false)
const forwardDisabled = computed(() => {
  if (advancing.value) return true
  if (current.value.id === 'nome') return !profileDraft.nameValid
  return current.value.id === SAVE_STEP_ID && !profileDraft.valid
})

watch(index, (value) => flow.goTo(value + 1))
watch(
  () => flow.step,
  (value) => {
    index.value = value - 1
  },
)
onBeforeUnmount(() => flow.finish())

function firstStepIndex(): number {
  // Com o nome salvo e sem foto, o perfil parou no meio: retoma dali. No primeiro acesso começa pelas boas-vindas.
  return profile.pendingStep === SAVE_STEP_ID ? STEPS.findIndex((step) => step.id === SAVE_STEP_ID) : 0
}

function back(): void {
  index.value -= 1
}

async function forward(): Promise<void> {
  if (advancing.value) return
  advancing.value = true
  try {
    await leaveCurrentStep()
  } finally {
    advancing.value = false
  }
}

async function leaveCurrentStep(): Promise<void> {
  if (current.value.id === SAVE_STEP_ID && !(await profileDraft.submit())) return
  if (current.value.id === 'provedores') {
    try {
      await onboardingLlm.persist()
    } catch {
      // Não bloqueia conclusão do onboarding se settings ainda não persistir
    }
  }
  if (isLast.value) {
    navigation.openHome()
    guidedTour.startTour()
    return
  }
  index.value += 1
}

function leaveWithoutTour(): void {
  if (hasProjects.value) navigation.openHome()
  else navigation.goTo('novo-projeto')
}
</script>

<template>
  <!-- `pb-24`: a pílula de etapas flutua embaixo e não pode cobrir os botões do cartão. -->
  <div class="relative flex min-h-0 min-w-0 flex-1 items-center justify-center overflow-y-auto bg-paper/75 px-4 pt-8 pb-24 text-ink">
    <main class="flex max-h-full w-[min(560px,100%)] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper">
      <header class="flex items-center justify-between gap-3 border-b border-line px-5 py-3">
        <div class="flex items-center gap-2">
          <UiSketchBox bold>
            <span class="grid size-6 place-items-center text-ink" :style="{ '--logo-cut': 'var(--color-paper)' }">
              <VokiaLogo variant="cheio" :size="16" />
            </span>
          </UiSketchBox>
          <b class="text-body font-semibold tracking-tight text-ink">Vokia</b>
        </div>
        <UiStepDots :total="STEPS.length" :current="index" />
      </header>

      <div class="flex min-h-0 flex-1 flex-col items-center gap-6 overflow-y-auto px-6 py-6 sm:px-7">
        <component :is="current.view" />
      </div>

      <footer
        class="flex w-full items-center gap-2 border-t border-line bg-paper/40 px-5 py-3"
        :class="isFirst ? 'justify-end' : 'justify-between'"
      >
        <UiButton v-if="!isFirst" variant="quiet" size="lg" @press="back">{{ t('common.back') }}</UiButton>
        <UiButton v-if="isLast" variant="quiet" size="lg" class="ml-auto" data-testid="onboarding-leave" @press="leaveWithoutTour">
          {{ hasProjects ? t('onboarding.steps.openWork') : t('onboarding.steps.createProject') }}
        </UiButton>
        <UiButton variant="primary" size="lg" :disabled="forwardDisabled" data-testid="onboarding-forward" @press="forward">
          {{ t(current.forwardLabelKey) }}
          <svg
            :width="ARROW_SIZE"
            :height="ARROW_SIZE"
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path :d="ARROW_PATH" />
          </svg>
        </UiButton>
      </footer>
    </main>
  </div>
</template>

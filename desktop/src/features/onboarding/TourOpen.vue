<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import { useSidePanel } from '../sidePanel/useSidePanel'
import { NEW_THREAD_TARGET, type TourOpenTarget } from './tourSteps'
import { useGuidedTour } from './useGuidedTour'

const props = defineProps<{ target: TourOpenTarget }>()

const { t } = useI18n()
const navigation = useNavigation()
const panel = useSidePanel()
const tour = useGuidedTour()

const OPENERS: Record<TourOpenTarget, () => void> = {
  // O menu é um popover local do botão da barra lateral.
  newThreadMenu: () => document.querySelector<HTMLElement>(`${NEW_THREAD_TARGET}[aria-expanded="false"]`)?.click(),
  projectPage: () => {
    tour.nextStep()
    navigation.goTo('backlog')
  },
  sidePanel: () => {
    if (!panel.columnShown) panel.toggle()
  },
}
</script>

<template>
  <UiButton variant="approve" size="sm" class="self-start" data-testid="guided-tour-open" @press="OPENERS[props.target]()">
    {{ t(`onboarding.tour.open.${props.target}`) }}
  </UiButton>
</template>

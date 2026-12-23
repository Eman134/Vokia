<script setup lang="ts">
import { computed, watch } from 'vue'
import NewRequestDialog from '../features/backlog/NewRequestDialog.vue'
import PlanDialog from '../features/backlog/PlanDialog.vue'
import TaskItemModal from '../features/backlog/TaskItemModal.vue'
import CelebrationOverlay from '../features/balloon/CelebrationOverlay.vue'
import GuidedTourOverlay from '../features/onboarding/GuidedTourOverlay.vue'
import { useGuidedTour } from '../features/onboarding/useGuidedTour'
import ProviderProblemsCard from '../features/providers/ProviderProblemsCard.vue'
import ProviderSetupDialog from '../features/providers/ProviderSetupDialog.vue'
import ProviderUpdatePrompt from '../features/providers/ProviderUpdatePrompt.vue'
import QuickRunDialog from '../features/quickRun/QuickRunDialog.vue'
import { useQuickRun } from '../features/quickRun/useQuickRun'
import GlobalSearchDialog from '../features/search/GlobalSearchDialog.vue'
import { useGlobalSearch } from '../features/search/useGlobalSearch'
import SettingsModal from '../features/settings/SettingsModal.vue'
import TerminalModelPalette from '../features/terminal/TerminalModelPalette.vue'
import UpdatePrompt from '../features/updater/UpdatePrompt.vue'
import CloseConfirmDialog from './CloseConfirmDialog.vue'
import { useNavigation } from './useNavigation'

const globalSearch = useGlobalSearch()
const quickRun = useQuickRun()
const navigation = useNavigation()
const guidedTour = useGuidedTour()
// O aviso de atualização dos CLIs cobriria os botões do onboarding e o cartão do tour: espera eles terminarem.
const guiding = computed(() => navigation.page === 'onboarding' || guidedTour.currentStep !== null)

// Paletas de comando são mutuamente exclusivas para evitar sobreposição de foco e atalhos.
watch(
  () => globalSearch.isOpen,
  (open) => {
    if (open && quickRun.isOpen) quickRun.close()
  },
)
watch(
  () => quickRun.isOpen,
  (open) => {
    if (open && globalSearch.isOpen) globalSearch.closeDialog()
  },
)
</script>

<template>
  <!-- Modais de trabalho -->
  <NewRequestDialog />
  <TaskItemModal />
  <PlanDialog />
  <ProviderSetupDialog />
  <!-- Montado só ao abrir: entra por último no body e cobre o diálogo de onde foi chamado. -->
  <SettingsModal v-if="navigation.settingsOpen" />

  <!-- Paletas rápidas (Ctrl+K / Ctrl+Shift+K / modelos) -->
  <GlobalSearchDialog />
  <QuickRunDialog />
  <TerminalModelPalette />

  <!-- Avisos de sistema e atualizações -->
  <ProviderProblemsCard />
  <ProviderUpdatePrompt v-if="!guiding" />
  <UpdatePrompt />

  <!-- Onboarding, celebração e confirmação de encerramento -->
  <CelebrationOverlay />
  <GuidedTourOverlay />
  <CloseConfirmDialog />
</template>

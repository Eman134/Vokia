<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import UiConfirm from '../../../ui/UiConfirm.vue'
import { useConsole } from '../../console/useConsole'
import { useAvatarProfiles } from '../../identities/useAvatarProfiles'
import { useGuidedTour } from '../../onboarding/useGuidedTour'
import { useProjects } from '../../projects/useProjects'
import { useFeed } from '../../team/useFeed'
import { useTheme } from '../../theme/useTheme'
import { eraseAllData } from '../settingsApi'
import { ONBOARDING_PAGE } from './settingActions'
import { ERROR_CLASSES, STACK_CLASSES } from './settingRowClasses'

// Limita a largura do controle: a mensagem de confirmação é longa e, sem limite, empurra o rótulo para uma coluna estreita.
const ERASE_CLASSES = `${STACK_CLASSES} max-w-md`

const { t } = useI18n()
const erasing = ref(false)
const error = ref<string | null>(null)

// Depois de apagar, recarrega o que o app mantém em memória e volta ao onboarding.
async function reloadAfterErase(): Promise<void> {
  useConsole().forgetAll()
  await useProjects().load()
  await useFeed().restoreHistory()
  await useTheme().load()
  await useAvatarProfiles().load()
  useGuidedTour().resetTour()
  useNavigation().goTo(ONBOARDING_PAGE)
}

async function eraseEverything(): Promise<void> {
  erasing.value = true
  error.value = null
  try {
    await eraseAllData()
  } catch (cause) {
    error.value = t('settings.errors.eraseFailed', { error: String(cause) })
    erasing.value = false
    return
  }
  try {
    await reloadAfterErase()
  } catch (cause) {
    error.value = t('settings.errors.eraseReloadFailed', { error: String(cause) })
  } finally {
    erasing.value = false
  }
}
</script>

<template>
  <div :class="ERASE_CLASSES">
    <UiConfirm :label="t('settings.eraseLabel')" :message="t('settings.eraseMessage')" :confirm-label="t('settings.eraseConfirm')" :busy="erasing" @confirm="eraseEverything" />
    <p v-if="error" role="alert" :class="ERROR_CLASSES">{{ error }}</p>
  </div>
</template>

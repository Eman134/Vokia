<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiConfirmDialog from '../../../ui/UiConfirmDialog.vue'
import UiSwitch from '../../../ui/UiSwitch.vue'
import { useArtifactTriage } from '../useArtifactTriage'

const { t } = useI18n()
const triage = useArtifactTriage()
const remember = ref(false)

watch(() => triage.consent, () => (remember.value = false))
// Sair da página sem responder vale como recusa: a triagem não pode ficar esperando um diálogo que sumiu.
onBeforeUnmount(() => void triage.answerConsent(false))
</script>

<template>
  <UiConfirmDialog
    :open="triage.consent !== null"
    :title="t('artifacts.triage.consentTitle')"
    :confirm-label="t('artifacts.triage.consentConfirm')"
    test-id="artifact-triage-consent"
    confirm-test-id="artifact-triage-consent-accept"
    cancel-test-id="artifact-triage-consent-cancel"
    @close="triage.answerConsent(false)"
    @confirm="triage.answerConsent(true, remember)"
  >
    <div class="flex flex-col gap-3 text-pretty text-caption text-muted">
      <p>{{ t('artifacts.triage.consentRisk', { provider: triage.consent?.provider ?? '' }) }}</p>
      <p>{{ t('artifacts.triage.consentAlternative') }}</p>
      <div class="flex items-center justify-between gap-4 border-t border-line pt-3">
        <span class="text-ink">{{ t('artifacts.triage.consentRemember') }}</span>
        <UiSwitch v-model="remember" :label="t('artifacts.triage.consentRemember')" data-testid="artifact-triage-consent-remember" />
      </div>
    </div>
  </UiConfirmDialog>
</template>

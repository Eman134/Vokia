<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import {
  fetchFirecrawlStatus,
  saveFirecrawlSettings,
  type FirecrawlConsent,
  type FirecrawlStatus,
} from './firecrawlApi'

const CARD_CLASSES = 'flex flex-col gap-4 rounded-md border border-line bg-surface p-5'
const INPUT_CLASSES = `h-9 w-full rounded-md border border-line bg-surface px-3 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const LABEL_TEXT_CLASSES = 'text-label font-medium text-muted'
const STATUS_ROW_CLASSES = 'flex flex-col gap-1 rounded-md border border-line bg-surface-2 p-3'
const LOCAL_INSTALL_COMMAND = 'cargo install firecrawl-local'
const LOCAL_SERVE_COMMAND = 'firecrawl-local serve'

const { t } = useI18n()

const status = ref<FirecrawlStatus | null>(null)
const apiKey = ref('')
const saving = ref(false)
const feedback = ref<string | null>(null)
const error = ref<string | null>(null)

const enabled = computed(() => status.value?.consent === 'granted')
const consentLabel = computed(() => (status.value ? t(`settings.firecrawl.consent.${status.value.consent}`) : ''))
const backendLabel = computed(() => (status.value ? t(`settings.firecrawl.backend.${status.value.backend}`) : ''))
const sendsToCloud = computed(() => status.value !== null && status.value.backend !== 'local')
const localNeedsNode = computed(() => status.value?.localAvailable === true && !status.value.npxAvailable)

onMounted(async () => {
  try {
    status.value = await fetchFirecrawlStatus()
  } catch (err) {
    error.value = t('settings.firecrawl.loadError', { error: String(err) })
  }
})

async function persist(consent: FirecrawlConsent, key?: string): Promise<void> {
  saving.value = true
  feedback.value = null
  error.value = null
  try {
    status.value = await saveFirecrawlSettings(consent, key)
    feedback.value = t('settings.firecrawl.savedFeedback')
  } catch (err) {
    error.value = t('settings.firecrawl.saveError', { error: String(err) })
  } finally {
    saving.value = false
  }
}

function toggle(next: boolean): void {
  void persist(next ? 'granted' : 'declined')
}

async function saveKey(): Promise<void> {
  if (!status.value || apiKey.value.trim() === '') return
  await persist(status.value.consent, apiKey.value.trim())
  apiKey.value = ''
}

function removeKey(): void {
  if (!status.value) return
  void persist(status.value.consent, '')
}
</script>

<template>
  <section :class="CARD_CLASSES" :aria-label="t('settings.firecrawl.title')" data-testid="firecrawl-settings">
    <div class="flex items-start justify-between gap-3">
      <div>
        <h3 class="text-control font-semibold text-ink">{{ t('settings.firecrawl.title') }}</h3>
        <p class="text-caption text-muted">{{ t('settings.firecrawl.description') }}</p>
      </div>
      <UiSwitch
        :model-value="enabled"
        :disabled="saving || status === null"
        :label="t('settings.firecrawl.switchAria')"
        @update:model-value="toggle"
      />
    </div>

    <div v-if="status" :class="STATUS_ROW_CLASSES" data-testid="firecrawl-status">
      <p class="text-small text-ok">{{ t('settings.firecrawl.nativeReader') }}</p>
      <p class="text-small text-ink">{{ consentLabel }}</p>
      <p class="text-small text-muted">{{ t('settings.firecrawl.backendLabel', { backend: backendLabel }) }}</p>
      <p v-if="sendsToCloud" class="text-small text-warn-text">{{ t('settings.firecrawl.cloudNotice') }}</p>
      <p v-if="status.backend === 'keyless'" class="text-small text-muted">{{ t('settings.firecrawl.keylessMayFail') }}</p>
      <p v-if="status.localAvailable" class="text-small text-ok">{{ t('settings.firecrawl.localDetected') }}</p>
      <p v-else class="text-small text-muted">
        {{ t('settings.firecrawl.localHint', { install: LOCAL_INSTALL_COMMAND, serve: LOCAL_SERVE_COMMAND }) }}
      </p>
      <p v-if="localNeedsNode" class="text-small text-warn-text">{{ t('settings.firecrawl.localNeedsNode') }}</p>
    </div>

    <div class="flex flex-col gap-1.5">
      <span :class="LABEL_TEXT_CLASSES">{{ t('settings.firecrawl.apiKeyLabel') }}</span>
      <div class="flex items-center gap-2">
        <input
          v-model="apiKey"
          type="password"
          autocomplete="off"
          :placeholder="status?.hasApiKey ? t('settings.firecrawl.apiKeySaved') : 'fc-…'"
          :class="INPUT_CLASSES"
          data-testid="firecrawl-api-key"
          @keydown.enter.prevent="saveKey"
        />
        <UiButton
          variant="primary"
          size="sm"
          :disabled="saving || apiKey.trim() === ''"
          data-testid="firecrawl-save-key"
          @press="saveKey"
        >
          {{ saving ? t('common.saving') : t('settings.firecrawl.saveKey') }}
        </UiButton>
        <UiButton
          v-if="status?.hasApiKey"
          variant="quiet"
          size="sm"
          :disabled="saving"
          data-testid="firecrawl-remove-key"
          @press="removeKey"
        >
          {{ t('settings.firecrawl.removeKey') }}
        </UiButton>
      </div>
      <p class="text-small text-muted">{{ t('settings.firecrawl.apiKeyHint') }}</p>
    </div>

    <p v-if="feedback" class="text-small text-ok">{{ feedback }}</p>
    <p v-if="error" class="text-small text-danger">{{ error }}</p>
  </section>
</template>

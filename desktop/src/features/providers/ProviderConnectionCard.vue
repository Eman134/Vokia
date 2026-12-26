<script setup lang="ts">
import { computed, ref, toRef } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import ProviderConnectPanel from './card/ProviderConnectPanel.vue'
import ProviderEnvSection from './card/ProviderEnvSection.vue'
import ProviderSettingsBar from './card/ProviderSettingsBar.vue'
import { diagnosticStateOf, SOURCE_LABEL_KEYS, STATUS_BADGES } from './card/providerCardStatus'
import { useProviderEnv } from './card/useProviderEnv'
import { useProviderLogin } from './card/useProviderLogin'
import type { ProviderWithStatus, TestProviderResult } from './providersApi'
import { useProviders } from './useProviders'

const props = withDefaults(
  defineProps<{ provider: ProviderWithStatus; selected?: boolean; selectable?: boolean; showSettingsControls?: boolean }>(),
  { selected: false, selectable: false, showSettingsControls: false },
)
const emit = defineEmits<{ select: [id: string] }>()

const { t } = useI18n()
const store = useProviders()
const provider = toRef(props, 'provider')
const env = useProviderEnv(computed(() => props.provider.id))
const login = useProviderLogin(provider, env.refreshIfOpen)

const diagnosticState = computed(() => diagnosticStateOf(props.provider))
const badge = computed(() => STATUS_BADGES[diagnosticState.value])
const isEnabled = computed(() => props.provider.enabled !== false)
const sourceLabel = computed(() => {
  const source = props.provider.executableSource
  if (!source) return null
  const key = SOURCE_LABEL_KEYS[source]
  return key ? t(key) : source
})
const canConnect = computed(() => diagnosticState.value !== 'not_installed' && login.flows.value.length > 0)

const testing = ref(false)
const testResult = ref<TestProviderResult | null>(null)
const logoutMessage = ref<string | null>(null)

// A falha fica registrada no store, que a mostra na página; o card só não pode quebrar.
async function checkStatus(): Promise<void> {
  await store.checkStatus(props.provider.id).catch(() => undefined)
}

async function runTest(): Promise<void> {
  testing.value = true
  testResult.value = null
  try {
    const model = props.provider.tiers.intermediate || props.provider.defaultModel || undefined
    testResult.value = await store.testConfig(props.provider, model)
  } catch (cause) {
    testResult.value = { ok: false, latencyMs: 0, reply: '', errorKind: 'other', errorMessage: String(cause) }
  } finally {
    testing.value = false
  }
}

async function onLoggedOut(message: string): Promise<void> {
  logoutMessage.value = message
  login.reset()
  await env.refreshIfOpen()
}
</script>

<template>
  <article
    :data-testid="`provider-card-${provider.id}`"
    class="flex flex-col gap-3 rounded-md border bg-surface p-4 transition-colors"
    :class="selected ? 'border-accent ring-1 ring-accent' : 'border-line'"
  >
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div class="flex min-w-0 grow basis-64 items-start gap-2.5">
        <span v-if="provider.badgeCode" class="grid size-8 shrink-0 place-items-center rounded-sm bg-surface-2 font-mono text-small font-bold text-ink">
          {{ provider.badgeCode }}
        </span>
        <div class="flex min-w-0 flex-1 flex-col gap-1">
          <div class="flex flex-wrap items-center gap-2">
            <span class="truncate text-control font-semibold text-ink">{{ provider.label }}</span>
            <span class="inline-flex h-5 items-center gap-1.5 rounded-sm px-2 text-small font-medium" :class="badge.classes">
              <span class="size-1.5 rounded-full" :class="badge.dot" aria-hidden="true" />
              {{ t(badge.labelKey) }}
            </span>
            <span v-if="provider.version" class="font-mono text-tiny text-muted">{{ provider.version }}</span>
            <span v-if="sourceLabel" class="text-tiny text-faint">· {{ sourceLabel }}</span>
          </div>
          <p v-if="!isEnabled" class="text-small text-warn-text">
            {{ t('providers.card.disabled') }}{{ provider.disabledReason ? `: ${provider.disabledReason}` : '' }}
          </p>
          <p v-else-if="diagnosticState === 'not_installed'" class="text-small text-muted">{{ provider.installHint ?? t('providers.card.cliNotFound') }}</p>
          <p v-else-if="provider.statusDetail" class="text-small" :class="diagnosticState === 'error' ? 'text-danger' : 'text-muted'">{{ provider.statusDetail }}</p>
        </div>
      </div>

      <div class="flex shrink-0 flex-wrap items-center gap-1.5">
        <UiButton
          v-if="selectable"
          :data-testid="`select-provider-${provider.id}`"
          :variant="selected ? 'primary' : 'quiet'"
          size="sm"
          :disabled="!isEnabled"
          @press="emit('select', provider.id)"
        >
          {{ selected ? t('providers.card.selected') : t('providers.card.useThis') }}
        </UiButton>
        <UiButton
          v-if="canConnect"
          :data-testid="`connect-provider-${provider.id}`"
          :variant="diagnosticState === 'installed_signed_out' ? 'primary' : 'quiet'"
          size="sm"
          :disabled="!isEnabled"
          @press="login.toggle"
        >
          {{ diagnosticState === 'connected' ? t('providers.card.reconnect') : t('providers.connect') }}
        </UiButton>
        <UiButton variant="quiet" size="sm" :disabled="!isEnabled || store.checkingStatus[provider.id]" @press="checkStatus">
          {{ store.checkingStatus[provider.id] ? t('providers.checking') : t('providers.card.check') }}
        </UiButton>
        <UiButton variant="quiet" size="sm" :disabled="!isEnabled || testing || !provider.installed" @press="runTest">
          {{ testing ? t('providers.testing') : t('settings.sections.agents.test') }}
        </UiButton>
        <UiButton variant="quiet" size="sm" :disabled="!isEnabled" @press="store.openSetup(provider.id)">{{ t('common.edit') }}</UiButton>
      </div>
    </div>

    <p v-if="testResult" class="text-small" :class="testResult.ok ? 'text-ok' : 'text-danger'">
      {{ testResult.ok ? t('providers.testOk', { ms: testResult.latencyMs }) : testResult.errorMessage ?? t('providers.testFailed') }}
    </p>
    <p v-if="logoutMessage" class="text-small text-ok">{{ logoutMessage }}</p>

    <ProviderConnectPanel v-if="login.expanded.value" :provider-id="provider.id" :login="login" />

    <template v-if="showSettingsControls">
      <ProviderSettingsBar
        :provider="provider"
        :enabled="isEnabled"
        :connected="diagnosticState === 'connected'"
        :env-expanded="env.expanded.value"
        @toggle-env="env.toggle"
        @logged-out="onLoggedOut"
      />
      <ProviderEnvSection v-if="env.expanded.value" :provider="provider" :env="env" />
    </template>
  </article>
</template>

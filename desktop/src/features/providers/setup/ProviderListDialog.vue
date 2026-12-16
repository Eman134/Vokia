<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import UiCreateButton from '../../../ui/UiCreateButton.vue'
import UiDeleteButton from '../../../ui/UiDeleteButton.vue'
import UiEditButton from '../../../ui/UiEditButton.vue'
import UiNotice from '../../../ui/UiNotice.vue'
import UiSkeleton from '../../../ui/UiSkeleton.vue'
import type { ProviderWithStatus, TestProviderResult } from '../providersApi'
import { useProviders } from '../useProviders'
import { effectiveTransport, testModelOf, transportLabel } from './providerConfigDraft'
import SetupDialogShell from './SetupDialogShell.vue'
import TestResultLine from './TestResultLine.vue'

const BADGE_CLASSES = 'inline-flex h-5 items-center rounded-sm px-2 text-small font-medium'
const SKELETON_ROWS = 4

const emit = defineEmits<{ close: []; add: []; edit: [provider: ProviderWithStatus]; remove: [provider: ProviderWithStatus] }>()

const { t } = useI18n()
const providers = useProviders()
const error = ref<string | null>(null)
const results = ref<Record<string, TestProviderResult>>({})
const testingId = ref<string | null>(null)

async function test(provider: ProviderWithStatus): Promise<void> {
  testingId.value = provider.id
  error.value = null
  try {
    results.value = { ...results.value, [provider.id]: await providers.testConfig(provider, testModelOf(provider)) }
  } catch (cause) {
    error.value = String(cause)
  } finally {
    testingId.value = null
  }
}
</script>

<template>
  <SetupDialogShell :title="t('providers.setup.title')" size-classes="max-h-[88vh] w-145 overflow-y-auto" layer-class="z-50" testid="provider-setup-dialog" @close="emit('close')">
    <template #subtitle><p class="text-caption text-muted">{{ t('providers.setup.subtitle') }}</p></template>
    <template #actions>
      <UiCreateButton data-testid="setup-new-provider" @press="emit('add')">{{ t('providers.setup.newProvider') }}</UiCreateButton>
      <UiCloseButton @press="emit('close')" />
    </template>

    <UiNotice v-if="error || providers.error" :text="(error ?? providers.error)!" @close="error = null" />
    <UiSkeleton v-if="providers.loading" type="list-item-avatar" :count="SKELETON_ROWS" class="py-2" />
    <ul v-else class="flex flex-col divide-y divide-line rounded-md border border-line bg-surface">
      <li v-for="provider in providers.providers" :key="provider.id" class="flex flex-col gap-2 px-4 py-3" :data-provider-id="provider.id">
        <div class="flex items-center justify-between gap-3">
          <div class="flex min-w-0 items-center gap-2.5">
            <span class="size-2 shrink-0 rounded-full" :class="provider.installed ? 'bg-ok' : 'bg-faint'" aria-hidden="true" />
            <div class="min-w-0">
              <div class="flex items-center gap-2">
                <span class="truncate text-control font-semibold text-ink">{{ provider.label }}</span>
                <span :class="[BADGE_CLASSES, provider.installed ? 'bg-ok-soft text-ok' : 'bg-surface-2 text-muted']">
                  {{ provider.installed ? t('providers.setup.installed') : t('providers.status.missing') }}
                </span>
                <span data-testid="provider-tool-transport" :class="[BADGE_CLASSES, 'bg-surface-2 text-muted']">{{ transportLabel(effectiveTransport(provider)) }}</span>
              </div>
              <p class="truncate text-small text-muted">
                <code class="font-mono">{{ provider.defaultCommand }}</code>
                · {{ provider.tiers.intermediate || provider.defaultModel }}
              </p>
            </div>
          </div>
          <div class="flex shrink-0 items-center gap-1.5">
            <UiButton variant="quiet" size="sm" :disabled="testingId === provider.id" @press="test(provider)">
              {{ testingId === provider.id ? t('providers.testing') : t('settings.sections.agents.test') }}
            </UiButton>
            <UiEditButton @press="emit('edit', provider)" />
            <UiDeleteButton v-if="!provider.builtinSeed" :label="t('providers.remove')" @press="emit('remove', provider)" />
          </div>
        </div>
        <TestResultLine v-if="results[provider.id]" :result="results[provider.id]" />
      </li>
    </ul>
  </SetupDialogShell>
</template>

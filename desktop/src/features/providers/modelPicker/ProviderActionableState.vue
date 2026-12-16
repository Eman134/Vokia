<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import type { ProviderRailItem } from '../providerModelCatalog'

const props = defineProps<{ rail: ProviderRailItem; rechecking: boolean }>()
const emit = defineEmits<{ setup: [providerId: string]; recheck: [] }>()

const { t } = useI18n()
const missing = computed(() => props.rail.status === 'missing')
const hint = computed(() => props.rail.statusDetail ?? (missing.value ? t('providers.picker.missingCliHint') : t('providers.picker.signedOutHint')))
const command = computed(() => (missing.value ? props.rail.installHint : props.rail.connectHint))
</script>

<template>
  <div data-testid="provider-actionable-state" class="flex flex-1 flex-col items-center justify-center gap-4 px-6 py-8 text-center">
    <span class="inline-flex size-11 items-center justify-center rounded-md border border-line bg-surface-2 font-mono text-lead font-bold text-ink" aria-hidden="true">
      {{ rail.badgeCode }}
    </span>
    <div class="flex max-w-sm flex-col gap-1">
      <h3 class="text-control font-semibold text-ink">{{ rail.label }} · {{ rail.statusLabel }}</h3>
      <p class="text-caption text-muted">{{ hint }}</p>
    </div>
    <code v-if="command" class="max-w-full rounded-md border border-line bg-surface-2 px-3 py-1.5 font-mono text-small text-ink">{{ command }}</code>
    <div class="flex flex-wrap items-center justify-center gap-2">
      <UiButton
        :data-testid="missing ? 'provider-action-install' : 'provider-action-connect'"
        variant="primary"
        size="sm"
        @press="emit('setup', rail.id)"
      >
        {{ missing ? t('providers.picker.installCli') : t('providers.connect') }}
      </UiButton>
      <UiButton data-testid="provider-action-recheck" variant="quiet" size="sm" :disabled="rechecking" @press="emit('recheck')">
        {{ rechecking ? t('providers.checking') : t('providers.picker.recheck') }}
      </UiButton>
    </div>
  </div>
</template>

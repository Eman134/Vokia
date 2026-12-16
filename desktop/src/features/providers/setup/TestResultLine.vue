<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { TestProviderResult } from '../providersApi'
import { testErrorText } from './providerConfigDraft'

defineProps<{ result: TestProviderResult; okKey?: string }>()

const { t } = useI18n()
</script>

<template>
  <p class="text-small" :class="result.ok ? 'text-ok' : 'text-danger'" data-testid="provider-test-result">
    {{ result.ok ? t(okKey ?? 'providers.setup.connectionOk', { ms: result.latencyMs }) : testErrorText(result) }}
  </p>
</template>

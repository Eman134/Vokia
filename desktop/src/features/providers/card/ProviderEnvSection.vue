<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiDeleteButton from '../../../ui/UiDeleteButton.vue'
import UiSkeleton from '../../../ui/UiSkeleton.vue'
import type { ProviderWithStatus } from '../providersApi'
import type { ProviderEnv } from './useProviderEnv'

const LOADING_ROWS = 2

const props = defineProps<{ provider: ProviderWithStatus; env: ProviderEnv }>()
const { t } = useI18n()
const env = props.env
</script>

<template>
  <div :data-testid="`env-section-${provider.id}`" class="flex flex-col gap-3 rounded-md border border-line bg-surface-2 p-3">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <span class="text-small font-semibold text-ink">{{ t('providers.card.envTitle') }}</span>
      <div v-if="(provider.envPresets?.length ?? 0) > 0" class="flex flex-wrap gap-1">
        <button
          v-for="preset in provider.envPresets"
          :key="preset.key"
          type="button"
          :class="['cursor-pointer rounded-sm border border-line bg-surface px-2 py-0.5 font-mono text-tiny text-ink hover:bg-hover', INK_FOCUS_CLASSES]"
          @click="env.applyPreset(preset.key, preset.sensitive)"
        >
          + {{ preset.key }}
        </button>
      </div>
    </div>

    <UiSkeleton v-if="env.loading.value" type="list-item" :count="LOADING_ROWS" />
    <ul v-else-if="env.vars.value.length > 0" class="flex flex-col divide-y divide-line rounded-sm border border-line bg-surface">
      <li v-for="item in env.vars.value" :key="item.key" class="flex items-center justify-between gap-2 px-2.5 py-1.5 text-small">
        <div class="flex min-w-0 items-center gap-2">
          <code class="font-mono font-semibold text-ink">{{ item.key }}</code>
          <span v-if="item.sensitive" class="rounded-sm bg-ok-soft px-1.5 py-0.5 text-tiny text-ok">
            {{ item.stored ? t('providers.card.savedInVault') : item.status }}
          </span>
          <span v-else class="truncate font-mono text-muted">{{ item.value }}</span>
        </div>
        <UiDeleteButton
          :label="t('providers.remove')"
          :confirm-title="t('providers.card.removeEnvTitle')"
          :confirm-message="t('providers.card.removeEnvMessage', { key: item.key })"
          :confirm-label="t('providers.remove')"
          @press="env.remove(item.key)"
        />
      </li>
    </ul>
    <p v-else class="text-small text-muted">{{ t('providers.card.noEnvVars') }}</p>

    <div class="flex flex-wrap items-center gap-2">
      <input
        v-model="env.key.value"
        type="text"
        :placeholder="t('providers.card.envNamePlaceholder')"
        :class="['h-8 w-44 rounded-md border border-line bg-surface px-2 font-mono text-small text-ink', INK_FOCUS_CLASSES]"
      />
      <input
        v-model="env.value.value"
        :type="env.sensitive.value ? 'password' : 'text'"
        autocomplete="off"
        :placeholder="t('providers.card.envValuePlaceholder')"
        :class="['h-8 min-w-40 flex-1 rounded-md border border-line bg-surface px-2 text-small text-ink', INK_FOCUS_CLASSES]"
      />
      <label class="flex cursor-pointer items-center gap-1.5 text-small text-ink">
        <input v-model="env.sensitive.value" type="checkbox" class="cursor-pointer" />
        {{ t('providers.card.sensitive') }}
      </label>
      <UiButton variant="primary" size="sm" :disabled="env.saving.value || !env.key.value.trim() || !env.value.value.trim()" @press="env.save">
        {{ env.saving.value ? t('common.saving') : t('common.save') }}
      </UiButton>
    </div>
    <p v-if="env.error.value" class="text-small text-danger">{{ env.error.value }}</p>
  </div>
</template>

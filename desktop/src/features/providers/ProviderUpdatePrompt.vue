<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import { useUpdater } from '../updater/useUpdater'
import { useProviders } from './useProviders'

const { t } = useI18n()
const providers = useProviders()
const appUpdater = useUpdater()

const anyInstalling = computed(() =>
  Object.values(providers.installingUpdates).some(Boolean),
)

const appToastVisible = computed(
  () => appUpdater.status !== 'idle' && appUpdater.presentation === 'toast',
)
</script>

<template>
  <div
    v-if="providers.showUpdatePopup"
    role="status"
    aria-live="polite"
    data-testid="provider-update-popup"
    :class="[
      'fixed right-4 z-50 flex w-88 max-w-[calc(100vw-2rem)] flex-col gap-2.5 rounded-md border border-line bg-surface p-3.5 shadow-paper',
      appToastVisible ? 'bottom-36' : 'bottom-4',
    ]"
  >
    <div class="flex items-start justify-between gap-2">
      <div class="min-w-0">
        <p class="text-caption font-semibold text-ink">
          {{ t('providers.updates.popupTitle') }}
        </p>
        <p class="mt-0.5 text-tiny text-muted">
          {{ t('providers.updates.popupSubtitle', { count: providers.availableUpdates.length }) }}
        </p>
      </div>
      <UiCloseButton
        v-if="!anyInstalling"
        data-testid="provider-update-dismiss-x"
        @press="providers.dismissUpdatePopup()"
      />
    </div>

    <ul class="flex max-h-56 flex-col gap-1.5 overflow-y-auto">
      <li
        v-for="item in providers.availableUpdates"
        :key="item.id"
        data-testid="provider-update-item"
        class="flex flex-col gap-1 rounded-sm border border-line bg-paper px-2.5 py-2"
      >
        <div class="flex items-center justify-between gap-2">
          <div class="min-w-0">
            <p class="truncate text-caption font-medium text-ink">
              {{ item.label }}
            </p>
            <p class="font-mono text-tiny text-muted">
              {{ item.currentVersion ?? '—' }} → <span class="font-semibold text-accent">{{ item.latestVersion }}</span>
            </p>
          </div>
          <UiButton
            v-if="!providers.updateErrors[item.id]"
            variant="primary"
            size="sm"
            :disabled="Boolean(providers.installingUpdates[item.id])"
            data-testid="provider-update-install-btn"
            @press="void providers.installUpdate(item.id)"
          >
            {{
              providers.installingUpdates[item.id]
                ? t('providers.updates.installing')
                : t('providers.updates.install')
            }}
          </UiButton>
        </div>

        <p
          v-if="providers.updateErrors[item.id]"
          class="text-tiny text-danger"
        >
          {{ providers.updateErrors[item.id] }}
        </p>
      </li>
    </ul>

    <div class="flex items-center justify-end gap-1.5">
      <UiButton
        variant="quiet"
        size="sm"
        :disabled="anyInstalling"
        data-testid="provider-update-dismiss"
        @press="providers.dismissUpdatePopup()"
      >
        {{ t('providers.updates.dismiss') }}
      </UiButton>
      <UiButton
        v-if="providers.availableUpdates.length > 1"
        variant="primary"
        size="sm"
        :disabled="anyInstalling"
        data-testid="provider-update-install-all"
        @press="void providers.installAllUpdates()"
      >
        {{
          anyInstalling
            ? t('providers.updates.installing')
            : t('providers.updates.installAll')
        }}
      </UiButton>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, toRef } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import ProviderConnectPanel from '../../providers/card/ProviderConnectPanel.vue'
import { diagnosticStateOf, STATUS_BADGES } from '../../providers/card/providerCardStatus'
import { useProviderLogin } from '../../providers/card/useProviderLogin'
import ProviderIcon from '../../providers/ProviderIcon.vue'
import type { ProviderWithStatus } from '../../providers/providersApi'

const ICON_SIZE = 18
const RADIO_GROUP_NAME = 'onboarding-primary-provider'
const CHOICE_CLASSES =
  'relative flex min-h-11 min-w-0 flex-1 items-center gap-2.5 rounded-md px-3 py-2 has-focus-visible:outline-2 has-focus-visible:outline-solid has-focus-visible:outline-ink'
const RADIO_CLASSES = 'grid size-4 shrink-0 place-items-center rounded-full border-[1.5px] transition-colors'

const props = defineProps<{ provider: ProviderWithStatus; selected: boolean }>()
const emit = defineEmits<{ select: [id: string] }>()

const { t } = useI18n()
const login = useProviderLogin(toRef(props, 'provider'), async () => emit('select', props.provider.id))

const diagnosticState = computed(() => diagnosticStateOf(props.provider))
const badge = computed(() => STATUS_BADGES[diagnosticState.value])
const isEnabled = computed(() => props.provider.enabled !== false)
const selectable = computed(() => isEnabled.value && diagnosticState.value !== 'not_installed')
const needsLogin = computed(
  () => selectable.value && diagnosticState.value !== 'connected' && login.flows.value.length > 0,
)
const hint = computed(() => {
  if (!isEnabled.value) return props.provider.disabledReason ?? t('providers.card.disabled')
  if (diagnosticState.value === 'not_installed') return props.provider.installHint ?? t('providers.card.cliNotFound')
  return diagnosticState.value === 'error' ? props.provider.statusDetail : null
})
</script>

<template>
  <li :data-testid="`provider-card-${provider.id}`" class="flex flex-col">
    <div class="flex items-center gap-2" :class="needsLogin ? 'pr-2' : ''">
      <label
        :data-testid="`select-provider-${provider.id}`"
        :class="[CHOICE_CLASSES, selectable ? 'cursor-pointer hover:bg-hover' : 'cursor-not-allowed']"
      >
        <input
          type="radio"
          class="sr-only"
          :name="RADIO_GROUP_NAME"
          :value="provider.id"
          :checked="selected"
          :disabled="!selectable"
          @change="emit('select', provider.id)"
        />
        <span :class="[RADIO_CLASSES, selected ? 'border-ink-pen' : 'border-faint']" aria-hidden="true">
          <span v-if="selected" class="size-2 rounded-full bg-ink-pen" />
        </span>
        <ProviderIcon :provider-id="provider.id" :label="provider.label" :size="ICON_SIZE" class="shrink-0" />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate text-control font-medium" :class="selectable ? 'text-ink' : 'text-muted'">{{ provider.label }}</span>
          <span v-if="hint" class="truncate text-small text-muted" :title="hint">{{ hint }}</span>
        </span>
        <span class="flex shrink-0 items-center gap-1.5 text-small text-muted">
          <span class="size-1.5 rounded-full" :class="badge.dot" aria-hidden="true" />
          {{ t(badge.labelKey) }}
        </span>
      </label>
      <UiButton v-if="needsLogin" size="sm" variant="primary" :data-testid="`connect-provider-${provider.id}`" @press="login.toggle">
        {{ t('providers.connect') }}
      </UiButton>
    </div>
    <div v-if="login.expanded.value" class="px-3 pb-3">
      <ProviderConnectPanel :provider-id="provider.id" :login="login" />
    </div>
  </li>
</template>

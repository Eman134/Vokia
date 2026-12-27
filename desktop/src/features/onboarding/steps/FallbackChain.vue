<script setup lang="ts">
import { computed } from 'vue'
import { X } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { ICON_BUTTON_CLASSES, INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiAnnotation from '../../../ui/UiAnnotation.vue'
import UiEditButton from '../../../ui/UiEditButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiSketchBox from '../../../ui/UiSketchBox.vue'
import ProviderIcon from '../../providers/ProviderIcon.vue'
import { useProviders } from '../../providers/useProviders'
import { useOnboardingLlm } from '../useOnboardingLlm'

interface ChainLink {
  id: string
  label: string
  model: string
  tag: string
  removable: boolean
}

const LINK_ICON_SIZE = 18
const OPTION_ICON_SIZE = 14
const REMOVE_ICON_SIZE = 13
const TAG_CLASSES = 'absolute -top-3 right-2 z-10 bg-bg px-1.5 font-hand text-annotation leading-none'
const OPTION_CLASSES = `inline-flex min-h-7 max-w-full cursor-pointer items-center gap-1.5 rounded-full border border-line px-2.5 py-1 text-label font-medium text-muted hover:border-faint hover:text-ink ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const providersStore = useProviders()
const onboardingLlm = useOnboardingLlm()

const links = computed<ChainLink[]>(() =>
  [onboardingLlm.defaultCli, ...onboardingLlm.fallbackClis].map((id, index) => {
    const provider = providersStore.providers.find((candidate) => candidate.id === id)
    const isPrimary = index === 0
    return {
      id,
      label: provider?.label ?? id,
      model: isPrimary ? onboardingLlm.tierModels.intermediate : provider?.tiers.intermediate || provider?.defaultModel || '',
      tag: isPrimary ? t('onboarding.providers.chainPrimary') : t('onboarding.providers.chainFallback', { position: index }),
      removable: !isPrimary,
    }
  }),
)
const options = computed(() =>
  providersStore.providers.filter(
    (provider) => provider.enabled !== false && provider.installed && !links.value.some(({ id }) => id === provider.id),
  ),
)
const visible = computed(
  () => onboardingLlm.initialized && onboardingLlm.defaultCli !== '' && (links.value.length > 1 || options.value.length > 0),
)
</script>

<template>
  <Transition enter-active-class="chain-enter" appear>
    <section
      v-if="visible"
      data-testid="onboarding-fallback-chain"
      :aria-label="t('onboarding.providers.chainTitle')"
      class="max-h-full w-64 overflow-y-auto px-1 pt-4 pb-1"
    >
      <TransitionGroup tag="ol" enter-active-class="chain-enter" class="flex flex-col">
        <li v-for="(link, index) in links" :key="link.id" :data-chain-provider="link.id" class="flex flex-col">
          <UiAnnotation v-if="index > 0" :text="t('onboarding.providers.chainIfFails')" direction="down" class="mb-3 self-center pt-1" />
          <div class="relative">
            <span :class="[TAG_CLASSES, index === 0 ? 'text-ink-pen' : 'text-muted']">{{ link.tag }}</span>
            <UiSketchBox :tone="index === 0 ? 'pen' : 'graphite'" :seed="index + 1">
              <div class="flex min-h-13 items-center gap-2 py-2 pr-1.5 pl-3">
                <ProviderIcon :provider-id="link.id" :label="link.label" :size="LINK_ICON_SIZE" class="shrink-0" />
                <span class="flex min-w-0 flex-1 flex-col">
                  <span class="truncate text-control font-medium text-ink">{{ link.label }}</span>
                  <span v-if="link.model" class="truncate font-mono text-small text-muted" :title="link.model">{{ link.model }}</span>
                </span>
                <UiEditButton
                  v-if="link.removable"
                  :data-testid="`onboarding-edit-fallback-${link.id}`"
                  :label="t('onboarding.providers.editProvider', { provider: link.label })"
                  @press="providersStore.openSetup(link.id)"
                />
                <button
                  v-if="link.removable"
                  type="button"
                  :class="ICON_BUTTON_CLASSES"
                  :data-testid="`onboarding-remove-fallback-${link.id}`"
                  :aria-label="t('onboarding.providers.removeFallback', { provider: link.label })"
                  :title="t('onboarding.providers.removeFallback', { provider: link.label })"
                  @click="onboardingLlm.removeFallback(link.id)"
                >
                  <UiIcon :icon="X" :size="REMOVE_ICON_SIZE" />
                </button>
              </div>
            </UiSketchBox>
          </div>
        </li>
      </TransitionGroup>

      <div v-if="options.length > 0" class="flex flex-col">
        <UiAnnotation :text="t('onboarding.providers.chainIfFails')" direction="down" class="mb-1 self-center pt-1" />
        <div
          role="group"
          :aria-label="t('onboarding.providers.addFallback')"
          class="flex flex-col gap-2 rounded-md border border-dashed border-line p-3"
        >
          <span class="text-small text-muted">{{ t('onboarding.providers.addFallback') }}</span>
          <div class="flex flex-wrap gap-1.5">
            <button
              v-for="provider in options"
              :key="provider.id"
              type="button"
              :class="OPTION_CLASSES"
              :data-testid="`onboarding-add-fallback-${provider.id}`"
              @click="onboardingLlm.addFallback(provider.id)"
            >
              <ProviderIcon :provider-id="provider.id" :label="provider.label" :size="OPTION_ICON_SIZE" class="shrink-0" />
              <span class="truncate">{{ provider.label }}</span>
            </button>
          </div>
        </div>
      </div>
    </section>
  </Transition>
</template>

<style scoped>
.chain-enter {
  animation: chain-enter 220ms ease-out both;
}

@keyframes chain-enter {
  from {
    opacity: 0;
    transform: translateY(-8px);
  }
}

@media (prefers-reduced-motion: reduce) {
  .chain-enter {
    animation: none;
  }
}
</style>

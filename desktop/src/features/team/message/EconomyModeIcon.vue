<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { useEconomy } from '../../usage/useEconomy'
import { ECONOMY_ICON_PATH } from '../../usage/economyIcon'

const props = defineProps<{
  active?: boolean
  live?: boolean
}>()

const { t } = useI18n()
const economy = useEconomy()
const visible = computed(() => (props.live ? economy.economic : Boolean(props.active)))
const label = computed(() => t('economy.messageIconLabel'))
</script>

<template>
  <UiTooltip v-if="visible" :text="label" class="inline-flex items-center">
    <span
      role="img"
      :aria-label="label"
      data-testid="economy-mode-icon"
      class="inline-flex shrink-0 items-center text-ok"
    >
      <UiIcon :path="ECONOMY_ICON_PATH" :size="14" class="shrink-0" />
    </span>
  </UiTooltip>
</template>

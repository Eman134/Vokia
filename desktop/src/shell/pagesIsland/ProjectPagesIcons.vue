<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiIcon from '../../ui/UiIcon.vue'
import { useNavigation } from '../useNavigation'
import PingDot from './PingDot.vue'
import { ACTIVE_CLASSES, IDLE_CLASSES, SLIM_BUTTON_CLASSES } from './pagesClasses'
import { usePagePings } from './usePagePings'
import { useProjectPages } from './useProjectPages'

const DISABLED_CLASSES = 'disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent disabled:hover:text-muted'

const { t } = useI18n()
const navigation = useNavigation()
const pages = useProjectPages()
const pings = usePagePings()

// Sem projeto não há o que abrir: só o seletor, ao lado, fica ativo.
const hint = (label: string) => (pages.project ? label : `${label} · ${t('pages.chooseProject')}`)
</script>

<template>
  <button
    v-for="item in pages.pages"
    :key="item.page"
    type="button"
    :data-testid="`project-page-${item.page}`"
    :disabled="!pages.project"
    :class="['relative', SLIM_BUTTON_CLASSES, navigation.page === item.page ? ACTIVE_CLASSES : IDLE_CLASSES, DISABLED_CLASSES]"
    :aria-pressed="navigation.page === item.page"
    :aria-label="item.label"
    :title="hint(item.label)"
    @click="pages.open(item.page)"
  >
    <UiIcon :icon="item.icon" :size="16" />
    <PingDot v-if="pings.has(pages.project?.id, item.page)" />
  </button>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Clock, Plus, User, Users } from 'lucide-vue-next'
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import ProviderIcon from '../../providers/ProviderIcon.vue'

const props = defineProps<{
  active: string
  providers: readonly { id: string; label: string }[]
  compact: boolean
}>()

const emit = defineEmits<{
  switch: [id: string]
  addProvider: []
}>()

const ITEM_CLASSES = 'relative flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-sm transition-colors hover:bg-hover'
const MARK_CLASSES = 'left-1! w-6!'

const { t } = useI18n()
const dividerClasses = computed(() => (props.compact ? 'mx-1 h-6 w-px shrink-0 bg-line' : 'my-1 h-px w-6 bg-line'))
</script>

<template>
  <aside
    :class="[
      'flex shrink-0 justify-between border-line bg-surface-2/40',
      compact ? 'w-full items-start border-b px-2 py-1' : 'w-11 flex-col items-center border-r py-2',
    ]"
  >
    <div :class="['flex items-center gap-1', compact ? 'min-w-0 flex-wrap' : 'w-full flex-col']">
      <button
        type="button"
        :title="t('workHub.target.recent')"
        :class="[ITEM_CLASSES, active === 'all' ? 'text-ink-pen' : 'text-muted']"
        @click="emit('switch', 'all')"
      >
        <Clock class="size-4" />
        <UiSelectionMark v-if="active === 'all'" :class="MARK_CLASSES" />
      </button>

      <div :class="dividerClasses" />

      <button
        type="button"
        :title="t('workHub.target.flows')"
        :class="[ITEM_CLASSES, active === 'teams' ? 'text-ink-pen' : 'text-muted']"
        @click="emit('switch', 'teams')"
      >
        <Users class="size-4" />
        <UiSelectionMark v-if="active === 'teams'" :class="MARK_CLASSES" />
      </button>
      <button
        type="button"
        :title="t('workHub.target.agents')"
        :class="[ITEM_CLASSES, active === 'agents' ? 'text-ink-pen' : 'text-muted']"
        @click="emit('switch', 'agents')"
      >
        <User class="size-4" />
        <UiSelectionMark v-if="active === 'agents'" :class="MARK_CLASSES" />
      </button>

      <div :class="dividerClasses" />

      <button
        v-for="provider in providers"
        :key="provider.id"
        type="button"
        :title="provider.label"
        :class="[ITEM_CLASSES, active === provider.id ? 'text-ink-pen' : 'opacity-75 hover:opacity-100']"
        @click="emit('switch', provider.id)"
      >
        <ProviderIcon :provider-id="provider.id" :label="provider.label" :size="17" />
        <UiSelectionMark v-if="active === provider.id" :class="MARK_CLASSES" />
      </button>
    </div>

    <button
      type="button"
      :title="t('workHub.target.addProvider')"
      :class="[ITEM_CLASSES, 'text-muted hover:text-ink']"
      @click="emit('addProvider')"
    >
      <Plus class="size-4" />
    </button>
  </aside>
</template>

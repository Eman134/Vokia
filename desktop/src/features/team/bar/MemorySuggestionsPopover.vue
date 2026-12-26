<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { useLearningSuggestions } from '../../memory/useLearningSuggestions'
import UiButton from '../../../ui/UiButton.vue'
import { useAnchoredPopover } from '../../../ui/useAnchoredPopover'

const props = defineProps<{ anchor?: HTMLElement | null }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const learning = useLearningSuggestions()
const navigation = useNavigation()
const popover = ref<HTMLElement>()
const anchored = useAnchoredPopover({
  anchor: () => props.anchor,
  panel: popover,
  active: () => true,
  placement: () => 'up',
  align: () => 'right',
  gap: 8,
  estimatedWidth: 352,
})

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && !event.defaultPrevented) {
    emit('close')
  }
}

function openMemoryPage(): void {
  navigation.goTo('memoria')
  emit('close')
}

watch(
  () => learning.pendingCount,
  (count) => {
    if (count === 0) emit('close')
  },
  { immediate: true },
)

onMounted(() => window.addEventListener('keydown', onKeydown))
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <Teleport to="body">
    <div ref="popover" class="fixed z-50" :style="anchored.style.value">
    <div
      class="w-88 max-w-[calc(100vw-2rem)] rounded-md border border-line bg-surface p-2 shadow-paper"
      role="dialog"
      :aria-label="t('team.memorySuggestions.title')"
      data-testid="memory-suggestions-popover"
    >
      <div class="flex items-center justify-between px-1.5 pb-1.5">
        <p class="text-caption font-semibold text-ink">
          {{ t('team.memorySuggestions.heading', { count: learning.pendingCount }) }}
        </p>
        <UiButton variant="quiet" size="sm" @press="openMemoryPage">
          {{ t('team.memorySuggestions.openMemory') }}
        </UiButton>
      </div>

      <ul class="flex max-h-72 flex-col gap-1.5 overflow-y-auto pr-0.5">
        <li
          v-for="item in learning.pendingSuggestions"
          :key="item.id"
          class="rounded-md border border-line bg-surface-2 px-2.5 py-2"
        >
          <div class="flex items-center gap-1.5">
            <span class="shrink-0 rounded-sm border border-line bg-surface px-1.5 py-0.5 text-tiny font-medium text-muted">
              {{ item.kind === 'skill' ? t('team.memorySuggestions.kindSkill') : t('team.memorySuggestions.kindMemory') }}
            </span>
            <span class="min-w-0 flex-1 truncate text-caption font-semibold text-ink">
              {{ item.title }}
            </span>
          </div>
          <p class="mt-1 line-clamp-3 whitespace-pre-wrap text-label text-muted">
            {{ item.content }}
          </p>
          <p v-if="item.rationale" class="mt-1 line-clamp-2 text-meta text-muted">
            {{ item.rationale }}
          </p>
          <div class="mt-2 flex items-center gap-1.5">
            <UiButton
              variant="primary"
              size="sm"
              :disabled="learning.busyIds.has(item.id)"
              @press="learning.apply(item.id)"
            >
              {{ t('team.memorySuggestions.apply') }}
            </UiButton>
            <UiButton
              variant="quiet"
              size="sm"
              :disabled="learning.busyIds.has(item.id)"
              @press="learning.dismiss(item.id)"
            >
              {{ t('team.memorySuggestions.dismiss') }}
            </UiButton>
          </div>
        </li>
      </ul>
    </div>
  </div>
  </Teleport>
</template>

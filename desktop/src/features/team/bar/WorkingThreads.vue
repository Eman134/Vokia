<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useGlobalWork } from '../../workHub/now/useGlobalWork'

const ROTATION_MS = 3000

const { t } = useI18n()
const work = useGlobalWork()
const titles = computed(() => work.activePlaces.titles)
const turn = ref(0)
const current = computed(() => turn.value % Math.max(1, titles.value.length))
const currentTitle = computed(() => titles.value[current.value] ?? '')
let timer: ReturnType<typeof setInterval> | undefined

watch(
  () => titles.value.length > 1,
  (rotates) => {
    clearInterval(timer)
    if (rotates) timer = setInterval(() => turn.value++, ROTATION_MS)
  },
  { immediate: true },
)
onBeforeUnmount(() => clearInterval(timer))
</script>

<template>
  <span class="flex min-w-0 items-center gap-1 text-label font-medium" data-testid="working-threads">
    <span class="shrink-0 text-muted">{{ work.activePlaces.waiting ? t('team.statusRing.waitingOn') : t('team.statusRing.workingOn') }}</span>
    <Transition
      mode="out-in"
      enter-active-class="transition-opacity duration-200 motion-reduce:transition-none"
      leave-active-class="transition-opacity duration-150 motion-reduce:transition-none"
      enter-from-class="opacity-0"
      leave-to-class="opacity-0"
    >
      <span
        v-if="currentTitle"
        :key="currentTitle"
        class="min-w-0 max-w-56 truncate text-ink"
        aria-hidden="false"
      >{{ currentTitle }}</span>
    </Transition>
  </span>
</template>

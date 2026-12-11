<script lang="ts">
export const PAGE_TITLE_CLASSES =
  'text-balance text-[clamp(1rem,1.4vw,1.25rem)] font-semibold tracking-tight leading-tight text-ink'
</script>

<script setup lang="ts">
import { computed, useSlots } from 'vue'
import { useNavigation } from '../shell/useNavigation'
import { useShellLayout } from '../shell/useShellLayout'
import UiHandLine from './UiHandLine.vue'

const props = defineProps<{
  title: string
  subtitle?: string
}>()

const slots = useSlots()
const navigation = useNavigation()
const shellLayout = useShellLayout()

const showTitle = computed(() => navigation.page === 'onboarding' || !shellLayout.showPageTitle)
const hasContent = computed(() => showTitle.value || Boolean(props.subtitle) || Boolean(slots.actions))

const HEADER_CLASSES = 'flex min-h-7 flex-wrap items-center gap-x-3 gap-y-1.5'
const TITLE_CLASSES = PAGE_TITLE_CLASSES
const SUBTITLE_CLASSES = 'max-w-[64ch] text-pretty text-caption text-muted'
const ACTIONS_CLASSES = 'ml-auto flex flex-wrap items-center gap-2'
</script>

<template>
  <header v-if="hasContent" :class="HEADER_CLASSES">
    <div v-if="showTitle || subtitle" class="min-w-0">
      <div v-if="showTitle" class="w-fit max-w-full">
        <h1 :class="TITLE_CLASSES">{{ title }}</h1>
        <UiHandLine class="h-1 w-full text-graphite" />
      </div>
      <p v-if="subtitle" :class="[SUBTITLE_CLASSES, showTitle && 'mt-0.5']">{{ subtitle }}</p>
    </div>
    <div v-if="$slots.actions" :class="ACTIONS_CLASSES">
      <slot name="actions" />
    </div>
  </header>
</template>

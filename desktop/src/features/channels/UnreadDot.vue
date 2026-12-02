<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { UnreadState } from './unread'

const DOT_CLASSES = 'size-1.5 shrink-0 rounded-full'

const props = defineProps<{ state: UnreadState }>()
const { t } = useI18n()

const label = computed(() => (props.state === 'decision' ? t('decisions.pendingTitle') : t('channels.unreadMessages')))
</script>

<template>
  <span
    v-if="state !== 'read'"
    role="img"
    :class="[DOT_CLASSES, state === 'decision' ? 'bg-danger' : 'bg-accent']"
    :aria-label="label"
    :title="label"
  />
</template>

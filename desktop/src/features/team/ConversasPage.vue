<script setup lang="ts">
import { computed } from 'vue'
import { useShellLayout } from '../../shell/useShellLayout'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import AgentList from './AgentList.vue'
import Conversation from './Conversation.vue'

const BASE_PAGE_CLASSES = 'flex min-w-0 flex-1 flex-col gap-1 overflow-hidden px-2 pt-1 sm:px-3 md:px-4 md:pt-1.5'
const PANELS_CLASSES = `flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto ${HIDDEN_SCROLLBAR_CLASSES} md:flex-row md:gap-2.5 md:overflow-hidden`

const shellLayout = useShellLayout()
const pageClasses = computed(() => [
  BASE_PAGE_CLASSES,
  shellLayout.showActionBar ? 'pb-12 md:pb-14' : 'pb-2',
])
</script>

<template>
  <main :class="pageClasses">
    <div :class="PANELS_CLASSES">
      <AgentList v-if="shellLayout.showConversationSidebar" />
      <Conversation />
    </div>
  </main>
</template>

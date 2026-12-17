<script setup lang="ts">
import { computed } from 'vue'
import { useShellLayout } from '../../shell/useShellLayout'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import AgentList from './AgentList.vue'
import Conversation from './Conversation.vue'

const BASE_PAGE_CLASSES = 'flex min-w-0 flex-1 flex-col gap-1 overflow-hidden px-2 pt-1 @lg/page:px-3 @2xl/page:px-4 @2xl/page:pt-1.5'
const PANELS_CLASSES = `flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto ${HIDDEN_SCROLLBAR_CLASSES} @2xl/page:flex-row @2xl/page:gap-2.5 @2xl/page:overflow-hidden`

const shellLayout = useShellLayout()
const pageClasses = computed(() => [
  BASE_PAGE_CLASSES,
  shellLayout.showActionBar ? 'pb-18 @2xl/page:pb-20' : 'pb-2',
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

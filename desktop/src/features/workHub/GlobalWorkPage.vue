<script setup lang="ts">
import { onMounted } from 'vue'
import Conversation from '../team/Conversation.vue'
import EphemeralConversation from './ephemeral/EphemeralConversation.vue'
import ConvertRoomDialog from './ephemeral/ConvertRoomDialog.vue'
import RoomSettingsDialog from './ephemeral/RoomSettingsDialog.vue'
import { useWorkHub } from './useWorkHub'

const workHub = useWorkHub()

onMounted(() => {
  if (!workHub.initialized) {
    void workHub.loadAll(true)
  }
})
</script>

<template>
  <section class="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-paper">
    <EphemeralConversation
      v-if="workHub.selectedEphemeralRoom"
      :room="workHub.selectedEphemeralRoom"
    />

    <div
      v-else-if="workHub.selectedThread || workHub.selectedChannel !== null"
      class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-paper"
    >
      <Conversation v-if="!workHub.switchingProject" />
    </div>

    <RoomSettingsDialog />
    <ConvertRoomDialog />
  </section>
</template>

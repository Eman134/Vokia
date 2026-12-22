<script setup lang="ts">
import { useNavigation } from '../../shell/useNavigation'
import Conversation from '../team/Conversation.vue'
import ConvertRoomDialog from './ephemeral/ConvertRoomDialog.vue'
import EphemeralConversation from './ephemeral/EphemeralConversation.vue'
import RoomSettingsDialog from './ephemeral/RoomSettingsDialog.vue'
import WorkHome from './now/WorkHome.vue'
import { useWorkHub } from './useWorkHub'

const navigation = useNavigation()
const workHub = useWorkHub()
</script>

<template>
  <section class="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-paper">
    <EphemeralConversation v-if="workHub.selectedRoom" :room="workHub.selectedRoom" />
    <div v-else-if="navigation.conversationOpen" class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-paper">
      <Conversation v-if="!workHub.switchingProject" />
    </div>
    <WorkHome v-else />

    <RoomSettingsDialog />
    <ConvertRoomDialog />
  </section>
</template>

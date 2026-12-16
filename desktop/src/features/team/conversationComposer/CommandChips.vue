<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { COMMAND_TRIGGER, SLASH_COMMANDS } from '../slashCommands'

const emit = defineEmits<{ use: [commandId: string] }>()

// Só o que tem texto pronto para o agente: /pausar e /lembrar ainda não existem e /setup não é de conversa.
const NON_CONVERSATION_COMMAND = 'setup'
const CHIP_CLASSES = `cursor-pointer rounded-sm border border-line px-2 py-0.5 font-mono text-meta text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const chips = SLASH_COMMANDS.filter((command) => command.enabled && command.id !== NON_CONVERSATION_COMMAND)
</script>

<template>
  <div role="group" :aria-label="t('team.composer.commandsLabel')" class="flex flex-wrap items-center gap-1.5">
    <button v-for="command in chips" :key="command.id" type="button" :class="CHIP_CLASSES" :title="command.description" @click="emit('use', command.id)">
      {{ COMMAND_TRIGGER }}{{ command.id }}
    </button>
  </div>
</template>

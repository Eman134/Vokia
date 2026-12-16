<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { ProviderWithStatus } from './providersApi'
import ProviderAddDialog from './setup/ProviderAddDialog.vue'
import ProviderEditDialog from './setup/ProviderEditDialog.vue'
import ProviderListDialog from './setup/ProviderListDialog.vue'
import ProviderRemoveDialog from './setup/ProviderRemoveDialog.vue'
import { SETUP_ADD_PROVIDER_TOKEN, useProviders } from './useProviders'

type SetupView =
  | { kind: 'list' }
  | { kind: 'edit'; provider: ProviderWithStatus }
  | { kind: 'remove'; provider: ProviderWithStatus }
  | { kind: 'add'; initial: string }

const providers = useProviders()
const view = ref<SetupView>({ kind: 'list' })
// Aberto direto num provedor (ou no "novo"), fechar o subdiálogo fecha tudo em vez de voltar à lista.
const directMode = computed(() => providers.setupInitialProvider.trim() !== '')
let previousFocus: HTMLElement | null = null

function findProvider(name: string): ProviderWithStatus | undefined {
  const normalized = name.toLowerCase()
  return providers.providers.find((provider) => provider.id.toLowerCase() === normalized || provider.label.toLowerCase() === normalized)
}

// Pedido direto: abre o provedor conhecido para edição; nome desconhecido vira cadastro já preenchido.
function directView(initial: string): SetupView {
  if (initial === SETUP_ADD_PROVIDER_TOKEN) return { kind: 'add', initial: '' }
  const existing = findProvider(initial)
  return existing ? { kind: 'edit', provider: existing } : { kind: 'add', initial }
}

async function onOpen(): Promise<void> {
  previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
  const initial = providers.setupInitialProvider.trim()
  // Com a lista já carregada o diálogo abre na hora; a recarga só completa o que faltava.
  view.value = initial && (initial === SETUP_ADD_PROVIDER_TOKEN || findProvider(initial)) ? directView(initial) : { kind: 'list' }
  try {
    await providers.load()
  } catch {
    // O erro fica em providers.error e aparece na lista.
  }
  if (initial && view.value.kind === 'list') view.value = directView(initial)
}

watch(
  () => providers.setupOpen,
  (open) => {
    if (open) void onOpen()
  },
)

function closeAll(): void {
  view.value = { kind: 'list' }
  providers.closeSetup()
  previousFocus?.focus()
  previousFocus = null
}

function closeSubdialog(): void {
  if (directMode.value) closeAll()
  else view.value = { kind: 'list' }
}
</script>

<template>
  <template v-if="providers.setupOpen">
    <ProviderListDialog
      v-if="view.kind === 'list' && !directMode"
      @close="closeAll"
      @add="view = { kind: 'add', initial: '' }"
      @edit="(provider) => (view = { kind: 'edit', provider })"
      @remove="(provider) => (view = { kind: 'remove', provider })"
    />
    <ProviderEditDialog v-else-if="view.kind === 'edit'" :key="view.provider.id" :provider="view.provider" @close="closeSubdialog" />
    <ProviderRemoveDialog v-else-if="view.kind === 'remove'" :provider="view.provider" @close="closeSubdialog" />
    <ProviderAddDialog v-else-if="view.kind === 'add'" :initial="view.initial" @close="closeSubdialog" />
  </template>
</template>

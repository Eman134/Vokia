export type ChipTone = 'agent' | 'task' | 'file' | 'artifact' | 'group' | 'attachment' | 'message' | 'quote'

// Uma cor por tipo, igual no compositor e na conversa. Os tokens project-* já têm par claro/escuro.
export const CHIP_TONE_CLASSES: Record<ChipTone, string> = {
  agent: 'bg-project-purple/8 text-project-purple ring-project-purple/22',
  task: 'bg-project-blue/8 text-project-blue ring-project-blue/22',
  file: 'bg-project-teal/8 text-project-teal ring-project-teal/22',
  artifact: 'bg-project-peach/10 text-project-peach ring-project-peach/25',
  group: 'bg-project-pink/8 text-project-pink ring-project-pink/22',
  attachment: 'bg-project-slate/8 text-project-slate ring-project-slate/22',
  message: 'bg-project-green/10 text-project-green ring-project-green/25',
  quote: 'bg-accent/8 text-accent ring-accent/22',
}

// No compositor o chip precisa ter exatamente a mesma largura do texto do campo (cursor 100% alinhado),
// sem cortar nomes curtos como "Scout"/"Flint" e sem criar espaços vazios nas pontas.
export const COMPOSER_CHIP_CLASSES =
  'rounded-sm ring-1 ring-inset box-decoration-clone font-medium text-small leading-none'

// Overlay apenas para anexos inline onde precisamos de área clicável limpa.
export const COMPOSER_CHIP_OVERLAY_CLASSES =
  'absolute inset-x-0 top-1/2 -translate-y-1/2 inline-flex h-4.5 max-w-full items-center justify-center gap-1 overflow-hidden rounded-sm px-1 text-tiny font-medium leading-none ring-1 ring-inset whitespace-nowrap'

export const MESSAGE_CHIP_CLASSES =
  'inline-flex h-4.5 max-w-full items-center gap-1 rounded-sm px-1.5 align-middle text-tiny font-medium leading-none ring-1 ring-inset'

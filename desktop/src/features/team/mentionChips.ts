export type ChipTone = 'agent' | 'task' | 'file' | 'artifact' | 'group' | 'attachment'

// Uma cor por tipo, igual no compositor e na conversa. Os tokens project-* já têm par claro/escuro.
export const CHIP_TONE_CLASSES: Record<ChipTone, string> = {
  agent: 'bg-project-purple/12 text-project-purple ring-project-purple/30',
  task: 'bg-project-blue/12 text-project-blue ring-project-blue/30',
  file: 'bg-project-teal/12 text-project-teal ring-project-teal/30',
  artifact: 'bg-project-peach/14 text-project-peach ring-project-peach/35',
  group: 'bg-project-pink/12 text-project-pink ring-project-pink/30',
  attachment: 'bg-project-slate/12 text-project-slate ring-project-slate/30',
}

// No compositor o chip não pode ter padding, margem nem outra fonte: qualquer largura extra desalinha o cursor.
export const COMPOSER_CHIP_CLASSES = 'rounded-sm ring-1 box-decoration-clone'

export const MESSAGE_CHIP_CLASSES =
  'inline-flex max-w-full items-center gap-1 rounded-sm px-1.5 align-middle text-small font-medium ring-1 ring-inset'

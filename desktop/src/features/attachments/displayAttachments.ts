import { t } from '../../i18n'
import { formatSize, type Attachment as DisplayAttachment } from './attachmentBlock'
import type { Attachment } from './attachmentsApi'

export function attachmentKindLabel(kind: Attachment['kind'] | string): string {
  const normalized = kind.toLowerCase()
  if (normalized === 'image' || normalized === 'imagem') return t('attachments.kind.image')
  if (normalized === 'pdf') return t('attachments.kind.pdf')
  return t('attachments.kind.file')
}

export function toDisplayAttachments(
  items: readonly Attachment[] | undefined,
  fallback: readonly DisplayAttachment[],
): DisplayAttachment[] {
  if (items && items.length > 0) {
    return items.map((item) => ({
      name: item.name,
      label: attachmentKindLabel(item.kind),
      size: formatSize(item.size),
      path: item.path,
    }))
  }
  return fallback.map((item) => ({
    ...item,
    label: attachmentKindLabel(item.label),
  }))
}

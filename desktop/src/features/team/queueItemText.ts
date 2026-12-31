import { ATTACHMENTS_HEADER, splitAttachments } from '../attachments/attachmentBlock'
import { splitPrototypeRequest } from './message/prototypeRequestBlock'
import { splitVoiceCall } from './message/voiceCallBlock'

export interface EditableQueueText {
  text: string
  prefix: string
  prototypeBlock: string
  innerAttachmentsBlock: string
  voiceBlock: string
  outerAttachmentsBlock: string
  hasAttachments: boolean
}

function extractAttachmentsSuffix(raw: string): { text: string; block: string; hasAttachments: boolean } {
  const split = splitAttachments(raw)
  if (split.attachments.length === 0) return { text: raw, block: '', hasAttachments: false }
  const headerIndex = raw.lastIndexOf(ATTACHMENTS_HEADER)
  if (headerIndex === -1) return { text: raw, block: '', hasAttachments: false }
  return {
    text: split.text,
    block: raw.slice(headerIndex),
    hasAttachments: true,
  }
}

function joinWithBlock(body: string, block: string): string {
  if (!block) return body
  const trimmed = body.trimEnd()
  return trimmed ? `${trimmed}\n\n${block}` : block
}

export function parseEditableQueueText(raw: string): EditableQueueText {
  const outerAttach = extractAttachmentsSuffix(raw)
  const spoken = splitVoiceCall(outerAttach.text)
  const innerAttach = outerAttach.hasAttachments
    ? { text: spoken.text, block: '', hasAttachments: false }
    : extractAttachmentsSuffix(spoken.text)
  const prototypeReq = splitPrototypeRequest(innerAttach.text)

  return {
    text: prototypeReq.text,
    prefix: prototypeReq.prefix,
    prototypeBlock: prototypeReq.block,
    innerAttachmentsBlock: innerAttach.block,
    voiceBlock: spoken.block,
    outerAttachmentsBlock: outerAttach.block,
    hasAttachments: outerAttach.hasAttachments || innerAttach.hasAttachments,
  }
}

export function rebuildQueueText(parsed: EditableQueueText, nextText: string): string {
  let rebuilt = `${parsed.prefix}${nextText}${parsed.prototypeBlock}`
  rebuilt = joinWithBlock(rebuilt, parsed.innerAttachmentsBlock)
  rebuilt = `${rebuilt}${parsed.voiceBlock}`
  return joinWithBlock(rebuilt, parsed.outerAttachmentsBlock)
}

export function rebuildQueueTextWithoutAttachments(parsed: EditableQueueText, nextText: string): string {
  return `${parsed.prefix}${nextText}${parsed.prototypeBlock}${parsed.voiceBlock}`
}

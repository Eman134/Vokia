import { parsePrototypeBody, type PrototypeDocument, type PrototypeFrame } from './prototypeTypes'

const VISIBLE_FRAME_NAMES = 2

export interface PrototypeChanges {
  edited: string[]
  added: string[]
  removed: string[]
  moved: string[]
  tokens: boolean
}

type Translate = (key: string, params?: Record<string, unknown>) => string

const frameName = (frame: PrototypeFrame): string => frame.title || frame.id
const contentChanged = (a: PrototypeFrame, b: PrototypeFrame): boolean =>
  a.html !== b.html || a.title !== b.title || a.width !== b.width || a.height !== b.height
const positionChanged = (a: PrototypeFrame, b: PrototypeFrame): boolean => a.x !== b.x || a.y !== b.y
const tokensChanged = (a: PrototypeDocument, b: PrototypeDocument): boolean =>
  (Object.keys(a.tokens) as (keyof PrototypeDocument['tokens'])[]).some((key) => a.tokens[key] !== b.tokens[key])

export function diffPrototypes(before: PrototypeDocument, after: PrototypeDocument): PrototypeChanges {
  const previous = new Map(before.frames.map((frame) => [frame.id, frame]))
  const current = new Set(after.frames.map((frame) => frame.id))
  const changes: PrototypeChanges = {
    edited: [],
    added: [],
    removed: before.frames.filter((frame) => !current.has(frame.id)).map(frameName),
    moved: [],
    tokens: tokensChanged(before, after),
  }
  for (const frame of after.frames) {
    const old = previous.get(frame.id)
    if (!old) changes.added.push(frameName(frame))
    else if (contentChanged(old, frame)) changes.edited.push(frameName(frame))
    else if (positionChanged(old, frame)) changes.moved.push(frameName(frame))
  }
  return changes
}

export function diffPrototypeBodies(before: { body: string; title: string }, after: { body: string; title: string }): PrototypeChanges {
  return diffPrototypes(parsePrototypeBody(before.body, before.title), parsePrototypeBody(after.body, after.title))
}

function frameList(names: string[], t: Translate): string {
  const shown = names.slice(0, VISIBLE_FRAME_NAMES).join(', ')
  const hidden = names.length - VISIBLE_FRAME_NAMES
  return hidden > 0 ? `${shown} ${t('prototype.history.moreFrames', { count: hidden })}` : shown
}

// Uma frase por tipo de mudança, na ordem em que o usuário costuma procurar; vazio quando nada mudou.
export function summarizeChanges(changes: PrototypeChanges, t: Translate): string {
  const parts = [
    changes.edited.length > 0 && t('prototype.history.changeEdited', { frames: frameList(changes.edited, t) }),
    changes.added.length > 0 && t('prototype.history.changeAdded', { frames: frameList(changes.added, t) }),
    changes.removed.length > 0 && t('prototype.history.changeRemoved', { frames: frameList(changes.removed, t) }),
    changes.moved.length > 0 && t('prototype.history.changeMoved', { frames: frameList(changes.moved, t) }),
    changes.tokens && t('prototype.history.changeTokens'),
  ]
  return parts.filter((part): part is string => part !== false).join(' · ')
}

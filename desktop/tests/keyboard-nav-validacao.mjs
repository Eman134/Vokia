import assert from 'node:assert/strict'
import test from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { moveFocusInContainer } = jiti('../src/ui/keyboardNav.ts')

function makeElement(id, { disabled = false, hidden = false } = {}) {
  const el = {
    id,
    focused: false,
    scrolled: false,
    offsetParent: hidden ? null : {},
    hasAttribute(name) {
      return name === 'disabled' && disabled
    },
    getAttribute() {
      return null
    },
    focus() {
      this.focused = true
    },
    scrollIntoView() {
      this.scrolled = true
    },
  }
  return el
}

function makeContainer(items) {
  return {
    querySelectorAll() {
      return items
    },
  }
}

test('moveFocusInContainer navigates vertically skipping disabled and hidden items', () => {
  const a = makeElement('a')
  const b = makeElement('b', { disabled: true })
  const c = makeElement('c', { hidden: true })
  const d = makeElement('d')
  const container = makeContainer([a, b, c, d])

  assert.equal(moveFocusInContainer(container, 'button', 'ArrowDown', a, { wrap: false }), true)
  assert.equal(d.focused, true)
  assert.equal(d.scrolled, true)

  assert.equal(moveFocusInContainer(container, 'button', 'ArrowUp', d, { wrap: false }), true)
  assert.equal(a.focused, true)
})

test('moveFocusInContainer supports wrap, no-wrap bounds, Home, and End', () => {
  const a = makeElement('a')
  const b = makeElement('b')
  const c = makeElement('c')
  const container = makeContainer([a, b, c])

  // No-wrap at end keeps focus on c without wrapping to a
  assert.equal(moveFocusInContainer(container, 'button', 'ArrowDown', c, { wrap: false }), true)
  assert.equal(a.focused, false)

  // Wrap at end moves to a
  assert.equal(moveFocusInContainer(container, 'button', 'ArrowDown', c, { wrap: true }), true)
  assert.equal(a.focused, true)

  // End jumps to c, Home jumps to a
  a.focused = false
  assert.equal(moveFocusInContainer(container, 'button', 'End', a), true)
  assert.equal(c.focused, true)
  assert.equal(moveFocusInContainer(container, 'button', 'Home', c), true)
  assert.equal(a.focused, true)
})

test('moveFocusInContainer supports horizontal mode for tabs and segmented controls', () => {
  const t1 = makeElement('t1')
  const t2 = makeElement('t2')
  const container = makeContainer([t1, t2])

  assert.equal(
    moveFocusInContainer(container, '[role="tab"]', 'ArrowRight', t1, { horizontal: true, vertical: false }),
    true,
  )
  assert.equal(t2.focused, true)

  assert.equal(
    moveFocusInContainer(container, '[role="tab"]', 'ArrowLeft', t2, { horizontal: true, vertical: false }),
    true,
  )
  assert.equal(t1.focused, true)
})

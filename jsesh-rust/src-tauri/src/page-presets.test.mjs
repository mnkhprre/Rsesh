import test from 'node:test'
import assert from 'node:assert/strict'
import {
  PAGE_UNITS,
  STANDARD_PAGE_SIZES,
  detectPagePreset,
  dimensionsForPreset,
  ptToUnit,
  unitToPt,
} from './page-presets.mjs'

test('converts between points and mm/cm/in accurately', () => {
  assert.deepEqual(PAGE_UNITS, ['pt', 'mm', 'cm', 'in'])
  assert.equal(ptToUnit(72, 'in'), 1)
  assert.equal(unitToPt(1, 'in'), 72)
  assert.equal(ptToUnit(STANDARD_PAGE_SIZES.A4.width, 'mm'), 210)
  assert.equal(ptToUnit(STANDARD_PAGE_SIZES.A4.height, 'cm'), 29.7)
  assert.equal(unitToPt(21, 'cm'), 595.28)
})

test('detects standard presets in portrait and landscape orientations', () => {
  assert.deepEqual(detectPagePreset(595.28, 841.89), {
    preset: 'A4',
    orientation: 'PORTRAIT',
  })
  assert.deepEqual(detectPagePreset(841.89, 595.28), {
    preset: 'A4',
    orientation: 'LANDSCAPE',
  })
  assert.deepEqual(detectPagePreset(612, 792), {
    preset: 'LETTER',
    orientation: 'PORTRAIT',
  })
  assert.deepEqual(detectPagePreset(500, 400), {
    preset: 'CUSTOM',
    orientation: 'LANDSCAPE',
  })
  assert.deepEqual(detectPagePreset(0, 0), {
    preset: 'CUSTOM',
    orientation: 'PORTRAIT',
  })
})

test('computes portrait and landscape preset dimensions and rejects CUSTOM', () => {
  assert.deepEqual(dimensionsForPreset('A5', 'PORTRAIT'), { width: 419.53, height: 595.28 })
  assert.deepEqual(dimensionsForPreset('A5', 'LANDSCAPE'), { width: 595.28, height: 419.53 })
  assert.equal(dimensionsForPreset('CUSTOM', 'PORTRAIT'), null)
})

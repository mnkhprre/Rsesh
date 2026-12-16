import test from 'node:test'
import assert from 'node:assert/strict'
import {
  buildSignHandles,
  computeAngleDegrees,
  computeResizePositionAndScale,
  computeRotatedPathBounds,
  computeRotationAngle,
  computeSignLayout,
  normalizeAngle,
} from './group-editor-geometry.mjs'

test('normalizeAngle wraps negative and >=360 angles into 0..359', () => {
  assert.equal(normalizeAngle(0), 0)
  assert.equal(normalizeAngle(-90), 270)
  assert.equal(normalizeAngle(450), 90)
  assert.equal(normalizeAngle(360), 0)
})

test('computeAngleDegrees matches GeometryHelper signed clockwise angle', () => {
  const center = { x: 100, y: 100 }
  assert.equal(computeAngleDegrees(center, { x: 200, y: 100 }, { x: 100, y: 200 }), 90)
  assert.equal(computeAngleDegrees(center, { x: 200, y: 100 }, { x: 100, y: 0 }), 270)
  assert.equal(computeAngleDegrees(center, { x: 100, y: 100 }, { x: 200, y: 100 }), null)
})

test('computeResizePositionAndScale keeps sign center invariant and clamps scale', () => {
  const res = computeResizePositionAndScale({
    center: { x: 200, y: 200 },
    origHandlePt: { x: 300, y: 200 },
    currentPt: { x: 400, y: 200 },
    origX: 100,
    origY: 100,
    origScale: 100,
  })
  assert.deepEqual(res, { x: 0, y: 0, scale_percent: 200 })

  const clamped = computeResizePositionAndScale({
    center: { x: 200, y: 200 },
    origHandlePt: { x: 300, y: 200 },
    currentPt: { x: 201, y: 200 },
    origX: 100,
    origY: 100,
    origScale: 100,
  })
  assert.equal(clamped.scale_percent, 10)
})

test('computeRotationAngle adds delta to original angle', () => {
  const angle = computeRotationAngle({
    center: { x: 100, y: 100 },
    origPt: { x: 200, y: 100 },
    currentPt: { x: 100, y: 200 },
    origAngle: 45,
  })
  assert.equal(angle, 135)
})

test('buildSignHandles returns 8 handles at box edges and corners', () => {
  const handles = buildSignHandles({ x: 100, y: 200, w: 300, h: 400 }, 20, 'resize')
  assert.equal(handles.length, 8)
  assert.equal(handles[0].cx, 100)
  assert.equal(handles[0].cy, 200)
  assert.equal(handles[7].cx, 400)
  assert.equal(handles[7].cy, 600)
})

test('computeRotatedPathBounds and computeSignLayout normalize rotated bounding box to (x, y)', () => {
  const b0 = computeRotatedPathBounds(['M 0 0 L 4 0 L 4 18 L 0 18 Z'], 0)
  assert.deepEqual(b0, { minX: 0, minY: 0, width: 4, height: 18 })

  const b90 = computeRotatedPathBounds(['M 0 0 L 4 0 L 4 18 L 0 18 Z'], 90)
  assert.ok(Math.abs(b90.minX + 18) < 1e-6)
  assert.ok(Math.abs(b90.minY) < 1e-6)
  assert.ok(Math.abs(b90.width - 18) < 1e-6)
  assert.ok(Math.abs(b90.height - 4) < 1e-6)

  const layout = computeSignLayout(
    { x: 120, y: 240, scale_percent: 100, angle: 90, reversed: false },
    { paths: [{ d: 'M 0 0 L 4 0 L 4 18 L 0 18 Z' }], svgScale: 1 },
  )
  assert.ok(Math.abs(layout.w - 1000) < 1e-6)
  assert.ok(layout.transform.includes('translate(120 240)'))
  assert.ok(layout.transform.includes('rotate(90)'))
})

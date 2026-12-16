// Pure geometry helpers ported from Java's GroupEditor / ResizeTool / RotateTool / GeometryHelper.

export function clamp(val, min, max) {
  return Math.max(min, Math.min(max, val))
}

export function normalizeAngle(angle) {
  const rounded = Math.round(Number(angle) || 0)
  return ((rounded % 360) + 360) % 360
}

export function computeAngleDegrees(center, a, b) {
  const v1x = a.x - center.x
  const v1y = a.y - center.y
  const v2x = b.x - center.x
  const v2y = b.y - center.y
  const d1 = Math.hypot(v1x, v1y)
  const d2 = Math.hypot(v2x, v2y)
  if (d1 <= 1e-6 || d2 <= 1e-6) return null

  const cos = clamp((v1x * v2x + v1y * v2y) / (d1 * d2), -1, 1)
  const sin = clamp((v1x * v2y - v1y * v2x) / (d1 * d2), -1, 1)
  let alpha = Math.acos(cos)
  if (sin < 0) alpha = 2 * Math.PI - alpha
  return Math.round((alpha * 180) / Math.PI)
}

export function computeResizePositionAndScale({
  center,
  origHandlePt,
  currentPt,
  origX,
  origY,
  origScale,
  minScale = 10,
  maxScale = 500,
}) {
  const dOrig = Math.hypot(origHandlePt.x - center.x, origHandlePt.y - center.y)
  if (dOrig <= 1e-6) return null
  const dCur = Math.hypot(currentPt.x - center.x, currentPt.y - center.y)
  const ratio = dCur / dOrig
  if (!Number.isFinite(ratio) || ratio <= 0) return null

  const safeOrigScale = Math.max(1, Number(origScale) || 100)
  const scalePercent = clamp(Math.round(safeOrigScale * ratio), minScale, maxScale)
  const actualRatio = scalePercent / safeOrigScale
  return {
    x: Math.round(center.x + actualRatio * (origX - center.x)),
    y: Math.round(center.y + actualRatio * (origY - center.y)),
    scale_percent: scalePercent,
  }
}

export function computeRotationAngle({ center, origPt, currentPt, origAngle }) {
  const delta = computeAngleDegrees(center, origPt, currentPt)
  if (delta == null) return null
  return normalizeAngle((Number(origAngle) || 0) + delta)
}

const HANDLE_SPECS = [
  { id: 'tl', hpos: 'left', vpos: 'top', fx: 0, fy: 0, cursor: 'nwse-resize' },
  { id: 'tc', hpos: 'middle', vpos: 'top', fx: 0.5, fy: 0, cursor: 'ns-resize' },
  { id: 'tr', hpos: 'right', vpos: 'top', fx: 1, fy: 0, cursor: 'nesw-resize' },
  { id: 'ml', hpos: 'left', vpos: 'middle', fx: 0, fy: 0.5, cursor: 'ew-resize' },
  { id: 'mr', hpos: 'right', vpos: 'middle', fx: 1, fy: 0.5, cursor: 'ew-resize' },
  { id: 'bl', hpos: 'left', vpos: 'bottom', fx: 0, fy: 1, cursor: 'nesw-resize' },
  { id: 'bc', hpos: 'middle', vpos: 'bottom', fx: 0.5, fy: 1, cursor: 'ns-resize' },
  { id: 'br', hpos: 'right', vpos: 'bottom', fx: 1, fy: 1, cursor: 'nwse-resize' },
]

export function buildSignHandles(box, handleSize = 26, mode = 'resize') {
  const half = handleSize / 2
  return HANDLE_SPECS.map((spec) => {
    const cx = box.x + box.w * spec.fx
    const cy = box.y + box.h * spec.fy
    return {
      ...spec,
      cx,
      cy,
      x: cx - half,
      y: cy - half,
      size: handleSize,
      cursor: mode === 'rotate' ? 'grab' : spec.cursor,
    }
  })
}

function rotatePoint(x, y, cos, sin) {
  return {
    x: x * cos - y * sin,
    y: x * sin + y * cos,
  }
}

function quadExtrema1D(p0, p1, p2) {
  const denom = p0 - 2 * p1 + p2
  if (Math.abs(denom) < 1e-12) return []
  const t = (p0 - p1) / denom
  if (t > 0 && t < 1) {
    const mt = 1 - t
    return [mt * mt * p0 + 2 * mt * t * p1 + t * t * p2]
  }
  return []
}

function cubicExtrema1D(p0, p1, p2, p3) {
  const a = p3 - 3 * p2 + 3 * p1 - p0
  const b = 2 * (p2 - 2 * p1 + p0)
  const c = p1 - p0
  const ts = []
  if (Math.abs(a) < 1e-12) {
    if (Math.abs(b) > 1e-12) ts.push(-c / b)
  } else {
    const disc = b * b - 4 * a * c
    if (disc >= 0) {
      const sq = Math.sqrt(disc)
      ts.push((-b + sq) / (2 * a), (-b - sq) / (2 * a))
    }
  }
  const out = []
  for (const t of ts) {
    if (t > 0 && t < 1) {
      const mt = 1 - t
      out.push(
        mt * mt * mt * p0 +
          3 * mt * mt * t * p1 +
          3 * mt * t * t * p2 +
          t * t * t * p3,
      )
    }
  }
  return out
}

const PATH_TOKEN_RE = /[a-zA-Z]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?/g

export function computeRotatedPathBounds(pathDs, angleDeg = 0) {
  const rad = (normalizeAngle(angleDeg) * Math.PI) / 180
  const cos = Math.cos(rad)
  const sin = Math.sin(rad)

  let minX = Infinity
  let minY = Infinity
  let maxX = -Infinity
  let maxY = -Infinity

  const addRawPoint = (x, y) => {
    const p = angleDeg === 0 ? { x, y } : rotatePoint(x, y, cos, sin)
    if (p.x < minX) minX = p.x
    if (p.y < minY) minY = p.y
    if (p.x > maxX) maxX = p.x
    if (p.y > maxY) maxY = p.y
  }

  for (const d of pathDs || []) {
    if (!d) continue
    const tokens = d.match(PATH_TOKEN_RE)
    if (!tokens) continue
    let i = 0
    let cmd = ''
    let cx = 0
    let cy = 0
    let sx = 0
    let sy = 0

    const nextNum = () => Number(tokens[i++])
    const isCmd = (tok) => /^[a-zA-Z]$/.test(tok)

    while (i < tokens.length) {
      if (isCmd(tokens[i])) {
        cmd = tokens[i++]
        if (cmd === 'Z' || cmd === 'z') {
          cx = sx
          cy = sy
          continue
        }
      }
      if (cmd === 'M' || cmd === 'm') {
        const nx = nextNum() + (cmd === 'm' ? cx : 0)
        const ny = nextNum() + (cmd === 'm' ? cy : 0)
        cx = nx
        cy = ny
        sx = nx
        sy = ny
        addRawPoint(cx, cy)
        cmd = cmd === 'm' ? 'l' : 'L'
      } else if (cmd === 'L' || cmd === 'l') {
        cx = nextNum() + (cmd === 'l' ? cx : 0)
        cy = nextNum() + (cmd === 'l' ? cy : 0)
        addRawPoint(cx, cy)
      } else if (cmd === 'H' || cmd === 'h') {
        cx = nextNum() + (cmd === 'h' ? cx : 0)
        addRawPoint(cx, cy)
      } else if (cmd === 'V' || cmd === 'v') {
        cy = nextNum() + (cmd === 'v' ? cy : 0)
        addRawPoint(cx, cy)
      } else if (cmd === 'Q' || cmd === 'q') {
        const rel = cmd === 'q'
        const x1 = nextNum() + (rel ? cx : 0)
        const y1 = nextNum() + (rel ? cy : 0)
        const x2 = nextNum() + (rel ? cx : 0)
        const y2 = nextNum() + (rel ? cy : 0)
        const p0 = rotatePoint(cx, cy, cos, sin)
        const p1 = rotatePoint(x1, y1, cos, sin)
        const p2 = rotatePoint(x2, y2, cos, sin)
        addRawPoint(cx, cy)
        addRawPoint(x2, y2)
        for (const vx of quadExtrema1D(p0.x, p1.x, p2.x)) {
          if (vx < minX) minX = vx
          if (vx > maxX) maxX = vx
        }
        for (const vy of quadExtrema1D(p0.y, p1.y, p2.y)) {
          if (vy < minY) minY = vy
          if (vy > maxY) maxY = vy
        }
        cx = x2
        cy = y2
      } else if (cmd === 'C' || cmd === 'c') {
        const rel = cmd === 'c'
        const x1 = nextNum() + (rel ? cx : 0)
        const y1 = nextNum() + (rel ? cy : 0)
        const x2 = nextNum() + (rel ? cx : 0)
        const y2 = nextNum() + (rel ? cy : 0)
        const x3 = nextNum() + (rel ? cx : 0)
        const y3 = nextNum() + (rel ? cy : 0)
        const p0 = rotatePoint(cx, cy, cos, sin)
        const p1 = rotatePoint(x1, y1, cos, sin)
        const p2 = rotatePoint(x2, y2, cos, sin)
        const p3 = rotatePoint(x3, y3, cos, sin)
        addRawPoint(cx, cy)
        addRawPoint(x3, y3)
        for (const vx of cubicExtrema1D(p0.x, p1.x, p2.x, p3.x)) {
          if (vx < minX) minX = vx
          if (vx > maxX) maxX = vx
        }
        for (const vy of cubicExtrema1D(p0.y, p1.y, p2.y, p3.y)) {
          if (vy < minY) minY = vy
          if (vy > maxY) maxY = vy
        }
        cx = x3
        cy = y3
      } else {
        i++
      }
    }
  }

  if (!Number.isFinite(minX)) return null
  return {
    minX,
    minY,
    width: Math.max(0.1, maxX - minX),
    height: Math.max(0.1, maxY - minY),
  }
}

export function computeSignLayout(sign, shape) {
  const x = Number(sign?.x) || 0
  const y = Number(sign?.y) || 0
  const scalePercent = Number(sign?.scale_percent) || 100
  const angle = normalizeAngle(sign?.angle)
  const reversed = !!sign?.reversed
  const svgScale = Number(shape?.svgScale) || 1
  const factor = (scalePercent / 100) * (1000 / 18) * svgScale

  const pathDs = (shape?.paths || []).map((p) => p.d).filter(Boolean)
  const rotBounds = pathDs.length > 0 ? computeRotatedPathBounds(pathDs, angle) : null

  if (rotBounds) {
    const wCanvas = rotBounds.width * factor
    const hCanvas = rotBounds.height * factor
    const ops = [`translate(${x} ${y})`]
    if (reversed) ops.push(`translate(${wCanvas} 0) scale(-1 1)`)
    ops.push(`scale(${factor})`)
    if (angle !== 0) {
      ops.push(`translate(${-rotBounds.minX} ${-rotBounds.minY}) rotate(${angle})`)
    }
    return {
      x,
      y,
      w: wCanvas,
      h: hCanvas,
      transform: ops.join(' '),
    }
  }

  const baseW = Number(shape?.w) || 12
  const baseH = Number(shape?.h) || 18
  const unscaledFactor = (scalePercent / 100) * (1000 / 18)
  const wCanvas = baseW * unscaledFactor
  const hCanvas = baseH * unscaledFactor
  const cx = wCanvas / 2
  const cy = hCanvas / 2
  const ops = [`translate(${x} ${y})`]
  if (angle !== 0) ops.push(`rotate(${angle} ${cx} ${cy})`)
  if (reversed) ops.push(`translate(${wCanvas} 0) scale(-1 1)`)
  ops.push(`scale(${unscaledFactor})`)
  return {
    x,
    y,
    w: wCanvas,
    h: hCanvas,
    transform: ops.join(' '),
  }
}

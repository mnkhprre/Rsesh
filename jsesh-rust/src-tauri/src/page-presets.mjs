export const PAGE_UNITS = ['pt', 'mm', 'cm', 'in']

export const STANDARD_PAGE_SIZES = {
  A3: { width: 841.89, height: 1190.55, label: 'A3' },
  A4: { width: 595.28, height: 841.89, label: 'A4' },
  A5: { width: 419.53, height: 595.28, label: 'A5' },
  LETTER: { width: 612, height: 792, label: 'Letter' },
  LEGAL: { width: 612, height: 1008, label: 'Legal' },
}

const round2 = (value) => Math.round(value * 100) / 100

export function ptPerUnit(unit) {
  switch (unit) {
    case 'mm':
      return 72 / 25.4
    case 'cm':
      return 720 / 25.4
    case 'in':
      return 72
    case 'pt':
    default:
      return 1
  }
}

export function ptToUnit(pt, unit) {
  if (!Number.isFinite(pt)) return 0
  return round2(pt / ptPerUnit(unit))
}

export function unitToPt(value, unit) {
  if (!Number.isFinite(value)) return 0
  return round2(value * ptPerUnit(unit))
}

export function detectPagePreset(widthPt, heightPt, tolerancePt = 2.0) {
  if (!Number.isFinite(widthPt) || widthPt <= 0) {
    return { preset: 'CUSTOM', orientation: 'PORTRAIT' }
  }
  const hasHeight = Number.isFinite(heightPt) && heightPt > 0
  if (hasHeight) {
    for (const [preset, dims] of Object.entries(STANDARD_PAGE_SIZES)) {
      if (
        Math.abs(widthPt - dims.width) <= tolerancePt
        && Math.abs(heightPt - dims.height) <= tolerancePt
      ) {
        return { preset, orientation: 'PORTRAIT' }
      }
      if (
        Math.abs(widthPt - dims.height) <= tolerancePt
        && Math.abs(heightPt - dims.width) <= tolerancePt
      ) {
        return { preset, orientation: 'LANDSCAPE' }
      }
    }
  }
  return {
    preset: 'CUSTOM',
    orientation: hasHeight && widthPt > heightPt ? 'LANDSCAPE' : 'PORTRAIT',
  }
}

export function dimensionsForPreset(preset, orientation = 'PORTRAIT') {
  const dims = STANDARD_PAGE_SIZES[preset]
  if (!dims) return null
  if (orientation === 'LANDSCAPE') {
    return { width: dims.height, height: dims.width }
  }
  return { width: dims.width, height: dims.height }
}

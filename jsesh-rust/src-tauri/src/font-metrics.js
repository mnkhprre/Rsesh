// Measures the fonts alphabetic text uses with the webview's own text engine,
// and hands the advances to the Rust port (see src/font_metrics.rs).
//
// Layout in the Rust port needs widths before it can place anything, and the
// text engine that finally draws the SVG lives in the webview. Measuring the
// fonts once, at a reference size, keeps the two in agreement: the advances are
// stored as fractions of the font size, so a document drawn larger or smaller
// needs no new measurement.

const REFERENCE_SIZE = 100

// Characters that can appear in an MdC document as alphabetic text: Latin with
// its diacritics (Egyptological transliteration uses Latin Extended Additional
// and Extended-D), the combining marks and yod choices JSesh offers, Greek for
// Coptic, punctuation and currency.
const RANGES = [
  [0x0020, 0x02ff],
  [0x0300, 0x036f],
  [0x0370, 0x03ff],
  [0x0486, 0x0486],
  [0x1e00, 0x1fff],
  [0xa720, 0xa7ff],
  [0x2010, 0x206f],
  [0x20a0, 0x20cf],
]

const round = (value) => Math.round(value * 1e6) / 1e6

export function fontMetricsCharacters() {
  const characters = []
  for (const [from, to] of RANGES) {
    for (let code = from; code <= to; code++) {
      characters.push(String.fromCodePoint(code))
    }
  }
  return characters
}

/**
 * Measure every target font with a canvas.
 *
 * @param {Array<{key: string, css: string}>} targets from the `font_metrics_targets` command
 * @returns {{faces: Object<string, {ascent: number, descent: number, advances: Object<string, number>}>}}
 */
export function measureFontFaces(targets) {
  const canvas = document.createElement('canvas')
  const context = canvas.getContext('2d', { willReadFrequently: false })
  const faces = {}
  const characters = fontMetricsCharacters()

  for (const target of targets) {
    context.font = target.css
    const vertical = context.measureText('Hxg')
    const advances = {}
    for (const character of characters) {
      const width = context.measureText(character).width
      if (Number.isFinite(width) && width >= 0) {
        advances[character] = round(width / REFERENCE_SIZE)
      }
    }
    const ascent = vertical.fontBoundingBoxAscent ?? vertical.actualBoundingBoxAscent ?? 0
    const descent = vertical.fontBoundingBoxDescent ?? vertical.actualBoundingBoxDescent ?? 0
    faces[target.key] = {
      ascent: ascent > 0 ? round(ascent / REFERENCE_SIZE) : 0.9,
      descent: descent > 0 ? round(descent / REFERENCE_SIZE) : 0.22,
      advances,
    }
  }
  return { faces }
}

/**
 * Measure the fonts for the current preferences and install them in the port.
 * Call again whenever the font preferences change (family, style or embedding),
 * not when only the size changes.
 */
export async function installFontMetrics(invoke, fontPreferences) {
  const targets = await invoke('font_metrics_targets', {
    fontPreferences: fontPreferences || null,
  })
  if (!Array.isArray(targets) || targets.length === 0) return 0
  const json = JSON.stringify(measureFontFaces(targets))
  return await invoke('set_font_metrics', { json })
}

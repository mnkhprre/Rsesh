const MAC_ROMAN_HI = [
  0x00C4, 0x00C5, 0x00C7, 0x00C9, 0x00D1, 0x00D6, 0x00DC, 0x00E1, 0x00E0, 0x00E2, 0x00E4, 0x00E3, 0x00E5, 0x00E7, 0x00E9, 0x00E8,
  0x00EA, 0x00EB, 0x00ED, 0x00EC, 0x00EE, 0x00EF, 0x00F1, 0x00F3, 0x00F2, 0x00F4, 0x00F6, 0x00F5, 0x00FA, 0x00F9, 0x00FB, 0x00FC,
  0x2020, 0x00B0, 0x00A2, 0x00A3, 0x00A7, 0x2022, 0x00B6, 0x00DF, 0x00AE, 0x00A9, 0x2122, 0x00B4, 0x00A8, 0x2260, 0x00C6, 0x00D8,
  0x221E, 0x00B1, 0x2264, 0x2265, 0x00A5, 0x00B5, 0x2202, 0x2211, 0x220F, 0x03C0, 0x222B, 0x00AA, 0x00BA, 0x03A9, 0x00E6, 0x00F8,
  0x00BF, 0x00A1, 0x00AC, 0x221A, 0x0192, 0x2248, 0x2206, 0x00AB, 0x00BB, 0x2026, 0x00A0, 0x00C0, 0x00C3, 0x00D5, 0x0152, 0x0153,
  0x2013, 0x2014, 0x201C, 0x201D, 0x2018, 0x2019, 0x00F7, 0x25CA, 0x00FF, 0x0178, 0x2044, 0x20AC, 0x2039, 0x203A, 0xFB01, 0xFB02,
  0x2021, 0x00B7, 0x201A, 0x201E, 0x2030, 0x00C2, 0x00CA, 0x00C1, 0x00CB, 0x00C8, 0x00CD, 0x00CE, 0x00CF, 0x00CC, 0x00D3, 0x00D4,
  0xF8FF, 0x00D2, 0x00DA, 0x00DB, 0x00D9, 0x0131, 0x02C6, 0x02DC, 0x00AF, 0x02D8, 0x02D9, 0x02DA, 0x00B8, 0x02DD, 0x02DB, 0x02C7,
]

const WINDOWS_1252_80_9F = [
  0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021,
  0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x008D, 0x017D, 0x008F,
  0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
  0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
]

export function decodeMacRoman(bytes) {
  let out = ''
  for (let i = 0; i < bytes.length; i++) {
    const b = bytes[i]
    out += b < 0x80 ? String.fromCharCode(b) : String.fromCharCode(MAC_ROMAN_HI[b - 0x80])
  }
  return out
}

export function decodeIso88591(bytes) {
  let out = ''
  for (let i = 0; i < bytes.length; i++) {
    out += String.fromCharCode(bytes[i])
  }
  return out
}

export function decodeWindows1252(bytes) {
  let out = ''
  for (let i = 0; i < bytes.length; i++) {
    const b = bytes[i]
    if (b >= 0x80 && b <= 0x9F) {
      out += String.fromCharCode(WINDOWS_1252_80_9F[b - 0x80])
    } else {
      out += String.fromCharCode(b)
    }
  }
  return out
}

function startsWithAscii(bytes, prefix) {
  if (bytes.length < prefix.length) return false
  for (let i = 0; i < prefix.length; i++) {
    if (bytes[i] !== prefix.charCodeAt(i)) return false
  }
  return true
}

export function decodeTextFile(buffer, fileName = '') {
  let bytes = new Uint8Array(buffer)
  const hasBom = bytes.length >= 3 && bytes[0] === 0xEF && bytes[1] === 0xBB && bytes[2] === 0xBF
  if (hasBom) {
    bytes = bytes.slice(3)
    return new TextDecoder('utf-8').decode(bytes)
  }
  if (typeof fileName === 'string' && fileName.toLowerCase().endsWith('.hie')) {
    return decodeIso88591(bytes)
  }
  if (bytes.length > 0 && bytes[0] === 0x40) {
    return decodeWindows1252(bytes)
  }
  if (startsWithAscii(bytes, '++Created by: MacScribe')) {
    return decodeMacRoman(bytes)
  }
  if (startsWithAscii(bytes, '++JSesh_Info')) {
    try {
      return new TextDecoder('utf-8', { fatal: true }).decode(bytes)
    } catch {}
  }
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes)
  } catch {}
  let highC0Ff = 0
  let high809F = 0
  for (let i = 0; i < bytes.length; i++) {
    const b = bytes[i]
    if (b >= 0xC0) highC0Ff++
    else if (b >= 0x80 && b <= 0x9F) high809F++
  }
  return highC0Ff > high809F ? decodeWindows1252(bytes) : decodeMacRoman(bytes)
}

function nextLineStart(text, idx) {
  const cr = text.indexOf('\r', idx)
  const lf = text.indexOf('\n', idx)
  let end = -1
  if (cr !== -1 && lf !== -1) end = Math.min(cr, lf)
  else end = cr !== -1 ? cr : lf
  if (end === -1) return text.length
  if (text[end] === '\r' && text[end + 1] === '\n') return end + 2
  return end + 1
}

export function splitJSeshHeaderFallback(rawText) {
  const source = rawText || ''
  const normalized = source.startsWith('\uFEFF') ? source.slice(1) : source
  let idx = 0
  if (normalized.startsWith('++Created by: MacScribe')) {
    while (idx < normalized.length && (normalized.startsWith('++', idx) || normalized.startsWith('+O', idx))) {
      idx = nextLineStart(normalized, idx)
    }
  } else if (normalized.startsWith('@')) {
    idx = nextLineStart(normalized, 0)
  } else {
    while (idx < normalized.length && normalized.startsWith('++JSesh_', idx)) {
      idx = nextLineStart(normalized, idx)
    }
  }
  return {
    header: normalized.slice(0, idx),
    body: normalized.slice(idx),
    properties: [],
  }
}

export function rasterizeSvg(svg, format, transparent) {
  return new Promise((resolve, reject) => {
    const svgUrl = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }))
    const image = new Image()
    let settled = false
    const finish = (error, blob) => {
      if (settled) return
      settled = true
      URL.revokeObjectURL(svgUrl)
      if (error) reject(error)
      else resolve(blob)
    }
    image.onerror = () => finish(new Error('The rendered SVG could not be loaded for bitmap export.'))
    image.onload = () => {
      try {
        const width = image.naturalWidth
        const height = image.naturalHeight
        if (!width || !height) throw new Error('The rendered SVG has no bitmap dimensions.')
        const canvas = document.createElement('canvas')
        canvas.width = width
        canvas.height = height
        const context = canvas.getContext('2d')
        if (!context) throw new Error('A 2D canvas context is unavailable.')
        if (format === 'jpg' || !transparent) {
          context.fillStyle = '#ffffff'
          context.fillRect(0, 0, width, height)
        }
        context.drawImage(image, 0, 0, width, height)
        canvas.toBlob(blob => {
          if (!blob) finish(new Error('The browser could not encode the bitmap.'))
          else finish(null, blob)
        }, format === 'jpg' ? 'image/jpeg' : 'image/png')
      } catch (error) {
        finish(error)
      }
    }
    image.src = svgUrl
  })
}

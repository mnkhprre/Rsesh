export function normalizeSearchText(text) {
  return String(text || '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
}

function defaultT(_key, fallback) {
  return fallback || ''
}

function defaultTNoColon(key, fallback) {
  return defaultT(key, fallback).replace(/[:\s]+$/, '')
}

export function resolvePathPart(part, t = defaultT, tNoColon = defaultTNoColon) {
  if (typeof part === 'string') return part
  const base = part.noColon
    ? tNoColon(part.key, part.fallback)
    : t(part.key, part.fallback, ...(part.args || []))
  return part.suffix ? `${base}${part.suffix}` : base
}

export function resolveMenuPath(parts, t = defaultT, tNoColon = defaultTNoColon) {
  return parts.map(part => resolvePathPart(part, t, tNoColon)).join(' ▸ ')
}

export function resolveLocalizedCommand(cmd, t = defaultT, tNoColon = defaultTNoColon) {
  let label = cmd.label
  if (cmd.labelKey) {
    const base = cmd.labelNoColon
      ? tNoColon(cmd.labelKey, cmd.label)
      : t(cmd.labelKey, cmd.label, ...(cmd.labelArgs || []))
    label = `${cmd.labelPrefix || ''}${base}${cmd.labelSuffix || ''}`
  }

  const menuPath = Array.isArray(cmd.menuPathParts)
    ? resolveMenuPath(cmd.menuPathParts, t, tNoColon)
    : cmd.menuPath

  const oldPaths = []
  const seenOld = new Set()
  if (Array.isArray(cmd.oldPathKeys)) {
    for (const item of cmd.oldPathKeys) {
      const val = typeof item === 'string'
        ? t(item, '')
        : resolvePathPart(item, t, tNoColon)
      if (val && !seenOld.has(val)) {
        seenOld.add(val)
        oldPaths.push(val)
      }
    }
  }
  if (Array.isArray(cmd.oldPaths)) {
    for (const val of cmd.oldPaths) {
      if (val && !seenOld.has(val)) {
        seenOld.add(val)
        oldPaths.push(val)
      }
    }
  }

  const keywords = Array.isArray(cmd.keywords) ? [...cmd.keywords] : []
  if (cmd.keywordsKey) {
    const localizedKw = t(cmd.keywordsKey, '')
    if (localizedKw) {
      for (const word of localizedKw.split(/\s+/)) {
        if (word && !keywords.includes(word)) keywords.push(word)
      }
    }
  }

  return {
    ...cmd,
    label,
    menuPath,
    oldPaths,
    keywords,
    matchedOldPath: '',
  }
}

export function filterLocalizedCommands(commands, query, t = defaultT, tNoColon = defaultTNoColon) {
  const tokens = normalizeSearchText(query).trim().split(/\s+/).filter(Boolean)
  const resolved = commands.map(cmd => resolveLocalizedCommand(cmd, t, tNoColon))
  if (tokens.length === 0) return resolved

  const buckets = [[], [], []]
  for (const cmd of resolved) {
    const normLabel = normalizeSearchText(cmd.label)
    if (tokens.every(tok => normLabel.includes(tok))) {
      buckets[0].push(cmd)
      continue
    }

    const normLabelAndPath = normalizeSearchText(`${cmd.label} ${cmd.menuPath}`)
    if (tokens.every(tok => normLabelAndPath.includes(tok))) {
      buckets[1].push(cmd)
      continue
    }

    const fullHaystack = normalizeSearchText([
      cmd.label,
      cmd.menuPath,
      cmd.shortcut,
      ...cmd.oldPaths,
      ...cmd.keywords,
    ].join(' '))
    if (!tokens.every(tok => fullHaystack.includes(tok))) continue

    const matchedOld = cmd.oldPaths.find(oldPath => {
      const normOld = normalizeSearchText(oldPath)
      return tokens.some(tok => normOld.includes(tok))
    }) || ''
    buckets[2].push({
      ...cmd,
      matchedOldPath: matchedOld,
    })
  }

  return [...buckets[0], ...buckets[1], ...buckets[2]]
}

export function buildMenuGuideRows(specs, t = defaultT, tNoColon = defaultTNoColon) {
  return specs.map(spec => {
    const oldText = spec.oldKey
      ? `${t(spec.oldKey, spec.oldFallback)}${spec.oldSuffix || ''}`
      : spec.oldFallback
    const newBase = Array.isArray(spec.newParts)
      ? resolveMenuPath(spec.newParts, t, tNoColon)
      : t(spec.newKey, spec.newFallback || '')
    const newText = `${newBase}${spec.newSuffix || ''}`
    return [oldText, newText]
  })
}

import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import {
  buildMenuGuideRows,
  filterLocalizedCommands,
  normalizeSearchText,
  resolveLocalizedCommand,
} from './commands-search.mjs'

function loadCommandCatalog() {
  const source = readFileSync(new URL('./commands.js', import.meta.url), 'utf8')
    .replace(/^import\s+.*?from\s+['"][^'"]+['"]\s*$/gm, '')
    .replace(/^export\s+/gm, '')
  return new Function(
    'buildMenuGuideRows',
    'filterLocalizedCommands',
    `${source}\nreturn COMMAND_CATALOG`,
  )(buildMenuGuideRows, filterLocalizedCommands)
}

test('normalizeSearchText folds accents and case', () => {
  assert.equal(normalizeSearchText('Édition ▸ Crénage Réglages'), 'edition ▸ crenage reglages')
})

test('filterLocalizedCommands prioritizes label, then menuPath, then oldPaths with formerly hint', () => {
  const dict = {
    'chrome.menu.format': 'Format',
    'sign.rotate.text': 'Rotation…',
    'menuHistory.signRotation': 'Signes ▸ Rotation',
    'file.documentSettings.text': 'Réglages du document…',
    'chrome.menu.file': 'Fichier',
    'file.documentSettings.keywords': 'orientation marges',
  }
  const t = (key, fallback) => dict[key] ?? fallback
  const tNoColon = (key, fallback) => t(key, fallback).replace(/[:\s]+$/, '')

  const catalog = [
    {
      id: 'file.document_settings',
      label: 'Document Settings…',
      labelKey: 'file.documentSettings.text',
      menuPath: 'File ▸ Document Settings…',
      menuPathParts: [
        { key: 'chrome.menu.file', fallback: 'File' },
        { key: 'file.documentSettings.text', fallback: 'Document Settings…' },
      ],
      shortcut: '',
      oldPaths: ['File ▸ Document Properties'],
      keywords: ['page'],
      keywordsKey: 'file.documentSettings.keywords',
    },
    {
      id: 'format.rotation',
      label: 'Rotation…',
      labelKey: 'sign.rotate.text',
      menuPath: 'Format ▸ Rotation…',
      menuPathParts: [
        { key: 'chrome.menu.format', fallback: 'Format' },
        { key: 'sign.rotate.text', fallback: 'Rotation…' },
      ],
      shortcut: '',
      oldPathKeys: [{ key: 'menuHistory.signRotation', fallback: 'Sign ▸ Rotation' }],
      oldPaths: [],
      keywords: ['angle'],
    },
  ]

  // Accent-insensitive & out-of-order token search matching localized label + keywords
  const docHits = filterLocalizedCommands(catalog, 'reglages marges', t, tNoColon)
  assert.equal(docHits.length, 1)
  assert.equal(docHits[0].id, 'file.document_settings')
  assert.equal(docHits[0].label, 'Réglages du document…')
  assert.equal(docHits[0].menuPath, 'Fichier ▸ Réglages du document…')

  // Search matching old localized path sets matchedOldPath
  const rotHits = filterLocalizedCommands(catalog, 'signes rotation', t, tNoColon)
  assert.equal(rotHits.length, 1)
  assert.equal(rotHits[0].id, 'format.rotation')
  assert.equal(rotHits[0].matchedOldPath, 'Signes ▸ Rotation')

  // Direct label match clears matchedOldPath
  const directRot = filterLocalizedCommands(catalog, 'rotation', t, tNoColon)
  assert.equal(directRot[0].matchedOldPath, '')
})

test('resolveLocalizedCommand and buildMenuGuideRows format localized menu paths', () => {
  const dict = {
    'menuHistory.pagination': 'Fichier ▸ Pagination',
    'chrome.menu.file': 'Fichier',
    'file.documentSettings.text': 'Réglages du document…',
    'file.exportAgain.format.text': 'Exporter à nouveau en {0}',
  }
  const t = (key, fallback, ...args) => {
    const raw = dict[key] ?? fallback
    return raw.replace(/\{(\d+)\}/g, (_, i) => args[Number(i)] ?? '')
  }

  const rows = buildMenuGuideRows([
    {
      oldKey: 'menuHistory.pagination',
      oldFallback: 'File ▸ Pagination',
      newParts: [
        { key: 'chrome.menu.file', fallback: 'File' },
        { key: 'file.documentSettings.text', fallback: 'Document Settings…' },
      ],
    },
  ], t)

  assert.deepEqual(rows, [['Fichier ▸ Pagination', 'Fichier ▸ Réglages du document…']])

  const resolved = resolveLocalizedCommand({
    id: 'file.export_again',
    label: 'Export Again',
    labelKey: 'file.exportAgain.format.text',
    labelArgs: ['PDF'],
    menuPath: 'File ▸ Export Again',
  }, t)
  assert.equal(resolved.label, 'Exporter à nouveau en PDF')
})

test('COMMAND_CATALOG assigns Mod+Shift+F1 to quick_pdf_export and defines four arrow modes', () => {
  const catalog = loadCommandCatalog()
  const byId = new Map(catalog.map((c) => [c.id, c]))
  assert.equal(byId.get('file.quick_pdf_export')?.shortcut, 'Mod+Shift+F1')
  assert.equal(byId.get('file.export_again')?.shortcut, '')
  for (const [id, labelKey] of [
    ['view.arrows.horizontal_ltr', 'arrowMode.mode.horizontal.ltr'],
    ['view.arrows.horizontal_rtl', 'arrowMode.mode.horizontal.rtl'],
    ['view.arrows.vertical_ltr', 'arrowMode.mode.vertical.ltr'],
    ['view.arrows.vertical_rtl', 'arrowMode.mode.vertical.rtl'],
  ]) {
    assert.equal(byId.get(id)?.labelKey, labelKey)
  }
})

<template>
  <div class="sign-editor-backdrop" @click.self="requestClose">
    <section
      ref="editorDialog"
      class="sign-editor"
      role="dialog"
      aria-modal="true"
      aria-labelledby="sign-editor-title"
      tabindex="-1"
      @keydown.esc.stop.prevent="requestClose"
    >
      <header class="sign-editor-header">
        <div>
          <h2 id="sign-editor-title">Sign information editor</h2>
          <span class="sign-editor-status">{{ dirty ? 'Unsaved changes' : 'Saved' }}</span>
        </div>
        <div class="sign-editor-actions">
          <button class="tb" @click="loadXml">Open XML...</button>
          <button class="tb primary" @click="saveXml">Save XML...</button>
          <button class="sign-editor-close" aria-label="Close sign information editor" @click="requestClose">×</button>
        </div>
      </header>

      <p v-if="error" class="sign-editor-error" role="alert">{{ error }}</p>

      <div class="sign-editor-content">
        <section class="sign-editor-main">
          <div class="sign-editor-sign-row">
            <label>
              Code
              <input
                v-model="codeInput"
                list="known-sign-codes"
                autocomplete="off"
                @keydown.enter.prevent="selectCode(codeInput)"
                @change="selectCode(codeInput)"
              />
              <datalist id="known-sign-codes">
                <option v-for="code in codes" :key="code" :value="code" />
              </datalist>
            </label>
            <button class="tb" :disabled="!previousCode" title="Previous sign" @click="navigate(-1)">‹ Previous</button>
            <button class="tb" :disabled="!nextCode" title="Next sign" @click="navigate(1)">Next ›</button>
            <div class="sign-editor-glyph" :title="currentCode">{{ glyphFor(currentCode) }}</div>
            <label class="sign-editor-basic">
              <input
                v-model="currentRecord.alwaysDisplay"
                type="checkbox"
                :disabled="currentRecord.alwaysDisplay && !currentRecord.alwaysDisplayUserDefined"
                @change="updateAlwaysDisplay"
              />
              Basic sign
            </label>
          </div>

          <section class="sign-editor-block">
            <div class="sign-editor-block-title">
              <h3>Transliteration</h3>
              <form class="sign-editor-add-row" @submit.prevent="addTransliteration">
                <input v-model="transliterationInput" aria-label="Transliteration" placeholder="Value" />
                <button class="tb primary" :disabled="!transliterationInput.trim()">Add</button>
              </form>
            </div>
            <div class="sign-editor-table-wrap">
              <table>
                <thead><tr><th>Transliteration</th><th>Type</th><th>Use</th><th></th></tr></thead>
                <tbody>
                  <tr v-for="(item, index) in currentRecord.transliterations" :key="index">
                    <td><input v-model="item.value" aria-label="Transliteration value" :disabled="!item.userDefined" @input="markDirty" /></td>
                    <td>
                      <select v-model="item.type" aria-label="Transliteration type" :disabled="!item.userDefined" @change="markDirty">
                        <option v-for="type in valueTypes" :key="type" :value="type">{{ type }}</option>
                      </select>
                    </td>
                    <td>
                      <select v-model="item.use" aria-label="Transliteration use" :disabled="!item.userDefined" @change="markDirty">
                        <option v-for="use in transliterationUses" :key="use" :value="use">{{ use }}</option>
                      </select>
                    </td>
                    <td><button class="tb danger" :disabled="!item.userDefined" :aria-label="`Remove transliteration ${index + 1}`" @click="removeItem(currentRecord.transliterations, index)">Remove</button></td>
                  </tr>
                  <tr v-if="currentRecord.transliterations.length === 0"><td colspan="4" class="sign-editor-empty">No transliterations</td></tr>
                </tbody>
              </table>
            </div>
          </section>

          <div class="sign-editor-tabs" role="tablist" aria-label="Sign information sections">
            <button
              v-for="tab in tabs"
              :key="tab.id"
              role="tab"
              :aria-selected="activeTab === tab.id"
              :class="{ active: activeTab === tab.id }"
              @click="activeTab = tab.id"
            >{{ tab.label }}</button>
          </div>

          <section v-if="activeTab === 'relationships'" class="sign-editor-tab-content">
            <div class="sign-editor-columns">
              <div class="sign-editor-block">
                <div class="sign-editor-block-title">
                  <h3>Parts</h3>
                  <form class="sign-editor-add-row" @submit.prevent="addPart">
                    <input v-model="partInput" list="known-sign-codes" aria-label="Part sign code" placeholder="Sign code" />
                    <button class="tb primary" :disabled="!partInput.trim()">Add</button>
                  </form>
                </div>
                <ul class="sign-editor-list">
                  <li v-for="(part, index) in currentRecord.parts" :key="index">
                    <input v-model="part.code" list="known-sign-codes" aria-label="Part code" :disabled="!part.userDefined" @change="markDirty" />
                    <button class="tb danger" :disabled="!part.userDefined" @click="removeItem(currentRecord.parts, index)">Remove</button>
                  </li>
                  <li v-if="currentRecord.parts.length === 0" class="sign-editor-empty">No parts</li>
                </ul>
              </div>

              <div class="sign-editor-block">
                <div class="sign-editor-block-title">
                  <h3>Variants</h3>
                  <form class="sign-editor-add-row" @submit.prevent="addVariant">
                    <input v-model="variantInput" list="known-sign-codes" aria-label="Variant base sign code" placeholder="Base sign" />
                    <button class="tb primary" :disabled="!variantInput.trim()">Add</button>
                  </form>
                </div>
                <div class="sign-editor-table-wrap">
                  <table>
                    <thead><tr><th>Base</th><th>Similar</th><th>Degree</th><th></th></tr></thead>
                    <tbody>
                      <tr v-for="(item, index) in currentRecord.variants" :key="index">
                        <td><input v-model="item.baseSign" list="known-sign-codes" aria-label="Variant base sign" :disabled="!item.userDefined" @input="markDirty" /></td>
                        <td class="sign-editor-checkbox"><input v-model="item.isSimilar" type="checkbox" aria-label="Graphically similar" :disabled="!item.userDefined" @change="markDirty" /></td>
                        <td>
                          <select v-model="item.degree" aria-label="Variant degree" :disabled="!item.userDefined" @change="markDirty">
                            <option v-for="degree in variantDegrees" :key="degree" :value="degree">{{ degree }}</option>
                          </select>
                        </td>
                        <td><button class="tb danger" :disabled="!item.userDefined" :aria-label="`Remove variant ${index + 1}`" @click="removeItem(currentRecord.variants, index)">Remove</button></td>
                      </tr>
                      <tr v-if="currentRecord.variants.length === 0"><td colspan="4" class="sign-editor-empty">No variants</td></tr>
                    </tbody>
                  </table>
                </div>
              </div>
            </div>
          </section>

          <section v-else-if="activeTab === 'descriptions'" class="sign-editor-tab-content">
            <div class="sign-editor-description-toolbar">
              <label>Language
                <select
                  :value="currentDescription?.lang || 'en'"
                  :disabled="!currentDescription?.userDefined"
                  @change="updateDescriptionLanguage($event.target.value)"
                >
                  <option v-for="language in languages" :key="language" :value="language">{{ language }}</option>
                </select>
              </label>
              <div class="sign-editor-actions">
                <button class="tb" :disabled="descriptionIndex <= 0" @click="descriptionIndex--">Previous</button>
                <span>{{ currentRecord.descriptions.length ? `${descriptionIndex + 1} / ${currentRecord.descriptions.length}` : 'No descriptions' }}</span>
                <button class="tb" :disabled="descriptionIndex >= currentRecord.descriptions.length - 1" @click="descriptionIndex++">Next</button>
                <button class="tb primary" @click="addDescription">Add</button>
                <button class="tb danger" :disabled="!currentDescription?.userDefined" @click="removeDescription">Remove</button>
              </div>
            </div>
            <label class="sign-editor-description-label" for="sign-description">Sign description (MdC)</label>
            <textarea
              id="sign-description"
              :value="currentDescription?.content || ''"
              :disabled="!currentDescription?.userDefined"
              rows="8"
              placeholder="Description, sign values, bibliography..."
              @input="updateDescription($event.target.value)"
            ></textarea>
          </section>

          <section v-else class="sign-editor-tab-content">
            <div class="sign-editor-tags-layout">
              <div class="sign-editor-block">
                <div class="sign-editor-block-title">
                  <h3>Available tags</h3>
                  <button class="tb" @click="showTagManager = true">Manage tags...</button>
                </div>
                <ul class="sign-editor-list sign-editor-tag-list">
                  <li v-for="tag in availableTags" :key="tag">
                    <span>{{ tag }}</span><button class="tb primary" @click="addTag(tag)">Add</button>
                  </li>
                  <li v-if="availableTags.length === 0" class="sign-editor-empty">No available tags</li>
                </ul>
              </div>
              <div class="sign-editor-block">
                <div class="sign-editor-block-title"><h3>This sign's tags</h3></div>
                <ul class="sign-editor-list sign-editor-tag-list">
                  <li v-for="(tag, index) in currentRecord.tags" :key="`${tag.name}-${index}`">
                    <span>{{ tag.name }}</span><button class="tb danger" :disabled="!tag.userDefined" @click="removeItem(currentRecord.tags, index)">Remove</button>
                  </li>
                  <li v-if="currentRecord.tags.length === 0" class="sign-editor-empty">No tags assigned</li>
                </ul>
              </div>
            </div>
            <div class="sign-editor-copy-tags">
              <button class="tb" :disabled="!previousCode" @click="copyPreviousSignTags">Copy Previous Sign Tags</button>
            </div>
          </section>
        </section>
      </div>

      <footer class="sign-editor-footer">
        <span>{{ currentCode || 'No known signs loaded' }}</span>
        <div class="sign-editor-actions">
          <button class="tb" @click="resetEdits">Reset editor data</button>
          <button class="tb" @click="requestClose">Close</button>
        </div>
      </footer>

      <div v-if="showTagManager" class="sign-editor-manager-backdrop" @click.self="showTagManager = false">
        <section class="sign-editor-manager" role="dialog" aria-modal="true" aria-labelledby="tag-manager-title" @keydown.esc.stop.prevent="showTagManager = false">
          <header class="sign-editor-manager-header">
            <h3 id="tag-manager-title">Tag editor</h3>
            <button class="sign-editor-close" aria-label="Close tag editor" @click="showTagManager = false">×</button>
          </header>
          <div class="sign-editor-manager-content">
            <section class="sign-editor-block">
              <h4>Tags</h4>
              <form class="sign-editor-add-row" @submit.prevent="addTagCategory">
                <input v-model="tagInput" aria-label="New tag" placeholder="New tag name" />
                <button class="tb primary" :disabled="!tagInput.trim()">Add tag</button>
              </form>
              <ul class="sign-editor-list">
                <li v-for="tag in state.tags" :key="tag.name" :class="{ selected: selectedTag === tag.name }">
                  <button class="sign-editor-select-tag" @click="selectedTag = tag.name">{{ tag.name }}</button>
                  <button class="tb danger" :disabled="!tag.userDefined || isTagUsed(tag.name)" :title="!tag.userDefined ? 'System tag categories cannot be removed' : isTagUsed(tag.name) ? 'Remove this tag from signs before deleting it' : 'Remove tag'" @click="removeTagCategory(tag.name)">Remove</button>
                </li>
              </ul>
            </section>
            <section class="sign-editor-block">
              <h4>Labels{{ selectedTag ? `: ${selectedTag}` : '' }}</h4>
              <form class="sign-editor-add-row" @submit.prevent="addTagLabel">
                <select v-model="labelLanguage" aria-label="Label language">
                  <option v-for="language in languages" :key="language" :value="language">{{ language }}</option>
                </select>
                <input v-model="labelInput" aria-label="Tag label" placeholder="Label" />
                <button class="tb primary" :disabled="!selectedTag || !labelInput.trim()">Add label</button>
              </form>
              <div class="sign-editor-table-wrap">
                <table>
                  <thead><tr><th>Language</th><th>Label</th><th></th></tr></thead>
                  <tbody>
                    <tr v-for="(label, index) in selectedTagInfo?.labels || []" :key="index">
                      <td><select v-model="label.lang" aria-label="Label language" :disabled="!label.userDefined" @change="markDirty"><option v-for="language in languages" :key="language" :value="language">{{ language }}</option></select></td>
                      <td><input v-model="label.label" aria-label="Label text" :disabled="!label.userDefined" @input="markDirty" /></td>
                      <td><button class="tb danger" :disabled="!label.userDefined" @click="removeTagLabel(index)">Remove</button></td>
                    </tr>
                    <tr v-if="!selectedTagInfo?.labels.length"><td colspan="3" class="sign-editor-empty">No labels</td></tr>
                  </tbody>
                </table>
              </div>
            </section>
          </div>
        </section>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, nextTick, onMounted, ref, watch } from 'vue'

const props = defineProps({
  signCodes: { type: Array, default: () => [] },
  signs: { type: Array, default: () => [] },
})
const emit = defineEmits(['close'])

const storageKey = 'jsesh_sign_info_editor_v1'
const editorDialog = ref(null)
const languages = ['en', 'ar', 'de', 'es', 'fr', 'he', 'it', 'nl', 'ru']
const valueTypes = ['phonogram', 'ideogram', 'abbreviation', 'typical']
const transliterationUses = ['keyboard', 'palette', 'informative']
const variantDegrees = ['full', 'partial', 'other', 'unspecified', 'no']
const tabs = [
  { id: 'relationships', label: 'Relationships' },
  { id: 'descriptions', label: 'Description' },
  { id: 'tags', label: 'Tags' },
]

const codes = computed(() => [...new Set(
  [...(props.signCodes.length ? props.signCodes : props.signs.map(sign => sign.code)), ...Object.keys(state.value.signs)]
    .filter(code => typeof code === 'string' && code.length > 0),
)].sort((left, right) => left.localeCompare(right, undefined, { numeric: true, sensitivity: 'base' })))
const emptyRecord = () => ({
  alwaysDisplay: false,
  alwaysDisplayUserDefined: false,
  transliterations: [],
  parts: [],
  variants: [],
  descriptions: [],
  tags: [],
})
const state = ref({ signs: {}, tags: [] })
const baseState = ref({ signs: {}, tags: [] })
const selectedCode = ref('')
const codeInput = ref('')
const activeTab = ref('relationships')
const dirty = ref(false)
const error = ref('')
const showTagManager = ref(false)
const transliterationInput = ref('')
const partInput = ref('')
const variantInput = ref('')
const descriptionIndex = ref(-1)
const tagInput = ref('')
const selectedTag = ref('')
const labelLanguage = ref('en')
const labelInput = ref('')

const currentCode = computed(() => selectedCode.value)
const currentRecord = computed(() => state.value.signs[currentCode.value] || emptyRecord())
const currentDescription = computed(() => currentRecord.value.descriptions[descriptionIndex.value] || null)
const currentIndex = computed(() => codes.value.indexOf(currentCode.value))
const previousCode = computed(() => currentIndex.value > 0 ? codes.value[currentIndex.value - 1] : '')
const nextCode = computed(() => currentIndex.value >= 0 && currentIndex.value < codes.value.length - 1 ? codes.value[currentIndex.value + 1] : '')
const selectedTagInfo = computed(() => state.value.tags.find(tag => tag.name === selectedTag.value) || null)

const familyTags = computed(() => {
  const family = currentCode.value.match(/^[A-Z]+/)?.[0] || ''
  return new Set(Object.entries(state.value.signs)
    .filter(([code]) => code.toUpperCase().startsWith(family))
    .flatMap(([, record]) => record.tags.map(tag => tag.name)))
})
const availableTags = computed(() => {
  const assigned = new Set(currentRecord.value.tags.map(tag => tag.name))
  const available = state.value.tags.map(tag => tag.name).filter(tag => !assigned.has(tag))
  return available.sort((left, right) =>
    Number(familyTags.value.has(right)) - Number(familyTags.value.has(left)) || left.localeCompare(right))
})

const makeRecord = (source, defaultUserDefined = false) => {
  const record = emptyRecord()
  if (!source || typeof source !== 'object' || Array.isArray(source)) return record
  record.alwaysDisplay = source.alwaysDisplay === true
  record.alwaysDisplayUserDefined = source.alwaysDisplayUserDefined === true
  record.transliterations = Array.isArray(source.transliterations)
    ? source.transliterations.map(item => ({
      value: String(item?.value || ''),
      type: valueTypes.includes(item?.type) ? item.type : 'phonogram',
      use: transliterationUses.includes(item?.use) ? item.use : 'palette',
      userDefined: item?.userDefined === true || defaultUserDefined,
    }))
    : []
  record.parts = Array.isArray(source.parts)
    ? source.parts.map(item => ({
      code: String(typeof item === 'string' ? item : item?.code || ''),
      userDefined: (typeof item === 'object' && item?.userDefined === true) || defaultUserDefined,
    }))
    : []
  record.variants = Array.isArray(source.variants)
    ? source.variants.map(item => ({
      baseSign: String(item?.baseSign || ''),
      isSimilar: item?.isSimilar === true,
      degree: variantDegrees.includes(item?.degree) ? item.degree : 'unspecified',
      userDefined: item?.userDefined === true || defaultUserDefined,
    }))
    : []
  record.descriptions = Array.isArray(source.descriptions)
    ? source.descriptions.map(item => ({
      lang: languages.includes(item?.lang) ? item.lang : 'en',
      content: String(item?.content || ''),
      userDefined: item?.userDefined === true || defaultUserDefined,
    }))
    : []
  record.tags = Array.isArray(source.tags)
    ? source.tags.map(item => ({
      name: String(typeof item === 'string' ? item : item?.name || ''),
      userDefined: (typeof item === 'object' && item?.userDefined === true) || defaultUserDefined,
    }))
    : []
  return record
}

const userState = () => ({
  signs: Object.fromEntries(Object.entries(state.value.signs).flatMap(([code, source]) => {
    const record = makeRecord(source)
    record.transliterations = record.transliterations.filter(item => item.userDefined)
    record.parts = record.parts.filter(item => item.userDefined)
    record.variants = record.variants.filter(item => item.userDefined)
    record.descriptions = record.descriptions.filter(item => item.userDefined)
    record.tags = record.tags.filter(item => item.userDefined)
    if (!record.alwaysDisplayUserDefined && !record.transliterations.length && !record.parts.length
      && !record.variants.length && !record.descriptions.length && !record.tags.length) return []
    return [[code, record]]
  })),
  tags: state.value.tags.flatMap(tag => {
    const userTag = {
      name: tag.name,
      userDefined: tag.userDefined,
      labels: tag.labels.filter(label => label.userDefined),
    }
    return userTag.userDefined || userTag.labels.length ? [userTag] : []
  }),
})

const cloneState = source => ({
  signs: Object.fromEntries(Object.entries(source.signs).map(([code, record]) => [code, makeRecord(record)])),
  tags: source.tags.map(tag => ({
    name: tag.name,
    userDefined: tag.userDefined === true,
    labels: tag.labels.map(label => ({ ...label })),
  })),
})

const mergeStates = (base, user) => {
  const merged = cloneState(base)
  for (const [code, userRecord] of Object.entries(user.signs)) {
    const target = merged.signs[code] || emptyRecord()
    const changes = makeRecord(userRecord, true)
    if (changes.alwaysDisplayUserDefined) {
      target.alwaysDisplay = changes.alwaysDisplay
      target.alwaysDisplayUserDefined = true
    }
    for (const key of ['transliterations', 'parts', 'variants', 'descriptions', 'tags']) {
      target[key].push(...changes[key].filter(item => item.userDefined))
    }
    merged.signs[code] = target
  }
  for (const userTag of user.tags) {
    let target = merged.tags.find(tag => tag.name === userTag.name)
    if (!target) {
      target = { name: userTag.name, userDefined: false, labels: [] }
      merged.tags.push(target)
    }
    if (userTag.userDefined) target.userDefined = true
    target.labels.push(...userTag.labels.filter(label => label.userDefined))
  }
  merged.tags.sort((left, right) => left.name.localeCompare(right.name))
  return merged
}

const persist = () => {
  try {
    localStorage.setItem(storageKey, JSON.stringify({ ...userState(), isDirty: dirty.value }))
    error.value = ''
  } catch (reason) {
    console.error('Unable to persist sign editor data:', reason)
    error.value = 'Sign editor changes could not be saved to application storage.'
  }
}

const markDirty = () => {
  dirty.value = true
  persist()
}

const ensureRecord = code => {
  if (code && !state.value.signs[code]) state.value.signs[code] = emptyRecord()
}

const selectCode = code => {
  if (!codes.value.includes(code)) {
    error.value = `Unknown sign code: ${code}`
    codeInput.value = currentCode.value
    return
  }
  selectedCode.value = code
  codeInput.value = code
  ensureRecord(code)
  descriptionIndex.value = state.value.signs[code].descriptions.length ? 0 : -1
  error.value = ''
}

const navigate = delta => {
  const index = currentIndex.value + delta
  if (index >= 0 && index < codes.value.length) selectCode(codes.value[index])
}

const addTransliteration = () => {
  const value = transliterationInput.value.trim()
  if (!value) return
  currentRecord.value.transliterations.push({ value, type: 'phonogram', use: 'palette', userDefined: true })
  transliterationInput.value = ''
  markDirty()
}

const addPart = () => {
  const code = partInput.value.trim()
  if (!code) return
  currentRecord.value.parts.push({ code, userDefined: true })
  partInput.value = ''
  markDirty()
}

const addVariant = () => {
  const baseSign = variantInput.value.trim()
  if (!baseSign) return
  currentRecord.value.variants.push({ baseSign, isSimilar: true, degree: 'unspecified', userDefined: true })
  variantInput.value = ''
  markDirty()
}

const addDescription = () => {
  currentRecord.value.descriptions.push({ lang: 'en', content: '', userDefined: true })
  descriptionIndex.value = currentRecord.value.descriptions.length - 1
  markDirty()
}

const removeDescription = () => {
  if (!currentDescription.value || !window.confirm('Really remove this description?')) return
  currentRecord.value.descriptions.splice(descriptionIndex.value, 1)
  descriptionIndex.value = Math.min(descriptionIndex.value, currentRecord.value.descriptions.length - 1)
  markDirty()
}

const updateDescription = content => {
  if (!currentDescription.value) return
  currentDescription.value.content = content
  markDirty()
}

const updateDescriptionLanguage = lang => {
  if (!currentDescription.value) return
  currentDescription.value.lang = lang
  markDirty()
}

const removeItem = (list, index) => {
  list.splice(index, 1)
  markDirty()
}

const updateAlwaysDisplay = () => {
  currentRecord.value.alwaysDisplayUserDefined = true
  markDirty()
}

const addTag = tag => {
  if (!currentRecord.value.tags.some(item => item.name === tag)) {
    currentRecord.value.tags.push({ name: tag, userDefined: true })
    markDirty()
  }
}

const removeTagCategory = tag => {
  if (!state.value.tags.find(item => item.name === tag)?.userDefined || isTagUsed(tag)) return
  state.value.tags = state.value.tags.filter(item => item.name !== tag)
  if (selectedTag.value === tag) selectedTag.value = ''
  markDirty()
}

const addTagCategory = () => {
  const name = tagInput.value.trim()
  if (!name || state.value.tags.some(tag => tag.name === name)) return
  state.value.tags.push({ name, userDefined: true, labels: [] })
  state.value.tags.sort((left, right) => left.name.localeCompare(right.name))
  selectedTag.value = name
  tagInput.value = ''
  markDirty()
}

const isTagUsed = tag => Object.values(state.value.signs).some(record => record.tags.some(item => item.name === tag))

const addTagLabel = () => {
  const label = labelInput.value.trim()
  if (!selectedTagInfo.value || !label) return
  selectedTagInfo.value.labels.push({ lang: labelLanguage.value, label, userDefined: true })
  labelInput.value = ''
  markDirty()
}

const removeTagLabel = index => {
  selectedTagInfo.value?.labels.splice(index, 1)
  markDirty()
}

const copyPreviousSignTags = () => {
  const index = currentIndex.value
  if (index <= 0) return
  const previous = state.value.signs[codes.value[index - 1]]
  if (!previous) return
  currentRecord.value.tags = previous.tags.map(tag => ({ name: tag.name, userDefined: true }))
  markDirty()
}

const glyphFor = code => props.signs.find(sign => sign.code === code)?.unicode || code || '—'

const escapeXml = value => String(value)
  .replaceAll('&', '&amp;')
  .replaceAll('<', '&lt;')
  .replaceAll('>', '&gt;')
  .replaceAll('"', '&quot;')
  .replaceAll("'", '&apos;')

const xmlElement = (name, attributes, content = '') => {
  const serializedAttributes = Object.entries(attributes)
    .filter(([, value]) => value !== undefined && value !== null && value !== '')
    .map(([key, value]) => ` ${key}="${escapeXml(value)}"`).join('')
  return content
    ? `<${name}${serializedAttributes}>${escapeXml(content)}</${name}>`
    : `<${name}${serializedAttributes}/>`
}

const toXml = () => {
  const lines = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<!DOCTYPE signs PUBLIC "-//ORG/QENHERKHOPESHEF//DTD SIGNDESCRIPTION 1.0" "sign_description.dtd">',
    '<signs>',
  ]
  for (const code of codes.value) {
    const record = state.value.signs[code]
    if (!record) continue
    const transliterations = record.transliterations.filter(item => item.userDefined)
    const parts = record.parts.filter(item => item.userDefined)
    const variants = record.variants.filter(item => item.userDefined)
    const descriptions = record.descriptions.filter(item => item.userDefined)
    const tags = record.tags.filter(item => item.userDefined)
    const alwaysDisplay = record.alwaysDisplay && record.alwaysDisplayUserDefined
    const hasProperties = alwaysDisplay || transliterations.length || parts.length
      || variants.length || descriptions.length || tags.length
    if (!hasProperties) continue
    const attributes = { sign: code }
    if (alwaysDisplay) attributes.alwaysDisplay = 'y'
    lines.push(`  <sign${Object.entries(attributes).map(([key, value]) => ` ${key}="${escapeXml(value)}"`).join('')}>`)
    for (const item of transliterations) {
      lines.push(`    ${xmlElement('hasTransliteration', { sign: code, transliteration: item.value, type: item.type, use: item.use })}`)
    }
    for (const part of parts) {
      lines.push(`    ${xmlElement('contains', { sign: code, partCode: part.code })}`)
    }
    for (const item of variants) {
      lines.push(`    ${xmlElement('variantOf', { sign: code, baseSign: item.baseSign, isSimilar: item.isSimilar ? 'y' : 'n', linguistic: item.degree })}`)
    }
    for (const item of descriptions) {
      lines.push(`    ${xmlElement('signDescription', { sign: code, lang: item.lang }, item.content)}`)
    }
    for (const tag of tags) {
      lines.push(`    ${xmlElement('hasTag', { sign: code, tag: tag.name })}`)
    }
    lines.push('  </sign>')
  }
  for (const tag of state.value.tags) {
    if (tag.userDefined) lines.push(`  ${xmlElement('tagCategory', { tag: tag.name })}`)
    for (const label of tag.labels.filter(item => item.userDefined)) {
      lines.push(`  ${xmlElement('tagLabel', { tag: tag.name, lang: label.lang, label: label.label })}`)
    }
  }
  lines.push('</signs>', '')
  return lines.join('\n')
}

const parseXml = (text, userDefined = true) => {
  const document = new DOMParser().parseFromString(text, 'application/xml')
  const parseError = document.querySelector('parsererror')
  if (parseError) throw new Error(parseError.textContent || 'Invalid XML')
  if (document.documentElement?.tagName !== 'signs') throw new Error('Expected a <signs> root element.')

  const imported = { signs: {}, tags: [] }
  const getImportedRecord = code => {
    if (!code) throw new Error('A sign entry is missing its sign code.')
    if (!imported.signs[code]) imported.signs[code] = emptyRecord()
    return imported.signs[code]
  }
  const getImportedTag = name => {
    if (!name) throw new Error('A tag entry is missing its tag name.')
    let tag = imported.tags.find(item => item.name === name)
    if (!tag) {
      tag = { name, userDefined: false, labels: [] }
      imported.tags.push(tag)
    }
    if (userDefined) tag.userDefined = true
    return tag
  }

  for (const element of document.documentElement.children) {
    if (element.tagName === 'tagCategory') {
      getImportedTag(element.getAttribute('tag'))
      continue
    }
    if (element.tagName === 'tagLabel') {
      const tag = getImportedTag(element.getAttribute('tag'))
      tag.labels.push({
        lang: languages.includes(element.getAttribute('lang')) ? element.getAttribute('lang') : 'en',
        label: element.getAttribute('label') || '',
        userDefined,
      })
      continue
    }
    if (element.tagName !== 'sign') throw new Error(`Unsupported sign description element: ${element.tagName}`)
    const code = element.getAttribute('sign')
    const record = getImportedRecord(code)
    const alwaysDisplay = element.getAttribute('alwaysDisplay')
    if (alwaysDisplay === 'y') {
      record.alwaysDisplay = true
      record.alwaysDisplayUserDefined = userDefined
    }

    for (const property of element.children) {
      switch (property.tagName) {
        case 'hasTransliteration':
          record.transliterations.push({
            value: property.getAttribute('transliteration') || '',
            type: valueTypes.includes(property.getAttribute('type')) ? property.getAttribute('type') : 'phonogram',
            use: transliterationUses.includes(property.getAttribute('use')) ? property.getAttribute('use') : 'palette',
            userDefined,
          })
          break
        case 'contains':
          record.parts.push({ code: property.getAttribute('partCode') || '', userDefined })
          break
        case 'variantOf':
          record.variants.push({
            baseSign: property.getAttribute('baseSign') || '',
            isSimilar: property.getAttribute('isSimilar') === 'y',
            degree: variantDegrees.includes(property.getAttribute('linguistic')) ? property.getAttribute('linguistic') : 'unspecified',
            userDefined,
          })
          break
        case 'signDescription':
          record.descriptions.push({
            lang: languages.includes(property.getAttribute('lang')) ? property.getAttribute('lang') : 'en',
            content: property.textContent || '',
            userDefined,
          })
          break
        case 'hasTag':
          record.tags.push({ name: property.getAttribute('tag') || '', userDefined })
          getImportedTag(property.getAttribute('tag'))
          break
        default:
          throw new Error(`Unsupported sign property: ${property.tagName}`)
      }
    }
  }
  imported.tags.sort((left, right) => left.name.localeCompare(right.name))
  return imported
}

const loadXml = async () => {
  try {
    let text
    if (window.__TAURI_INTERNALS__) {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const { readTextFile } = await import('@tauri-apps/plugin-fs')
      const path = await open({ multiple: false, filters: [{ name: 'Sign description XML', extensions: ['xml'] }] })
      if (!path) return
      text = await readTextFile(path)
    } else {
      const file = await new Promise(resolve => {
        const input = document.createElement('input')
        input.type = 'file'
        input.accept = '.xml,application/xml,text/xml'
        input.onchange = () => resolve(input.files?.[0] || null)
        input.click()
      })
      if (!file) return
      text = await file.text()
    }
    if (dirty.value && !window.confirm('Discard the current unsaved changes and open this file?')) return
    state.value = mergeStates(baseState.value, parseXml(text))
    dirty.value = false
    persist()
    selectCode(codes.value[0] || '')
    error.value = ''
  } catch (reason) {
    console.error('Unable to open sign description XML:', reason)
    error.value = `Could not open sign description XML: ${reason instanceof Error ? reason.message : String(reason)}`
  }
}

const saveXml = async () => {
  try {
    const text = toXml()
    if (window.__TAURI_INTERNALS__) {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { writeTextFile } = await import('@tauri-apps/plugin-fs')
      const path = await save({ defaultPath: 'sign-description.xml', filters: [{ name: 'Sign description XML', extensions: ['xml'] }] })
      if (!path) return
      await writeTextFile(path, text)
    } else {
      const url = URL.createObjectURL(new Blob([text], { type: 'application/xml;charset=utf-8' }))
      const anchor = document.createElement('a')
      anchor.href = url
      anchor.download = 'sign-description.xml'
      anchor.click()
      URL.revokeObjectURL(url)
    }
    dirty.value = false
    persist()
    error.value = ''
  } catch (reason) {
    console.error('Unable to save sign description XML:', reason)
    error.value = `Could not save sign description XML: ${reason instanceof Error ? reason.message : String(reason)}`
  }
}

const resetEdits = () => {
  if (!window.confirm('Clear the locally stored sign editor data?')) return
  state.value = cloneState(baseState.value)
  dirty.value = true
  descriptionIndex.value = -1
  persist()
}

const requestClose = () => {
  if (dirty.value && !window.confirm('Close the editor with changes not saved to XML?')) return
  emit('close')
}

onMounted(async () => {
  await nextTick()
  editorDialog.value?.focus()
  try {
    if (window.__TAURI_INTERNALS__) {
      const { invoke } = await import('@tauri-apps/api/core')
      const systemXml = await invoke('get_system_sign_descriptions_xml')
      baseState.value = parseXml(systemXml, false)
    }
    const saved = localStorage.getItem(storageKey)
    if (saved) {
      const parsed = JSON.parse(saved)
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) throw new Error('Stored editor data must be an object.')
      const user = {
        signs: Object.fromEntries(Object.entries(parsed.signs || {}).map(([code, record]) => [code, makeRecord(record, true)])),
        tags: Array.isArray(parsed.tags)
          ? parsed.tags.filter(tag => tag && typeof tag.name === 'string').map(tag => ({
            name: tag.name,
            userDefined: tag.userDefined !== false,
            labels: Array.isArray(tag.labels) ? tag.labels.map(label => ({
              lang: languages.includes(label?.lang) ? label.lang : 'en',
              label: String(label?.label || ''),
              userDefined: label?.userDefined !== false,
            })) : [],
          }))
          : [],
      }
      state.value = mergeStates(baseState.value, user)
      dirty.value = typeof parsed.isDirty === 'boolean'
        ? parsed.isDirty
        : Object.keys(user.signs).length > 0 || user.tags.length > 0
    } else {
      state.value = cloneState(baseState.value)
    }
  } catch (reason) {
    console.error('Unable to load sign editor data:', reason)
    error.value = `Sign editor data could not be loaded: ${reason instanceof Error ? reason.message : String(reason)}`
  }
  if (codes.value.length) selectCode(codes.value[0])
})

watch(codes, available => {
  if (!available.length) {
    selectedCode.value = ''
    codeInput.value = ''
  } else if (!available.includes(selectedCode.value)) {
    selectCode(available[0])
  }
})

watch(selectedTag, tag => {
  if (tag && !state.value.tags.some(item => item.name === tag)) selectedTag.value = ''
})
</script>

<style scoped>
.sign-editor-backdrop {
  position: fixed;
  inset: 0;
  z-index: 1200;
  display: grid;
  place-items: center;
  padding: 18px;
  background: rgba(15, 23, 42, .55);
}
.sign-editor, .sign-editor-manager {
  color: #172033;
  background: #fff;
  border: 1px solid #cbd5e1;
  border-radius: 12px;
  box-shadow: 0 24px 70px rgba(0, 0, 0, .28);
}
.sign-editor {
  display: flex;
  flex-direction: column;
  width: min(1120px, 96vw);
  max-height: 94vh;
  overflow: hidden;
}
.sign-editor-header, .sign-editor-footer, .sign-editor-manager-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 16px;
  border-bottom: 1px solid #dbe2ea;
}
.sign-editor-header h2, .sign-editor-manager-header h3 {
  margin: 0;
  font-size: 18px;
}
.sign-editor-status { color: #64748b; font-size: 12px; }
.sign-editor-actions { display: flex; align-items: center; gap: 8px; }
.sign-editor-close {
  border: 0;
  padding: 2px 8px;
  color: inherit;
  background: transparent;
  font-size: 24px;
  cursor: pointer;
}
.sign-editor-content { overflow: auto; padding: 14px 16px; }
.sign-editor-main { display: flex; flex-direction: column; gap: 12px; }
.sign-editor-sign-row {
  display: flex;
  align-items: end;
  gap: 9px;
  flex-wrap: wrap;
}
.sign-editor-sign-row label, .sign-editor-description-toolbar label {
  display: grid;
  gap: 4px;
  color: #475569;
  font-size: 12px;
}
.sign-editor-sign-row input[list] { width: 110px; }
.sign-editor-glyph {
  display: grid;
  place-items: center;
  min-width: 70px;
  height: 54px;
  border: 1px solid #dbe2ea;
  border-radius: 7px;
  color: #263248;
  font-size: 22px;
  background: #f8fafc;
}
.sign-editor-basic { display: flex !important; align-items: center; padding-bottom: 8px; color: #172033 !important; font-size: 14px !important; }
.sign-editor-block { min-width: 0; border: 1px solid #dbe2ea; border-radius: 8px; background: #fff; }
.sign-editor-block-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 10px;
  border-bottom: 1px solid #e2e8f0;
}
.sign-editor-block-title h3, .sign-editor-block h4 { margin: 0; font-size: 14px; }
.sign-editor-add-row { display: flex; gap: 6px; min-width: 0; }
.sign-editor-add-row input { min-width: 80px; }
.sign-editor-table-wrap { max-width: 100%; overflow: auto; }
.sign-editor table { width: 100%; border-collapse: collapse; }
.sign-editor th, .sign-editor td { padding: 5px 7px; border-bottom: 1px solid #edf1f5; text-align: left; }
.sign-editor th { color: #64748b; font-size: 11px; font-weight: 600; }
.sign-editor td input, .sign-editor td select { width: 100%; min-width: 65px; }
.sign-editor-checkbox { text-align: center !important; }
.sign-editor-checkbox input { width: auto !important; }
.sign-editor-empty { padding: 14px !important; color: #64748b; text-align: center !important; }
.sign-editor-tabs { display: flex; border-bottom: 1px solid #cbd5e1; }
.sign-editor-tabs button {
  border: 0;
  border-bottom: 2px solid transparent;
  padding: 9px 14px;
  color: #475569;
  background: transparent;
  cursor: pointer;
}
.sign-editor-tabs button.active { border-bottom-color: #2563eb; color: #1d4ed8; font-weight: 600; }
.sign-editor-tab-content { min-height: 240px; padding: 4px 0; }
.sign-editor-columns, .sign-editor-tags-layout { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
.sign-editor-list { display: grid; gap: 5px; max-height: 270px; margin: 0; padding: 8px; overflow: auto; list-style: none; }
.sign-editor-list li { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.sign-editor-list li.selected { background: #eff6ff; }
.sign-editor-list li input { flex: 1; min-width: 80px; }
.sign-editor-tag-list { min-height: 130px; }
.sign-editor-copy-tags { display: flex; justify-content: center; padding: 10px; }
.sign-editor-description-toolbar { display: flex; justify-content: space-between; align-items: end; gap: 10px; margin: 8px 0 12px; }
.sign-editor-description-label { display: block; margin-bottom: 5px; color: #475569; font-size: 12px; }
.sign-editor textarea { width: 100%; min-height: 220px; resize: vertical; font: inherit; }
.sign-editor input, .sign-editor select, .sign-editor textarea, .sign-editor-manager input, .sign-editor-manager select {
  box-sizing: border-box;
  border: 1px solid #cbd5e1;
  border-radius: 5px;
  padding: 6px 8px;
  color: #172033;
  background: #fff;
}
.sign-editor-footer { border-top: 1px solid #dbe2ea; border-bottom: 0; color: #64748b; font-size: 12px; }
.sign-editor-error { margin: 0; padding: 8px 16px; color: #991b1b; background: #fef2f2; }
.danger { color: #991b1b !important; }
.sign-editor-manager-backdrop { position: absolute; inset: 0; z-index: 2; display: grid; place-items: center; padding: 14px; background: rgba(15, 23, 42, .42); }
.sign-editor-manager { display: flex; flex-direction: column; width: min(840px, 94vw); max-height: 85vh; overflow: hidden; }
.sign-editor-manager-content { display: grid; grid-template-columns: minmax(180px, .7fr) minmax(0, 1.3fr); gap: 12px; padding: 12px; overflow: auto; }
.sign-editor-manager .sign-editor-block { padding-bottom: 5px; }
.sign-editor-manager .sign-editor-block h4 { padding: 8px; }
.sign-editor-manager .sign-editor-add-row { padding: 0 8px 8px; }
.sign-editor-manager .sign-editor-list { max-height: 320px; }
.sign-editor-select-tag { flex: 1; border: 0; padding: 7px; color: inherit; text-align: left; background: transparent; cursor: pointer; }
.sign-editor button:disabled { opacity: .48; cursor: not-allowed; }
.theme-dark .sign-editor, .theme-dark .sign-editor-manager { color: #e2e8f0; border-color: #475569; background: #1e293b; }
.theme-dark .sign-editor-block, .theme-dark .sign-editor-glyph { color: #e2e8f0; border-color: #475569; background: #253449; }
.theme-dark .sign-editor input, .theme-dark .sign-editor select, .theme-dark .sign-editor textarea,
.theme-dark .sign-editor-manager input, .theme-dark .sign-editor-manager select { color: #e2e8f0; border-color: #475569; background: #0f172a; }
.theme-dark .sign-editor-header, .theme-dark .sign-editor-footer, .theme-dark .sign-editor-manager-header,
.theme-dark .sign-editor-block-title, .theme-dark .sign-editor-tabs { border-color: #475569; }
.theme-dark .sign-editor-empty, .theme-dark .sign-editor-status { color: #94a3b8; }
@media (max-width: 760px) {
  .sign-editor-backdrop { padding: 6px; }
  .sign-editor { width: 100%; max-height: 98vh; }
  .sign-editor-columns, .sign-editor-tags-layout, .sign-editor-manager-content { grid-template-columns: 1fr; }
  .sign-editor-description-toolbar { align-items: start; flex-direction: column; }
  .sign-editor-description-toolbar .sign-editor-actions { flex-wrap: wrap; }
}
</style>

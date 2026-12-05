/**
 * Hybrid Tauri 2 IPC Bridge.
 *
 * When running inside the native Rust + Tauri 2 shell (`window.__TAURI_INTERNALS__`),
 * commands invoke the Rust backend in `src-tauri/src/commands.rs`.
 * When running in a browser preview (Vite / AI Studio), commands fall back
 * transparently to `@jsesh/core` and the Vite static asset endpoints.
 */

import { parseMdc, parseMdcAst, stripJSeshHeader, toMdc } from "@jsesh/core";
import { renderMdc } from "@jsesh/elements";

export interface RuntimeInfo {
  backend: "tauri-rust" | "web-preview";
  version: string;
  os: string;
  arch: string;
  mdcEngine: string;
}

export interface ParseResult {
  ok: boolean;
  engine: "rust-mdc" | "ts-core";
  ast: unknown | null;
  error: string | null;
}

export interface ModelBuildResult {
  ok: boolean;
  engine: "rust-mdc" | "ts-core";
  model: unknown | null;
  canonicalMdc: string | null;
  error: string | null;
}

export interface SvgRenderOptions {
  direction?: "ltr" | "rtl";
  orientation?: "horizontal" | "vertical";
  cadratHeight?: number;
  background?: boolean;
}

export interface SvgRenderResult {
  svg: string;
  engine: "rust-svg" | "ts-elements";
  width?: number;
  height?: number;
}

export interface GlyDocument {
  headers: Record<string, string>;
  mdc: string;
}

interface TauriInternals {
  invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
  transformCallback?: (callback: (payload: unknown) => void, once?: boolean) => number;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: TauriInternals;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && typeof window.__TAURI_INTERNALS__?.invoke === "function";
}

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const internals = window.__TAURI_INTERNALS__;
  if (!internals) throw new Error("Tauri runtime is not available");
  return internals.invoke<T>(cmd, args);
}

export async function getRuntimeInfo(): Promise<RuntimeInfo> {
  if (isTauriRuntime()) {
    return tauriInvoke<RuntimeInfo>("runtime_info");
  }
  return {
    backend: "web-preview",
    version: "0.5.0",
    os: "browser",
    arch: "wasm/js",
    mdcEngine: "@jsesh/core (TS fallback)",
  };
}

export async function parseMdcBridge(input: string): Promise<ParseResult> {
  if (isTauriRuntime()) {
    try {
      const res = await tauriInvoke<{ ok: boolean; ast: unknown | null; error: string | null }>("parse_mdc", {
        input,
      });
      return { ok: res.ok, engine: "rust-mdc", ast: res.ast, error: res.error };
    } catch (err) {
      return { ok: false, engine: "rust-mdc", ast: null, error: String(err) };
    }
  }
  try {
    const ast = parseMdcAst(stripJSeshHeader(input).body);
    return { ok: true, engine: "ts-core", ast, error: null };
  } catch (err) {
    return { ok: false, engine: "ts-core", ast: null, error: err instanceof Error ? err.message : String(err) };
  }
}

export async function buildModelBridge(input: string): Promise<ModelBuildResult> {
  if (isTauriRuntime()) {
    try {
      const res = await tauriInvoke<{
        ok: boolean;
        model: unknown | null;
        canonicalMdc: string | null;
        error: string | null;
      }>("build_mdc_model", { input });
      return {
        ok: res.ok,
        engine: "rust-mdc",
        model: res.model,
        canonicalMdc: res.canonicalMdc,
        error: res.error,
      };
    } catch (err) {
      return { ok: false, engine: "rust-mdc", model: null, canonicalMdc: null, error: String(err) };
    }
  }
  try {
    const body = stripJSeshHeader(input).body;
    const model = parseMdc(body);
    const canonicalMdc = toMdc(model);
    return { ok: true, engine: "ts-core", model, canonicalMdc, error: null };
  } catch (err) {
    return {
      ok: false,
      engine: "ts-core",
      model: null,
      canonicalMdc: null,
      error: err instanceof Error ? err.message : String(err),
    };
  }
}

export async function formatMdcCanonicalBridge(input: string): Promise<string> {
  if (isTauriRuntime()) {
    return tauriInvoke<string>("format_mdc_canonical", { input });
  }
  const body = stripJSeshHeader(input).body;
  return toMdc(parseMdc(body));
}

export interface UnicodeExportResult {
  text: string;
  mappedSigns: number;
  unmappedCodes: string[];
  engine: "rust-unicode17" | "ts-fallback";
}

function toRustRenderOptions(opts: SvgRenderOptions): Record<string, unknown> {
  return {
    direction: opts.direction === "rtl" ? "RIGHT_TO_LEFT" : opts.direction === "ltr" ? "LEFT_TO_RIGHT" : undefined,
    orientation:
      opts.orientation === "vertical"
        ? "VERTICAL"
        : opts.orientation === "horizontal"
          ? "HORIZONTAL"
          : undefined,
    cadratHeight: opts.cadratHeight,
    background: opts.background ?? true,
    includeMetadata: true,
  };
}

export async function renderSvgBridge(input: string, opts: SvgRenderOptions = {}): Promise<SvgRenderResult> {
  if (isTauriRuntime()) {
    const res = await tauriInvoke<{ svg: string; width: number; height: number }>("render_mdc_svg", {
      input,
      options: {
        ...toRustRenderOptions(opts),
        background: opts.background ?? false,
      },
    });
    return { svg: res.svg, engine: "rust-svg", width: res.width, height: res.height };
  }
  const svg = await renderMdc(input, {
    cadratHeight: opts.cadratHeight ?? 48,
    style: {
      options: {
        textDirection: opts.direction === "rtl" ? "RIGHT_TO_LEFT" : "LEFT_TO_RIGHT",
        textOrientation: opts.orientation === "vertical" ? "VERTICAL" : "HORIZONTAL",
      },
    },
    mdcMetadata: input,
  });
  return { svg, engine: "ts-elements" };
}

async function svgToCanvas(svg: string, scale = 2): Promise<HTMLCanvasElement> {
  const blob = new Blob([svg], { type: "image/svg+xml;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  try {
    const img = new Image();
    await new Promise<void>((resolve, reject) => {
      img.onload = () => resolve();
      img.onerror = () => reject(new Error("Failed to rasterize SVG"));
      img.src = url;
    });
    const w = Math.max(1, Math.ceil((img.naturalWidth || 400) * scale));
    const h = Math.max(1, Math.ceil((img.naturalHeight || 120) * scale));
    const canvas = document.createElement("canvas");
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d")!;
    ctx.fillStyle = "#ffffff";
    ctx.fillRect(0, 0, w, h);
    ctx.drawImage(img, 0, 0, w, h);
    return canvas;
  } finally {
    URL.revokeObjectURL(url);
  }
}

export async function exportPngBridge(
  input: string,
  opts: SvgRenderOptions = {},
  scale = 3,
): Promise<{ bytes: Uint8Array; engine: "rust-png" | "browser-canvas" }> {
  if (isTauriRuntime()) {
    const raw = await tauriInvoke<number[]>("export_png_bytes", {
      input,
      options: toRustRenderOptions(opts),
      scale,
    });
    return { bytes: new Uint8Array(raw), engine: "rust-png" };
  }
  const { svg } = await renderSvgBridge(input, opts);
  const canvas = await svgToCanvas(svg, Math.min(scale, 3));
  const pngBlob = await new Promise<Blob>((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("PNG encoding failed"))), "image/png"),
  );
  return { bytes: new Uint8Array(await pngBlob.arrayBuffer()), engine: "browser-canvas" };
}

export async function exportPdfBridge(
  input: string,
  opts: SvgRenderOptions = {},
  scale = 1.5,
): Promise<{ bytes: Uint8Array; engine: "rust-pdf" | "browser-pdf" }> {
  if (isTauriRuntime()) {
    const raw = await tauriInvoke<number[]>("export_pdf_bytes", {
      input,
      options: toRustRenderOptions(opts),
      scale,
    });
    return { bytes: new Uint8Array(raw), engine: "rust-pdf" };
  }
  // Browser preview fallback: wrap a crisp high-DPI JPEG canvas inside a single-page PDF 1.4
  const { svg } = await renderSvgBridge(input, opts);
  const canvas = await svgToCanvas(svg, 2.5);
  const jpgBlob = await new Promise<Blob>((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("JPEG encoding failed"))), "image/jpeg", 0.95),
  );
  const jpg = new Uint8Array(await jpgBlob.arrayBuffer());
  const wPt = +(canvas.width / 2.5).toFixed(2);
  const hPt = +(canvas.height / 2.5).toFixed(2);
  const enc = new TextEncoder();
  const chunks: Uint8Array[] = [];
  const offsets: number[] = [];
  let cursor = 0;
  const pushStr = (s: string) => {
    const b = enc.encode(s);
    chunks.push(b);
    cursor += b.length;
  };
  const pushBytes = (b: Uint8Array) => {
    chunks.push(b);
    cursor += b.length;
  };

  pushStr("%PDF-1.4\n");
  offsets.push(cursor);
  pushStr("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
  offsets.push(cursor);
  pushStr("2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
  offsets.push(cursor);
  pushStr(
    `3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${wPt} ${hPt}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>\nendobj\n`,
  );
  offsets.push(cursor);
  pushStr(
    `4 0 obj\n<< /Type /XObject /Subtype /Image /Width ${canvas.width} /Height ${canvas.height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length ${jpg.length} >>\nstream\n`,
  );
  pushBytes(jpg);
  pushStr("\nendstream\nendobj\n");
  const content = `q ${wPt} 0 0 ${hPt} 0 0 cm /Im0 Do Q\n`;
  offsets.push(cursor);
  pushStr(`5 0 obj\n<< /Length ${content.length} >>\nstream\n${content}endstream\nendobj\n`);
  const xref = cursor;
  pushStr(`xref\n0 ${offsets.length + 1}\n0000000000 65535 f \n`);
  for (const off of offsets) pushStr(`${String(off).padStart(10, "0")} 00000 n \n`);
  pushStr(`trailer\n<< /Size ${offsets.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`);

  const out = new Uint8Array(cursor);
  let pos = 0;
  for (const c of chunks) {
    out.set(c, pos);
    pos += c.length;
  }
  return { bytes: out, engine: "browser-pdf" };
}

export async function exportRtfBridge(
  input: string,
  opts: SvgRenderOptions = {},
): Promise<{ rtf: string; engine: "rust-rtf" | "browser-rtf" }> {
  if (isTauriRuntime()) {
    const rtf = await tauriInvoke<string>("export_rtf", {
      input,
      options: toRustRenderOptions(opts),
    });
    return { rtf, engine: "rust-rtf" };
  }
  const { bytes } = await exportPngBridge(input, opts, 2);
  let hex = "";
  for (let i = 0; i < bytes.length; i++) {
    hex += bytes[i]!.toString(16).padStart(2, "0");
    if ((i + 1) % 64 === 0) hex += "\n";
  }
  const rtf =
    "{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Georgia;}{\\f1 Courier New;}}\n" +
    "{\\pict\\pngblip\\picwgoal4800\\pichgoal1400\n" +
    hex +
    "\n}\\par\n}";
  return { rtf, engine: "browser-rtf" };
}

export async function exportUnicodeBridge(input: string): Promise<UnicodeExportResult> {
  if (isTauriRuntime()) {
    const res = await tauriInvoke<{ text: string; mappedSigns: number; unmappedCodes: string[] }>(
      "export_unicode",
      { input },
    );
    return { ...res, engine: "rust-unicode17" };
  }
  // Browser preview lightweight UAX #57 structural conversion
  const body = stripJSeshHeader(input).body;
  const converted = body
    .replace(/<-/g, "\u{1343C}")
    .replace(/->/g, "\u{1343D}")
    .replace(/:/g, "\u{13430}")
    .replace(/\*/g, "\u{13431}")
    .replace(/!/g, "\n")
    .replace(/-/g, " ");
  return { text: converted, mappedSigns: 0, unmappedCodes: [], engine: "ts-fallback" };
}

export async function listCorpusTexts(): Promise<string[]> {
  if (isTauriRuntime()) {
    return tauriInvoke<string[]>("list_corpus_texts");
  }
  const res = await fetch("/corpus/");
  if (!res.ok) return [];
  const files = (await res.json()) as string[];
  return files.filter((f) => f.endsWith(".gly"));
}

export async function readCorpusText(name: string): Promise<string> {
  if (isTauriRuntime()) {
    const doc = await tauriInvoke<GlyDocument>("read_corpus_text", { name });
    return doc.mdc;
  }
  const res = await fetch(`/corpus/${encodeURIComponent(name)}`);
  if (!res.ok) throw new Error(`Could not load corpus text: ${name}`);
  return res.text();
}

export async function listTemplates(): Promise<string[]> {
  if (isTauriRuntime()) {
    return tauriInvoke<string[]>("list_templates");
  }
  const res = await fetch("/templates/");
  if (!res.ok) return [];
  const files = (await res.json()) as string[];
  return files.filter((f) => f.endsWith(".gly"));
}

export async function readTemplateText(name: string): Promise<string> {
  if (isTauriRuntime()) {
    const doc = await tauriInvoke<GlyDocument>("read_template_text", { name });
    return doc.mdc;
  }
  const res = await fetch(`/templates/${encodeURIComponent(name)}`);
  if (!res.ok) throw new Error(`Could not load template: ${name}`);
  return res.text();
}

export function downloadTextFile(filename: string, content: string, mimeType = "text/plain;charset=utf-8"): void {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  URL.revokeObjectURL(url);
}

export function downloadBinaryFile(filename: string, bytes: Uint8Array, mimeType: string): void {
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const blob = new Blob([copy], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  URL.revokeObjectURL(url);
}

// ---- Phase 5: Corpus Search, Glossary, Preferences, Recent Files, Clipboard & Native Menu ----

export interface CorpusSearchHit {
  file: string;
  path: string;
  lineNumber: number;
  itemIndex: number;
  matchedMdc: string;
  contextMdc: string;
}

export interface CorpusSearchResult {
  query: string;
  canonicalQuery: string[];
  filesScanned: number;
  totalHits: number;
  hits: CorpusSearchHit[];
  engine: "rust-rayon" | "vite-api";
}

let cachedCanonicalMap: Record<string, string> | null = null;
let cachedVariantMap: Map<string, Set<string>> | null = null;

async function ensureClientSearchMaps(): Promise<void> {
  if (!cachedCanonicalMap) {
    try {
      const res = await fetch("/glyph-data/glyph-index.json");
      const data = (await res.json()) as { canonical?: Record<string, string> };
      cachedCanonicalMap = data.canonical ?? {};
    } catch {
      cachedCanonicalMap = {};
    }
  }
  if (!cachedVariantMap) {
    cachedVariantMap = new Map();
    try {
      let res = await fetch("/glyph-data/sign-info-full.json");
      if (!res.ok) res = await fetch("/glyph-data/sign-info.json");
      const data = (await res.json()) as { signs?: Array<{ c: string; var?: Array<[string, string]> }> };
      for (const s of data.signs ?? []) {
        if (!s.var?.length) continue;
        const set = cachedVariantMap.get(s.c) ?? new Set<string>();
        for (const [vc] of s.var) set.add(vc);
        cachedVariantMap.set(s.c, set);
      }
    } catch {
      // optional
    }
  }
}

function clientToCanonical(code: string): string {
  if (cachedCanonicalMap?.[code]) return cachedCanonicalMap[code]!;
  if ((code.endsWith("H") || code.endsWith("V")) && code.length > 1 && /\d/.test(code[code.length - 2]!)) {
    const lowered = code.slice(0, -1) + code.slice(-1).toLowerCase();
    return cachedCanonicalMap?.[lowered] ?? lowered;
  }
  return code;
}

async function searchCorpusClientFallback(
  query: string,
  matchVariants: boolean,
  maxResults: number,
): Promise<CorpusSearchResult> {
  await ensureClientSearchMaps();
  const rawTokens = query
    .trim()
    .split(/[-:*&\s!]+/)
    .map((t) => t.split(/[\\#^]/)[0]?.trim() ?? "")
    .filter(Boolean);
  const canonicalQuery: string[] = [];
  const tokenMatchers: Array<Set<string> | null> = rawTokens.map((tok) => {
    if (tok === "?" || tok === "_" || tok === "ANY") {
      canonicalQuery.push("?");
      return null;
    }
    const canon = clientToCanonical(tok);
    canonicalQuery.push(canon);
    const accepted = new Set<string>([canon, tok]);
    if (matchVariants && cachedVariantMap?.has(canon)) {
      for (const v of cachedVariantMap.get(canon)!) accepted.add(v);
    }
    return accepted;
  });

  const files = await listCorpusTexts();
  const hits: CorpusSearchHit[] = [];
  const lowerQuery = query.trim().toLowerCase();

  await Promise.all(
    files.map(async (file) => {
      let raw: string;
      try {
        raw = await readCorpusText(file);
      } catch {
        return;
      }
      const body = stripJSeshHeader(raw).body;
      const lines = body.split(/!|\r?\n/);
      let fileHits = 0;

      if (tokenMatchers.length > 0) {
        for (let li = 0; li < lines.length; li++) {
          const line = lines[li]!;
          const cleaned = line.replace(/\+[a-zA-Z][\s\S]*?\+s/g, " ").replace(/\|[^\s-]+/g, " ");
          const rawQuadrats = cleaned.split(/[-!]+/);
          const signs: Array<{ canon: string; quadratIdx: number }> = [];
          for (let qi = 0; qi < rawQuadrats.length; qi++) {
            const parts = rawQuadrats[qi]!.split(/[:*&()[\]<>{}\s]+/);
            for (const p of parts) {
              const base = p.split(/[\\#^]/)[0]?.trim() ?? "";
              if (!base || !/^[a-zA-Z0-9]+$/.test(base)) continue;
              signs.push({ canon: clientToCanonical(base), quadratIdx: qi });
            }
          }
          let i = 0;
          while (i + tokenMatchers.length <= signs.length) {
            let ok = true;
            for (let k = 0; k < tokenMatchers.length; k++) {
              const matcher = tokenMatchers[k];
              if (matcher !== null && !matcher.has(signs[i + k]!.canon)) {
                ok = false;
                break;
              }
            }
            if (ok) {
              const qStart = signs[i]!.quadratIdx;
              const qEnd = signs[i + tokenMatchers.length - 1]!.quadratIdx;
              const matchedMdc = rawQuadrats
                .slice(qStart, qEnd + 1)
                .map((s) => s.trim())
                .filter(Boolean)
                .join("-");
              const contextMdc = rawQuadrats
                .slice(Math.max(0, qStart - 2), Math.min(rawQuadrats.length, qEnd + 3))
                .map((s) => s.trim())
                .filter(Boolean)
                .join("-");
              hits.push({
                file,
                path: file,
                lineNumber: li + 1,
                itemIndex: qStart,
                matchedMdc,
                contextMdc,
              });
              fileHits++;
              i += tokenMatchers.length;
            } else {
              i++;
            }
          }
        }
      }

      if (fileHits === 0 && lowerQuery.length >= 2) {
        const textLines = body.split(/\r?\n/);
        for (let li = 0; li < textLines.length; li++) {
          if (textLines[li]!.toLowerCase().includes(lowerQuery)) {
            const snippet = textLines[li]!.trim().slice(0, 140);
            hits.push({
              file,
              path: file,
              lineNumber: li + 1,
              itemIndex: 0,
              matchedMdc: snippet,
              contextMdc: snippet,
            });
            break;
          }
        }
      }
    }),
  );

  hits.sort((a, b) => a.file.localeCompare(b.file) || a.lineNumber - b.lineNumber || a.itemIndex - b.itemIndex);
  return {
    query,
    canonicalQuery,
    filesScanned: files.length,
    totalHits: hits.length,
    hits: hits.slice(0, maxResults),
    engine: "vite-api",
  };
}

export async function searchCorpusBridge(
  query: string,
  matchVariants = false,
  maxResults = 120,
): Promise<CorpusSearchResult> {
  if (isTauriRuntime()) {
    const res = await tauriInvoke<Omit<CorpusSearchResult, "engine">>("search_corpus_mdc", {
      options: { query, matchVariants, maxResults },
    });
    return { ...res, engine: "rust-rayon" };
  }
  try {
    const params = new URLSearchParams({
      q: query,
      variants: matchVariants ? "1" : "0",
      limit: String(maxResults),
    });
    const res = await fetch(`/api/search-corpus?${params.toString()}`);
    const contentType = res.headers.get("content-type") ?? "";
    if (res.ok && contentType.includes("application/json")) {
      const data = (await res.json()) as Omit<CorpusSearchResult, "engine">;
      return { ...data, engine: "vite-api" };
    }
  } catch {
    // Fall back to client-side scan below
  }
  return searchCorpusClientFallback(query, matchVariants, maxResults);
}

export interface GlossaryEntry {
  key: string;
  mdc: string;
}

const DEFAULT_GLOSSARY: GlossaryEntry[] = [
  { key: "anx", mdc: "anx-n:x" },
  { key: "anxwdasnb", mdc: "anx-DA-s" },
  { key: "diAnx", mdc: "di-anx-mi-ra-D:t:N17" },
  { key: "Htpdi", mdc: "R4:t*p-di-sw-t" },
  { key: "imn", mdc: "i-mn:n-C2" },
  { key: "imnra", mdc: "i-mn:n-ra:Z1-A40" },
  { key: "nfr", mdc: "nfr-f:r" },
  { key: "nTrnfr", mdc: "nTr-nfr-nb-tA:tA" },
  { key: "prAa", mdc: "O1:D36-A1" },
  { key: "swbit", mdc: "M23:t-L2:t" },
  { key: "zAra", mdc: "G39&N5" },
];

const GLOSSARY_STORAGE_KEY = "jsesh.glossary.v1";

function loadLocalGlossary(): GlossaryEntry[] {
  try {
    const raw = localStorage.getItem(GLOSSARY_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as GlossaryEntry[];
      if (Array.isArray(parsed)) return parsed;
    }
  } catch {
    // ignore storage errors
  }
  return [...DEFAULT_GLOSSARY];
}

function saveLocalGlossary(entries: GlossaryEntry[]): void {
  try {
    localStorage.setItem(GLOSSARY_STORAGE_KEY, JSON.stringify(entries));
  } catch {
    // ignore storage errors
  }
}

export async function glossaryListBridge(query = ""): Promise<GlossaryEntry[]> {
  if (isTauriRuntime()) {
    return tauriInvoke<GlossaryEntry[]>("glossary_list", { query: query || null });
  }
  const all = loadLocalGlossary();
  const q = query.trim().toLowerCase();
  if (!q) return all;
  return all.filter((e) => e.key.toLowerCase().includes(q) || e.mdc.toLowerCase().includes(q));
}

export async function glossaryAddBridge(key: string, mdc: string): Promise<GlossaryEntry[]> {
  const cleanKey = key.trim();
  const cleanMdc = mdc.trim();
  if (!/^[a-zA-Z0-9]+$/.test(cleanKey)) {
    throw new Error("Glossary key must contain only ASCII letters and digits [a-zA-Z0-9]+");
  }
  if (!cleanMdc) {
    throw new Error("Glossary MdC snippet cannot be empty");
  }
  if (isTauriRuntime()) {
    return tauriInvoke<GlossaryEntry[]>("glossary_add", { key: cleanKey, mdc: cleanMdc });
  }
  const all = loadLocalGlossary();
  if (!all.some((e) => e.key === cleanKey && e.mdc === cleanMdc)) {
    all.push({ key: cleanKey, mdc: cleanMdc });
    all.sort((a, b) => a.key.localeCompare(b.key) || a.mdc.localeCompare(b.mdc));
    saveLocalGlossary(all);
  }
  return all;
}

export async function glossaryRemoveBridge(key: string, mdc: string): Promise<GlossaryEntry[]> {
  if (isTauriRuntime()) {
    return tauriInvoke<GlossaryEntry[]>("glossary_remove", { key, mdc });
  }
  const next = loadLocalGlossary().filter((e) => !(e.key === key && e.mdc === mdc));
  saveLocalGlossary(next);
  return next;
}

export interface RecentFileEntry {
  path: string;
  title: string;
  source: "file" | "corpus" | "template";
  openedAtMs: number;
}

export interface UserPreferences {
  cadratHeight: number;
  direction: "ltr" | "rtl";
  orientation: "horizontal" | "vertical";
  wrapLines: boolean;
  showMarks: boolean;
  paletteVisible: boolean;
  shadingStyle: "GRAY_SHADING" | "LINE_HATCHING";
  recentFiles: RecentFileEntry[];
}

const PREFS_STORAGE_KEY = "jsesh.preferences.v1";

const DEFAULT_PREFERENCES: UserPreferences = {
  cadratHeight: 48,
  direction: "ltr",
  orientation: "horizontal",
  wrapLines: true,
  showMarks: false,
  paletteVisible: true,
  shadingStyle: "GRAY_SHADING",
  recentFiles: [],
};

export async function loadPreferencesBridge(): Promise<UserPreferences> {
  if (isTauriRuntime()) {
    return tauriInvoke<UserPreferences>("load_preferences");
  }
  try {
    const raw = localStorage.getItem(PREFS_STORAGE_KEY);
    if (raw) {
      return { ...DEFAULT_PREFERENCES, ...(JSON.parse(raw) as Partial<UserPreferences>) };
    }
  } catch {
    // ignore
  }
  return { ...DEFAULT_PREFERENCES };
}

export async function savePreferencesBridge(prefs: UserPreferences): Promise<void> {
  if (isTauriRuntime()) {
    await tauriInvoke<void>("save_preferences", { prefs });
    return;
  }
  try {
    localStorage.setItem(PREFS_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // ignore
  }
}

export async function recordRecentFileBridge(entry: RecentFileEntry): Promise<RecentFileEntry[]> {
  if (isTauriRuntime()) {
    return tauriInvoke<RecentFileEntry[]>("record_recent_file", { entry });
  }
  const prefs = await loadPreferencesBridge();
  const filtered = prefs.recentFiles.filter((r) => !(r.path === entry.path && r.source === entry.source));
  const next = [entry, ...filtered].slice(0, 12);
  await savePreferencesBridge({ ...prefs, recentFiles: next });
  return next;
}

export async function copyTextClipboardBridge(text: string): Promise<string> {
  if (isTauriRuntime()) {
    await tauriInvoke<void>("copy_to_clipboard_text", { text });
    return "arboard";
  }
  await navigator.clipboard?.writeText(text);
  return "browser";
}

export async function copyUnicodeClipboardBridge(input: string): Promise<UnicodeExportResult> {
  if (isTauriRuntime()) {
    const res = await tauriInvoke<{ text: string; mappedSigns: number; unmappedCodes: string[] }>(
      "copy_to_clipboard_unicode",
      { input },
    );
    return { ...res, engine: "rust-unicode17" };
  }
  const res = await exportUnicodeBridge(input);
  await navigator.clipboard?.writeText(res.text);
  return res;
}

export async function copySvgClipboardBridge(input: string, opts: SvgRenderOptions = {}): Promise<string> {
  if (isTauriRuntime()) {
    await tauriInvoke<void>("copy_to_clipboard_svg", {
      input,
      options: { ...toRustRenderOptions(opts), background: false },
    });
    return "arboard-svg";
  }
  const { svg } = await renderSvgBridge(input, opts);
  await navigator.clipboard?.writeText(svg);
  return "browser-svg";
}

export async function copyPngClipboardBridge(input: string, opts: SvgRenderOptions = {}): Promise<string> {
  if (isTauriRuntime()) {
    await tauriInvoke<void>("copy_to_clipboard_png", {
      input,
      options: toRustRenderOptions(opts),
      scale: 3,
    });
    return "arboard-rgba";
  }
  const { bytes } = await exportPngBridge(input, opts, 2);
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const blob = new Blob([copy], { type: "image/png" });
  if (typeof ClipboardItem !== "undefined" && navigator.clipboard?.write) {
    await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
    return "browser-png";
  }
  throw new Error("Image clipboard API unavailable in this browser context");
}

export async function openNewWindowBridge(title?: string): Promise<boolean> {
  if (isTauriRuntime()) {
    await tauriInvoke<string>("open_new_window", { title: title ?? null });
    return true;
  }
  return false;
}

export async function setWindowTitleDirtyBridge(title: string, dirty: boolean): Promise<void> {
  document.title = dirty ? `• ${title} — JSesh` : `${title} — JSesh`;
  if (isTauriRuntime()) {
    await tauriInvoke<void>("set_window_title_dirty", { title, dirty }).catch(() => undefined);
  }
}

export function subscribeNativeMenu(onCommand: (commandId: string) => void): () => void {
  if (!isTauriRuntime()) return () => undefined;
  const internals = window.__TAURI_INTERNALS__;
  if (!internals?.transformCallback) return () => undefined;
  const handlerId = internals.transformCallback((event: unknown) => {
    const payload = (event as { payload?: unknown })?.payload;
    if (typeof payload === "string") onCommand(payload);
  });
  let unlistenId: number | null = null;
  void tauriInvoke<number>("plugin:event|listen", {
    event: "jsesh-menu-command",
    target: { kind: "Any" },
    handler: handlerId,
  })
    .then((id) => {
      unlistenId = id;
    })
    .catch(() => undefined);

  return () => {
    if (unlistenId !== null) {
      void tauriInvoke("plugin:event|unlisten", {
        event: "jsesh-menu-command",
        eventId: unlistenId,
      }).catch(() => undefined);
    }
  };
}

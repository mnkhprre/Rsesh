/*
 * Copyright (c) 2026 Serge Rosmorduc/Conservatoire National des Arts et Métiers, Paris, France
 * SPDX-License-Identifier: CECILL-C
 */

/// Loading the glyph data over HTTP.

import { GlyphIndexProvider, type GlyphIndexData } from "./provider.js";
import { SignDatabase, type SignInfoData } from "./sign-database.js";
import type { SignShape } from "@jsesh/core";

/// The URL of the data shipped with this package (its `data` folder). It
/// works when the package is served as is (from a CDN, for instance); a
/// site which hosts the data elsewhere passes its own URL.
export function defaultGlyphDataUrl(): string {
  return new URL("../data/", import.meta.url).href;
}

const cache = new Map<string, Promise<GlyphIndexProvider>>();

/// Loads the glyph index from `baseUrl` (a folder with `glyph-index.json`
/// and either `glyphs-bundle.json.gz` or `glyphs/`). Shapes are then loaded
/// when needed. The provider is shared by all the callers with the same URL.
export function loadGlyphProvider(baseUrl: string = defaultGlyphDataUrl()): Promise<GlyphIndexProvider> {
  const base = baseUrl.endsWith("/") ? baseUrl : baseUrl + "/";
  let result = cache.get(base);
  if (result === undefined) {
    let bundlePromise: Promise<Record<string, SignShape> | null> | undefined;
    const getBundle = (): Promise<Record<string, SignShape> | null> => {
      if (bundlePromise === undefined) {
        bundlePromise = fetchGzipJson<Record<string, SignShape>>(`${base}glyphs-bundle.json.gz`).catch(() => null);
      }
      return bundlePromise;
    };
    result = fetchJson<GlyphIndexData>(base + "glyph-index.json").then(
      (index) =>
        new GlyphIndexProvider(index, async (fileName) => {
          const bundle = await getBundle();
          if (bundle !== null) {
            const shape = bundle[fileName];
            if (shape !== undefined) return sanitizeSignShape(shape);
            throw new Error(`${base}glyphs-bundle.json.gz: missing glyph ${fileName}`);
          }
          return sanitizeSignShape(await fetchJson<SignShape>(`${base}glyphs/${fileName}.json`));
        }),
    );
    result.catch(() => cache.delete(base));
    cache.set(base, result);
  }
  return result;
}

const databases = new Map<string, Promise<SignDatabase>>();

/// Loads the sign database (`sign-info.json`, 700 kB, 130 kB compressed)
/// from `baseUrl`. Only palettes need it.
export function loadSignDatabase(baseUrl: string = defaultGlyphDataUrl()): Promise<SignDatabase> {
  const base = baseUrl.endsWith("/") ? baseUrl : baseUrl + "/";
  let result = databases.get(base);
  if (result === undefined) {
    result = fetchJson<SignInfoData>(base + "sign-info-full.json")
      .catch(() => fetchJson<SignInfoData>(base + "sign-info.json"))
      .then((data) => new SignDatabase(data));
    result.catch(() => databases.delete(base));
    databases.set(base, result);
  }
  return result;
}

/// Guards against legacy 1800-unit placeholder glyph paths (authentic JSesh glyphs
/// use ~18pt coordinates, max extent < 80). Scales down by 0.01 if ever encountered.
function sanitizeSignShape(shape: SignShape): SignShape {
  const matches = shape.d.match(/-?\d+(?:\.\d+)?/g);
  if (!matches) return shape;
  let maxCoord = 0;
  for (const m of matches) {
    const v = Math.abs(Number(m));
    if (v > maxCoord) maxCoord = v;
  }
  if (maxCoord <= 100) return shape;
  const scaled = shape.d.replace(/-?\d+(?:\.\d+)?/g, (m) => {
    const v = Math.round(Number(m) * 10) / 1000;
    return Object.is(v, -0) ? "0" : String(v);
  });
  return { ...shape, d: scaled };
}

async function fetchGzipJson<T>(url: string): Promise<T> {
  const response = await fetch(url);
  if (!response.ok || response.body === null) {
    throw new Error(`${url}: ${response.status} ${response.statusText}`);
  }
  const ct = response.headers.get("content-type") ?? "";
  if (ct.includes("text/html")) {
    throw new Error(`${url}: unexpected HTML response`);
  }
  if (typeof DecompressionStream === "undefined") {
    throw new Error("DecompressionStream unavailable");
  }
  const stream = response.body.pipeThrough(new DecompressionStream("gzip"));
  return (await new Response(stream).json()) as T;
}

async function fetchJson<T>(url: string): Promise<T> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: ${response.status} ${response.statusText}`);
  const ct = response.headers.get("content-type") ?? "";
  if (ct && !ct.includes("json") && !ct.includes("text/plain") && !ct.includes("octet-stream")) {
    throw new Error(`${url}: unexpected content-type ${ct}`);
  }
  return (await response.json()) as T;
}

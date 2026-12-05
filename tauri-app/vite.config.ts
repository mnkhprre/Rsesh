import { cpSync, createReadStream, existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { extname, resolve } from "node:path";
import { defaultClientConditions, defineConfig, type Plugin } from "vite";

const here = import.meta.dirname;
const repoRoot = resolve(here, "..");
const glyphDataDir = resolve(repoRoot, "jsesh-js/packages/glyphs/data");
const corpusDir = resolve(repoRoot, "jsesh-texts/src/main/assets/jsesh-texts");
const templatesDir = resolve(repoRoot, "jsesh-templates/src/main/assets/jsesh-templates");

const MIME_TYPES: Record<string, string> = {
  ".json": "application/json; charset=utf-8",
  ".ttf": "font/ttf",
  ".woff": "font/woff",
  ".gly": "text/plain; charset=utf-8",
  ".svg": "image/svg+xml",
  ".md": "text/markdown; charset=utf-8",
};

function staticAssetFolder(prefix: string, dir: string, copyOnBuild = false): Plugin {
  let outDir = resolve(here, "dist");
  return {
    name: `jsesh-static-${prefix}`,
    configResolved(config) {
      outDir = resolve(config.root, config.build.outDir);
    },
    configureServer(server) {
      server.middlewares.use(prefix, (req, res, next) => {
        if (!existsSync(dir)) return next();
        const reqPath = decodeURIComponent((req.url ?? "/").split("?")[0] ?? "/");
        if (reqPath === "/" || reqPath === "") {
          const files = readdirSync(dir)
            .filter((name) => {
              const full = resolve(dir, name);
              return statSync(full).isFile();
            })
            .sort();
          res.setHeader("Content-Type", "application/json; charset=utf-8");
          res.setHeader("Cache-Control", "no-cache");
          res.end(JSON.stringify(files));
          return;
        }
        const target = resolve(dir, "." + reqPath);
        if (!target.startsWith(dir) || !existsSync(target) || !statSync(target).isFile()) {
          return next();
        }
        res.setHeader("Content-Type", MIME_TYPES[extname(target)] ?? "application/octet-stream");
        res.setHeader("Cache-Control", "no-cache");
        createReadStream(target).pipe(res);
      });
    },
    closeBundle() {
      if (copyOnBuild && existsSync(dir)) {
        const destName = prefix.replace(/^\//, "");
        cpSync(dir, resolve(outDir, destName), { recursive: true });
      }
    },
  };
}

function corpusSearchPlugin(): Plugin {
  let canonicalMap: Record<string, string> | null = null;
  let variantMap: Map<string, Set<string>> | null = null;

  function ensureMaps() {
    if (!canonicalMap) {
      try {
        const idx = JSON.parse(readFileSync(resolve(glyphDataDir, "glyph-index.json"), "utf8")) as {
          canonical?: Record<string, string>;
        };
        canonicalMap = idx.canonical ?? {};
      } catch {
        canonicalMap = {};
      }
    }
    if (!variantMap) {
      variantMap = new Map();
      try {
        const si = JSON.parse(readFileSync(resolve(glyphDataDir, "sign-info.json"), "utf8")) as {
          signs?: Array<{ c: string; var?: Array<[string, string]> }>;
        };
        for (const s of si.signs ?? []) {
          if (!s.var || s.var.length === 0) continue;
          const set = variantMap.get(s.c) ?? new Set<string>();
          for (const [vc] of s.var) set.add(vc);
          variantMap.set(s.c, set);
        }
      } catch {
        // optional
      }
    }
  }

  function toCanonical(code: string): string {
    if (canonicalMap?.[code]) return canonicalMap[code]!;
    if ((code.endsWith("H") || code.endsWith("V")) && code.length > 1 && /\d/.test(code[code.length - 2]!)) {
      const lowered = code.slice(0, -1) + code.slice(-1).toLowerCase();
      return canonicalMap?.[lowered] ?? lowered;
    }
    return code;
  }

  function stripHeaders(raw: string): string {
    return raw
      .split(/\r?\n/)
      .filter((line) => !line.startsWith("++JSesh_"))
      .join("\n");
  }

  function extractLineSigns(line: string): Array<{ canon: string; raw: string; quadratIdx: number }> {
    const out: Array<{ canon: string; raw: string; quadratIdx: number }> = [];
    // Remove alphabetic +l...+s / +b...+s / +t...+s spans and line labels |N
    const cleaned = line
      .replace(/\+[a-zA-Z][\s\S]*?\+s/g, " ")
      .replace(/\|[^\s-]+/g, " ");
    const quadrats = cleaned.split(/[-!]+/);
    for (let qi = 0; qi < quadrats.length; qi++) {
      const q = quadrats[qi]!;
      const parts = q.split(/[:*&()[\]<>{}\s]+/);
      for (const p of parts) {
        const base = p.split(/[\\#^]/)[0]?.trim() ?? "";
        if (!base || base === "." || base === ".." || base === "//" || base === "h/" || base === "v/" || base === "/") {
          continue;
        }
        if (/^[a-zA-Z0-9]+$/.test(base)) {
          out.push({ canon: toCanonical(base), raw: base, quadratIdx: qi });
        }
      }
    }
    return out;
  }

  return {
    name: "jsesh-corpus-search-api",
    configureServer(server) {
      server.middlewares.use("/api/search-corpus", (req, res) => {
        ensureMaps();
        const url = new URL(req.url ?? "/", "http://127.0.0.1");
        const query = (url.searchParams.get("q") ?? "").trim();
        const matchVariants = url.searchParams.get("variants") === "1";
        const maxResults = Math.min(300, Math.max(1, Number(url.searchParams.get("limit") ?? "120")));

        if (!query || !existsSync(corpusDir)) {
          res.setHeader("Content-Type", "application/json; charset=utf-8");
          res.end(
            JSON.stringify({ query, canonicalQuery: [], filesScanned: 0, totalHits: 0, hits: [] }),
          );
          return;
        }

        const rawTokens = query
          .split(/[-:*&\s!]+/)
          .map((t) => t.split(/[\\#^]/)[0]?.trim() ?? "")
          .filter(Boolean);

        const canonicalQuery: string[] = [];
        const tokenMatchers: Array<Set<string> | null> = rawTokens.map((tok) => {
          if (tok === "?" || tok === "_" || tok === "ANY") {
            canonicalQuery.push("?");
            return null;
          }
          const canon = toCanonical(tok);
          canonicalQuery.push(canon);
          const accepted = new Set<string>([canon, tok]);
          if (matchVariants && variantMap?.has(canon)) {
            for (const v of variantMap.get(canon)!) accepted.add(v);
          }
          return accepted;
        });

        const files = readdirSync(corpusDir)
          .filter((f) => f.endsWith(".gly"))
          .sort();
        const hits: Array<{
          file: string;
          path: string;
          lineNumber: number;
          itemIndex: number;
          matchedMdc: string;
          contextMdc: string;
        }> = [];
        const lowerQuery = query.toLowerCase();

        for (const file of files) {
          const fullPath = resolve(corpusDir, file);
          let raw: string;
          try {
            raw = readFileSync(fullPath, "utf8");
          } catch {
            continue;
          }
          const body = stripHeaders(raw);
          const lines = body.split(/!|\r?\n/);
          let fileHits = 0;

          if (tokenMatchers.length > 0) {
            for (let li = 0; li < lines.length; li++) {
              const line = lines[li]!;
              const signs = extractLineSigns(line);
              if (signs.length < tokenMatchers.length) continue;
              const rawQuadrats = line
                .replace(/\+[a-zA-Z][\s\S]*?\+s/g, " ")
                .replace(/\|[^\s-]+/g, " ")
                .split(/[-!]+/);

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
        }

        const totalHits = hits.length;
        res.setHeader("Content-Type", "application/json; charset=utf-8");
        res.setHeader("Cache-Control", "no-cache");
        res.end(
          JSON.stringify({
            query,
            canonicalQuery,
            filesScanned: files.length,
            totalHits,
            hits: hits.slice(0, maxResults),
          }),
        );
      });
    },
  };
}

export default defineConfig({
  root: here,
  base: "./",
  resolve: {
    conditions: ["source", ...defaultClientConditions],
  },
  server: {
    host: "0.0.0.0",
    port: 3000,
    strictPort: true,
    allowedHosts: true,
    hmr: false,
  },
  preview: {
    host: "0.0.0.0",
    port: 3000,
  },
  plugins: [
    staticAssetFolder("/glyph-data", glyphDataDir, true),
    staticAssetFolder("/corpus", corpusDir, false),
    staticAssetFolder("/templates", templatesDir, false),
    corpusSearchPlugin(),
  ],
  build: {
    outDir: resolve(here, "dist"),
    emptyOutDir: true,
  },
});

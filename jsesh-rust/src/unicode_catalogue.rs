//! Port of `jsesh.unicodecatalogue.UnicodeCatalogue`.
//!
//! Generates a two-column A4 PDF comparing JSesh embedded sign glyphs with
//! their Unicode equivalents rendered using a user-supplied TrueType hieroglyphic
//! font (e.g., NewGardiner or Egyptian Text).

use std::collections::BTreeSet;
use std::path::Path;

use crate::export::{pdf_encode_info_string, pdf_num, write_pdf_path};
use crate::glyphs::{GlyphProvider, GlyphShape};
use crate::render::default_glyph_provider;
use crate::render::path::{concatenate, parse_path, path_bounds, scaling, transform_path, translation, PathSegment};
use crate::signs::compare_mdc_codes;
use crate::unicode::MdcUnicodeTable;

pub const PAGE_WIDTH: f64 = 595.0;
pub const PAGE_HEIGHT: f64 = 842.0;
pub const MARGIN: f64 = 36.0;
pub const HEADER_HEIGHT: f64 = 24.0;
pub const COLUMN_GAP: f64 = 18.0;
pub const COLUMNS: usize = 2;
pub const ROW_HEIGHT: f64 = 36.0;
/// Height given to a full-height sign (A1), in points.
pub const SIGN_HEIGHT: f64 = 26.0;
/// Maximal width of a sign box, in points.
pub const SIGN_BOX_WIDTH: f64 = 50.0;
pub const CODE_WIDTH: f64 = 46.0;
pub const CELL_PADDING: f64 = 6.0;

pub const LABEL_SIZE: f64 = 8.0;
pub const CODE_SIZE: f64 = 9.0;
pub const SMALL_SIZE: f64 = 6.0;

const MISSING_COLOR: (u8, u8, u8) = (200, 0, 0);
const APPROXIMATE_COLOR: (u8, u8, u8) = (0, 128, 0);
const RULE_COLOR: (u8, u8, u8) = (190, 190, 190);
const BLACK: (u8, u8, u8) = (0, 0, 0);

/// One row of the Unicode comparison catalogue.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogueEntry {
    pub code: String,
    pub shape: GlyphShape,
    pub unicode: String,
    pub approximate: bool,
    pub displayable: bool,
}

/// Summary returned after rendering a catalogue PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogueSummary {
    pub total_signs: usize,
    pub missing_signs: usize,
    pub page_count: usize,
    pub font_name: String,
}

#[derive(Debug, Clone)]
enum CmapSubtable {
    Format12 {
        groups: Vec<(u32, u32, u32)>,
    },
    Format4 {
        segments: Vec<Format4Segment>,
        glyph_id_array: Vec<u16>,
        id_range_offset_base: usize,
    },
    Format0([u8; 256]),
}

#[derive(Debug, Clone, Copy)]
struct Format4Segment {
    end_code: u16,
    start_code: u16,
    id_delta: i16,
    id_range_offset: u16,
    segment_index: usize,
}

/// Minimal pure-Rust TrueType (`.ttf` / `.ttc`) font reader for Unicode
/// displayability checks, horizontal advance layout, and glyph outline extraction.
#[derive(Debug, Clone)]
pub struct TrueTypeFont {
    data: Vec<u8>,
    font_name: String,
    units_per_em: u16,
    num_glyphs: usize,
    advance_widths: Vec<u16>,
    loca_offsets: Vec<usize>,
    glyf_offset: usize,
    glyf_len: usize,
    cmaps: Vec<CmapSubtable>,
}

impl TrueTypeFont {
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let data = std::fs::read(path)
            .map_err(|e| format!("Failed to read font file {}: {e}", path.display()))?;
        Self::from_bytes(data)
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Self, String> {
        if data.len() < 12 {
            return Err("Font data is too short".to_string());
        }

        let sfnt_offset = match &data[0..4] {
            b"\x00\x01\x00\x00" | b"true" => 0usize,
            b"OTTO" => {
                return Err(
                    "OpenType CFF ('OTTO') fonts are not supported; a TrueType font with 'glyf' outlines is required"
                        .to_string(),
                );
            }
            b"ttcf" => {
                let num_fonts = read_u32(&data, 8)?;
                if num_fonts == 0 {
                    return Err("TTC font collection contains no fonts".to_string());
                }
                read_u32(&data, 12)? as usize
            }
            other => {
                return Err(format!("Unsupported font header signature: {other:?}"));
            }
        };

        let num_tables = read_u16(&data, sfnt_offset + 4)? as usize;
        let dir_start = sfnt_offset + 12;
        if dir_start + num_tables * 16 > data.len() {
            return Err("Truncated SFNT table directory".to_string());
        }

        let find_table = |tag: &[u8; 4]| -> Option<(usize, usize)> {
            for i in 0..num_tables {
                let rec = dir_start + i * 16;
                if &data[rec..rec + 4] == tag {
                    let offset = read_u32(&data, rec + 8).ok()? as usize;
                    let length = read_u32(&data, rec + 12).ok()? as usize;
                    if offset.checked_add(length)? <= data.len() {
                        return Some((offset, length));
                    }
                }
            }
            None
        };

        let (head_off, head_len) = find_table(b"head").ok_or("Missing 'head' table")?;
        if head_len < 54 {
            return Err("Invalid 'head' table length".to_string());
        }
        let units_per_em = read_u16(&data, head_off + 18)?;
        if units_per_em == 0 {
            return Err("Font has zero unitsPerEm".to_string());
        }
        let index_to_loc_format = read_i16(&data, head_off + 50)?;

        let (maxp_off, maxp_len) = find_table(b"maxp").ok_or("Missing 'maxp' table")?;
        if maxp_len < 6 {
            return Err("Invalid 'maxp' table length".to_string());
        }
        let num_glyphs = read_u16(&data, maxp_off + 4)? as usize;

        let (hhea_off, hhea_len) = find_table(b"hhea").ok_or("Missing 'hhea' table")?;
        if hhea_len < 36 {
            return Err("Invalid 'hhea' table length".to_string());
        }
        let num_h_metrics = read_u16(&data, hhea_off + 34)? as usize;

        let (hmtx_off, hmtx_len) = find_table(b"hmtx").ok_or("Missing 'hmtx' table")?;
        let advance_widths = parse_hmtx(
            &data[hmtx_off..hmtx_off + hmtx_len],
            num_h_metrics,
            num_glyphs,
        )?;

        let (loca_off, loca_len) = find_table(b"loca").ok_or("Missing 'loca' table")?;
        let loca_offsets = parse_loca(
            &data[loca_off..loca_off + loca_len],
            num_glyphs,
            index_to_loc_format,
        )?;

        let (glyf_offset, glyf_len) = find_table(b"glyf").ok_or("Missing 'glyf' table")?;

        let (cmap_off, cmap_len) = find_table(b"cmap").ok_or("Missing 'cmap' table")?;
        let cmaps = parse_cmap(&data[cmap_off..cmap_off + cmap_len])?;

        let font_name = find_table(b"name")
            .and_then(|(off, len)| parse_font_name(&data[off..off + len]))
            .unwrap_or_else(|| "Unicode Font".to_string());

        Ok(Self {
            data,
            font_name,
            units_per_em,
            num_glyphs,
            advance_widths,
            loca_offsets,
            glyf_offset,
            glyf_len,
            cmaps,
        })
    }

    pub fn font_name(&self) -> &str {
        &self.font_name
    }

    pub fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    /// Returns the glyph ID for `ch`, or `None` if unmapped or mapped to `.notdef` (0).
    pub fn glyph_id(&self, ch: char) -> Option<u16> {
        let cp = ch as u32;
        for subtable in &self.cmaps {
            if let Some(gid) = subtable.lookup(cp) {
                if gid != 0 && (gid as usize) < self.num_glyphs {
                    return Some(gid);
                }
            }
        }
        None
    }

    pub fn can_display(&self, ch: char) -> bool {
        self.glyph_id(ch).is_some()
    }

    /// True if all non-variation-selector code points in `unicode` have a glyph.
    pub fn is_displayable(&self, unicode: &str) -> bool {
        unicode
            .chars()
            .filter(|&c| !is_variation_selector(c))
            .all(|c| self.can_display(c))
    }

    pub fn advance_width(&self, gid: u16) -> u16 {
        self.advance_widths
            .get(gid as usize)
            .copied()
            .unwrap_or(0)
    }

    /// Outlines a single glyph in top-down font units (`y` negated relative to font space).
    pub fn glyph_outline(&self, gid: u16) -> Vec<PathSegment> {
        let mut raw = Vec::new();
        self.collect_glyph_segments(gid, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0, &mut raw);
        transform_path(&raw, [1.0, 0.0, 0.0, -1.0, 0.0, 0.0])
    }

    /// Lays out `unicode` left-to-right at `scale` in top-down page coordinates.
    pub fn string_outline(&self, unicode: &str, scale: f64) -> Vec<PathSegment> {
        let mut segments = Vec::new();
        let mut pen_x = 0.0;
        for ch in unicode.chars() {
            if is_variation_selector(ch) {
                continue;
            }
            if let Some(gid) = self.glyph_id(ch) {
                let glyph = self.glyph_outline(gid);
                if !glyph.is_empty() {
                    let m = concatenate(scaling(scale, scale), translation(pen_x, 0.0));
                    segments.extend(transform_path(&glyph, m));
                }
                pen_x += self.advance_width(gid) as f64;
            }
        }
        segments
    }

    /// Scale factor matching `UnicodeCatalogue.java` where A1 (`U+13000`) has height `SIGN_HEIGHT`.
    pub fn a1_scale(&self) -> f64 {
        let a1_outline = self.string_outline("\u{13000}", 1.0);
        let bounds = path_bounds(&a1_outline);
        if !bounds.is_empty() && bounds.height > 0.0 {
            SIGN_HEIGHT / bounds.height
        } else {
            SIGN_HEIGHT / (self.units_per_em as f64)
        }
    }

    fn collect_glyph_segments(
        &self,
        gid: u16,
        matrix: [f64; 6],
        depth: usize,
        out: &mut Vec<PathSegment>,
    ) {
        if depth > 16 || (gid as usize) >= self.num_glyphs {
            return;
        }
        let start = self.loca_offsets[gid as usize];
        let end = self.loca_offsets[gid as usize + 1];
        if start >= end || end > self.glyf_len {
            return;
        }
        let glyph_slice = &self.data[self.glyf_offset + start..self.glyf_offset + end];
        if glyph_slice.len() < 10 {
            return;
        }
        let Ok(number_of_contours) = read_i16(glyph_slice, 0) else {
            return;
        };
        if number_of_contours >= 0 {
            let mut local = Vec::new();
            parse_simple_glyph(glyph_slice, number_of_contours as usize, &mut local);
            out.extend(transform_path(&local, matrix));
        } else {
            let mut cursor = 10usize;
            loop {
                let Ok(flags) = read_u16(glyph_slice, cursor) else {
                    break;
                };
                let Ok(component_gid) = read_u16(glyph_slice, cursor + 2) else {
                    break;
                };
                cursor += 4;

                let arg_words = (flags & 0x0001) != 0;
                let args_are_xy = (flags & 0x0002) != 0;
                let (arg1, arg2) = if arg_words {
                    let Ok(a1) = read_i16(glyph_slice, cursor) else {
                        break;
                    };
                    let Ok(a2) = read_i16(glyph_slice, cursor + 2) else {
                        break;
                    };
                    cursor += 4;
                    (a1 as f64, a2 as f64)
                } else {
                    if cursor + 2 > glyph_slice.len() {
                        break;
                    }
                    let a1 = glyph_slice[cursor] as i8 as f64;
                    let a2 = glyph_slice[cursor + 1] as i8 as f64;
                    cursor += 2;
                    (a1, a2)
                };

                let (dx, dy) = if args_are_xy { (arg1, arg2) } else { (0.0, 0.0) };

                let (a, b, c, d) = if (flags & 0x0008) != 0 {
                    let Ok(s) = read_f2dot14(glyph_slice, cursor) else {
                        break;
                    };
                    cursor += 2;
                    (s, 0.0, 0.0, s)
                } else if (flags & 0x0040) != 0 {
                    let Ok(sx) = read_f2dot14(glyph_slice, cursor) else {
                        break;
                    };
                    let Ok(sy) = read_f2dot14(glyph_slice, cursor + 2) else {
                        break;
                    };
                    cursor += 4;
                    (sx, 0.0, 0.0, sy)
                } else if (flags & 0x0080) != 0 {
                    let Ok(xscale) = read_f2dot14(glyph_slice, cursor) else {
                        break;
                    };
                    let Ok(scale01) = read_f2dot14(glyph_slice, cursor + 2) else {
                        break;
                    };
                    let Ok(scale10) = read_f2dot14(glyph_slice, cursor + 4) else {
                        break;
                    };
                    let Ok(yscale) = read_f2dot14(glyph_slice, cursor + 6) else {
                        break;
                    };
                    cursor += 8;
                    (xscale, scale01, scale10, yscale)
                } else {
                    (1.0, 0.0, 0.0, 1.0)
                };

                let component_matrix = [a, b, c, d, dx, dy];
                let combined = concatenate(matrix, component_matrix);
                self.collect_glyph_segments(component_gid, combined, depth + 1, out);

                if (flags & 0x0020) == 0 {
                    break;
                }
            }
        }
    }
}

impl CmapSubtable {
    fn lookup(&self, cp: u32) -> Option<u16> {
        match self {
            CmapSubtable::Format12 { groups } => {
                let idx = groups.partition_point(|&(start, _, _)| start <= cp);
                if idx == 0 {
                    return None;
                }
                let (start, end, start_gid) = groups[idx - 1];
                if cp <= end {
                    let gid = start_gid.checked_add(cp - start)?;
                    u16::try_from(gid).ok()
                } else {
                    None
                }
            }
            CmapSubtable::Format4 {
                segments,
                glyph_id_array,
                id_range_offset_base,
            } => {
                let Ok(cp16) = u16::try_from(cp) else {
                    return None;
                };
                let idx = segments.partition_point(|seg| seg.end_code < cp16);
                let seg = segments.get(idx)?;
                if cp16 < seg.start_code || cp16 > seg.end_code {
                    return None;
                }
                if seg.id_range_offset == 0 {
                    Some((cp16 as i32 + seg.id_delta as i32).rem_euclid(65536) as u16)
                } else {
                    let offset_in_bytes = seg.segment_index * 2
                        + seg.id_range_offset as usize
                        + (cp16 - seg.start_code) as usize * 2;
                    let array_byte_offset = offset_in_bytes.checked_sub(*id_range_offset_base)?;
                    let gid = *glyph_id_array.get(array_byte_offset / 2)?;
                    if gid == 0 {
                        None
                    } else {
                        Some((gid as i32 + seg.id_delta as i32).rem_euclid(65536) as u16)
                    }
                }
            }
            CmapSubtable::Format0(table) => usize::try_from(cp)
                .ok()
                .and_then(|i| table.get(i))
                .map(|&b| b as u16),
        }
    }
}

fn is_variation_selector(ch: char) -> bool {
    matches!(ch as u32, 0xFE00..=0xFE0F)
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16, String> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or_else(|| format!("Unexpected EOF reading u16 at {offset}"))?;
    Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_i16(data: &[u8], offset: usize) -> Result<i16, String> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or_else(|| format!("Unexpected EOF reading i16 at {offset}"))?;
    Ok(i16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| format!("Unexpected EOF reading u32 at {offset}"))?;
    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_f2dot14(data: &[u8], offset: usize) -> Result<f64, String> {
    Ok(read_i16(data, offset)? as f64 / 16384.0)
}

fn parse_hmtx(hmtx: &[u8], num_h_metrics: usize, num_glyphs: usize) -> Result<Vec<u16>, String> {
    if num_glyphs == 0 {
        return Ok(Vec::new());
    }
    if num_h_metrics == 0 {
        return Err("Font 'hhea' has zero numberOfHMetrics".to_string());
    }
    let mut widths = Vec::with_capacity(num_glyphs);
    for i in 0..num_h_metrics.min(num_glyphs) {
        widths.push(read_u16(hmtx, i * 4)?);
    }
    let last_width = *widths.last().unwrap_or(&0);
    while widths.len() < num_glyphs {
        widths.push(last_width);
    }
    Ok(widths)
}

fn parse_loca(loca: &[u8], num_glyphs: usize, format: i16) -> Result<Vec<usize>, String> {
    let count = num_glyphs + 1;
    let mut offsets = Vec::with_capacity(count);
    match format {
        0 => {
            if loca.len() < count * 2 {
                return Err("Truncated short 'loca' table".to_string());
            }
            for i in 0..count {
                offsets.push((read_u16(loca, i * 2)? as usize) * 2);
            }
        }
        1 => {
            if loca.len() < count * 4 {
                return Err("Truncated long 'loca' table".to_string());
            }
            for i in 0..count {
                offsets.push(read_u32(loca, i * 4)? as usize);
            }
        }
        other => return Err(format!("Unsupported 'loca' format: {other}")),
    }
    Ok(offsets)
}

fn parse_cmap(cmap: &[u8]) -> Result<Vec<CmapSubtable>, String> {
    if cmap.len() < 4 {
        return Err("Invalid 'cmap' table".to_string());
    }
    let num_tables = read_u16(cmap, 2)? as usize;
    if 4 + num_tables * 8 > cmap.len() {
        return Err("Truncated 'cmap' encoding records".to_string());
    }

    let mut ranked: Vec<(u8, CmapSubtable)> = Vec::new();
    for i in 0..num_tables {
        let rec = 4 + i * 8;
        let platform_id = read_u16(cmap, rec)?;
        let encoding_id = read_u16(cmap, rec + 2)?;
        let sub_off = read_u32(cmap, rec + 4)? as usize;
        if sub_off + 2 > cmap.len() {
            continue;
        }
        let format = read_u16(cmap, sub_off)?;
        let sub = &cmap[sub_off..];
        match format {
            12 => {
                if let Some(parsed) = parse_cmap_format12(sub) {
                    let prio = match (platform_id, encoding_id) {
                        (3, 10) => 0,
                        (0, _) => 1,
                        _ => 2,
                    };
                    ranked.push((prio, parsed));
                }
            }
            4 => {
                if let Some(parsed) = parse_cmap_format4(sub) {
                    let prio = match (platform_id, encoding_id) {
                        (3, 1) => 3,
                        (0, _) => 4,
                        _ => 5,
                    };
                    ranked.push((prio, parsed));
                }
            }
            0 => {
                if sub.len() >= 262 {
                    let mut arr = [0u8; 256];
                    arr.copy_from_slice(&sub[6..262]);
                    ranked.push((6, CmapSubtable::Format0(arr)));
                }
            }
            _ => {}
        }
    }

    ranked.sort_by_key(|(prio, _)| *prio);
    if ranked.is_empty() {
        return Err("No supported 'cmap' subtable found (formats 12, 4, or 0)".to_string());
    }
    Ok(ranked.into_iter().map(|(_, s)| s).collect())
}

fn parse_cmap_format12(sub: &[u8]) -> Option<CmapSubtable> {
    if sub.len() < 16 {
        return None;
    }
    let num_groups = read_u32(sub, 12).ok()? as usize;
    if 16 + num_groups * 12 > sub.len() {
        return None;
    }
    let mut groups = Vec::with_capacity(num_groups);
    for i in 0..num_groups {
        let base = 16 + i * 12;
        let start = read_u32(sub, base).ok()?;
        let end = read_u32(sub, base + 4).ok()?;
        let start_gid = read_u32(sub, base + 8).ok()?;
        groups.push((start, end, start_gid));
    }
    Some(CmapSubtable::Format12 { groups })
}

fn parse_cmap_format4(sub: &[u8]) -> Option<CmapSubtable> {
    if sub.len() < 14 {
        return None;
    }
    let length = read_u16(sub, 2).ok()? as usize;
    let seg_count_x2 = read_u16(sub, 6).ok()? as usize;
    let seg_count = seg_count_x2 / 2;
    let end_code_off = 14usize;
    let start_code_off = end_code_off + seg_count * 2 + 2;
    let id_delta_off = start_code_off + seg_count * 2;
    let id_range_offset_off = id_delta_off + seg_count * 2;
    let glyph_array_off = id_range_offset_off + seg_count * 2;
    if glyph_array_off > sub.len() || length > sub.len() || glyph_array_off > length {
        return None;
    }

    let mut segments = Vec::with_capacity(seg_count);
    for i in 0..seg_count {
        segments.push(Format4Segment {
            end_code: read_u16(sub, end_code_off + i * 2).ok()?,
            start_code: read_u16(sub, start_code_off + i * 2).ok()?,
            id_delta: read_i16(sub, id_delta_off + i * 2).ok()?,
            id_range_offset: read_u16(sub, id_range_offset_off + i * 2).ok()?,
            segment_index: i,
        });
    }

    let glyph_count = (length - glyph_array_off) / 2;
    let mut glyph_id_array = Vec::with_capacity(glyph_count);
    for i in 0..glyph_count {
        glyph_id_array.push(read_u16(sub, glyph_array_off + i * 2).ok()?);
    }

    Some(CmapSubtable::Format4 {
        segments,
        glyph_id_array,
        id_range_offset_base: glyph_array_off - id_range_offset_off,
    })
}

fn parse_font_name(name_table: &[u8]) -> Option<String> {
    if name_table.len() < 6 {
        return None;
    }
    let count = read_u16(name_table, 2).ok()? as usize;
    let string_offset = read_u16(name_table, 4).ok()? as usize;
    if 6 + count * 12 > name_table.len() || string_offset > name_table.len() {
        return None;
    }

    let mut best: Option<(u8, String)> = None;
    for i in 0..count {
        let rec = 6 + i * 12;
        let platform_id = read_u16(name_table, rec).ok()?;
        let name_id = read_u16(name_table, rec + 6).ok()?;
        if name_id != 4 && name_id != 1 {
            continue;
        }
        let len = read_u16(name_table, rec + 8).ok()? as usize;
        let off = string_offset + read_u16(name_table, rec + 10).ok()? as usize;
        if off + len > name_table.len() || len == 0 {
            continue;
        }
        let raw = &name_table[off..off + len];
        let decoded = match platform_id {
            3 | 0 => {
                if len % 2 != 0 {
                    continue;
                }
                let units: Vec<u16> = raw
                    .chunks_exact(2)
                    .map(|b| u16::from_be_bytes([b[0], b[1]]))
                    .collect();
                String::from_utf16(&units).ok()
            }
            1 => Some(raw.iter().map(|&b| b as char).collect()),
            _ => None,
        };
        let Some(text) = decoded else {
            continue;
        };
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let prio = match (name_id, platform_id) {
            (4, 3) => 0,
            (4, 0) => 1,
            (4, 1) => 2,
            (1, 3) => 3,
            (1, 0) => 4,
            _ => 5,
        };
        if best.as_ref().is_none_or(|(p, _)| prio < *p) {
            best = Some((prio, trimmed.to_string()));
        }
    }
    best.map(|(_, s)| s)
}

fn parse_simple_glyph(glyph: &[u8], num_contours: usize, out: &mut Vec<PathSegment>) {
    if num_contours == 0 || glyph.len() < 10 + num_contours * 2 + 2 {
        return;
    }
    let mut end_pts = Vec::with_capacity(num_contours);
    for i in 0..num_contours {
        let Ok(pt) = read_u16(glyph, 10 + i * 2) else {
            return;
        };
        end_pts.push(pt as usize);
    }
    let num_points = end_pts.last().copied().unwrap_or(0) + 1;
    let inst_len_off = 10 + num_contours * 2;
    let Ok(inst_len) = read_u16(glyph, inst_len_off) else {
        return;
    };
    let mut cursor = inst_len_off + 2 + inst_len as usize;
    if cursor > glyph.len() {
        return;
    }

    let mut flags = Vec::with_capacity(num_points);
    while flags.len() < num_points {
        if cursor >= glyph.len() {
            return;
        }
        let flag = glyph[cursor];
        cursor += 1;
        flags.push(flag);
        if (flag & 0x08) != 0 {
            if cursor >= glyph.len() {
                return;
            }
            let repeat = glyph[cursor] as usize;
            cursor += 1;
            for _ in 0..repeat {
                if flags.len() >= num_points {
                    break;
                }
                flags.push(flag);
            }
        }
    }

    let mut xs = Vec::with_capacity(num_points);
    let mut x = 0i32;
    for &flag in &flags {
        let short = (flag & 0x02) != 0;
        let same_or_pos = (flag & 0x10) != 0;
        let dx = if short {
            if cursor >= glyph.len() {
                return;
            }
            let v = glyph[cursor] as i32;
            cursor += 1;
            if same_or_pos { v } else { -v }
        } else if same_or_pos {
            0
        } else {
            let Ok(v) = read_i16(glyph, cursor) else {
                return;
            };
            cursor += 2;
            v as i32
        };
        x += dx;
        xs.push(x as f64);
    }

    let mut ys = Vec::with_capacity(num_points);
    let mut y = 0i32;
    for &flag in &flags {
        let short = (flag & 0x04) != 0;
        let same_or_pos = (flag & 0x20) != 0;
        let dy = if short {
            if cursor >= glyph.len() {
                return;
            }
            let v = glyph[cursor] as i32;
            cursor += 1;
            if same_or_pos { v } else { -v }
        } else if same_or_pos {
            0
        } else {
            let Ok(v) = read_i16(glyph, cursor) else {
                return;
            };
            cursor += 2;
            v as i32
        };
        y += dy;
        ys.push(y as f64);
    }

    let mut contour_start = 0usize;
    for &contour_end in &end_pts {
        if contour_end >= num_points || contour_end < contour_start {
            break;
        }
        emit_contour(
            &flags[contour_start..=contour_end],
            &xs[contour_start..=contour_end],
            &ys[contour_start..=contour_end],
            out,
        );
        contour_start = contour_end + 1;
    }
}

fn emit_contour(flags: &[u8], xs: &[f64], ys: &[f64], out: &mut Vec<PathSegment>) {
    let n = flags.len();
    if n < 2 {
        return;
    }
    let is_on = |i: usize| (flags[i] & 0x01) != 0;
    let pt = |i: usize| (xs[i], ys[i]);

    let (start, range): ((f64, f64), Vec<usize>) = if is_on(0) {
        (pt(0), (1..n).collect())
    } else if is_on(n - 1) {
        (pt(n - 1), (0..n - 1).collect())
    } else {
        let p_last = pt(n - 1);
        let p_first = pt(0);
        (
            ((p_last.0 + p_first.0) * 0.5, (p_last.1 + p_first.1) * 0.5),
            (0..n).collect(),
        )
    };

    out.push(PathSegment::M(start.0, start.1));
    let mut pending_off: Option<(f64, f64)> = None;

    for i in range {
        let p = pt(i);
        if is_on(i) {
            if let Some(ctrl) = pending_off.take() {
                out.push(PathSegment::Q(ctrl.0, ctrl.1, p.0, p.1));
            } else {
                out.push(PathSegment::L(p.0, p.1));
            }
        } else if let Some(prev) = pending_off {
            let mid = ((prev.0 + p.0) * 0.5, (prev.1 + p.1) * 0.5);
            out.push(PathSegment::Q(prev.0, prev.1, mid.0, mid.1));
            pending_off = Some(p);
        } else {
            pending_off = Some(p);
        }
    }

    if let Some(ctrl) = pending_off {
        out.push(PathSegment::Q(ctrl.0, ctrl.1, start.0, start.1));
    }
    out.push(PathSegment::Z);
}

#[derive(Eq, PartialEq)]
struct MdcOrderedCode(String);

impl Ord for MdcOrderedCode {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        compare_mdc_codes(&self.0, &other.0)
    }
}

impl PartialOrd for MdcOrderedCode {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Collects all embedded signs having a Unicode equivalent (including
/// approximations), sorted by `compare_mdc_codes`.
pub fn collect_catalogue_entries(
    glyphs: &dyn GlyphProvider,
    font: &TrueTypeFont,
) -> Vec<CatalogueEntry> {
    let table = MdcUnicodeTable::global();
    let mut codes = BTreeSet::new();
    for code in glyphs.codes() {
        if code.ends_with("_BOLD") {
            continue;
        }
        let canonical = glyphs.canonical_code(&code);
        if table.has_unicode(&canonical, true) {
            codes.insert(MdcOrderedCode(canonical));
        }
    }

    let mut entries = Vec::with_capacity(codes.len());
    for MdcOrderedCode(code) in codes {
        let canonical = glyphs.canonical_code(&code);
        let Ok(shape) = glyphs.shape(&canonical) else {
            continue;
        };
        let unicode = table.get_unicode_for(&code, true);
        let approximate = table.is_approximate(&code);
        let displayable = font.is_displayable(&unicode);
        entries.push(CatalogueEntry {
            code,
            shape,
            unicode,
            approximate,
            displayable,
        });
    }
    entries
}

/// Generates the full catalogue PDF bytes and summary statistics.
pub fn render_unicode_catalogue_pdf(
    glyphs: &dyn GlyphProvider,
    font: &TrueTypeFont,
) -> Result<(Vec<u8>, CatalogueSummary), String> {
    let entries = collect_catalogue_entries(glyphs, font);
    render_catalogue_entries_pdf(&entries, glyphs, font)
}

/// Renders an explicit list of [`CatalogueEntry`] items to PDF bytes.
pub fn render_catalogue_entries_pdf(
    entries: &[CatalogueEntry],
    glyphs: &dyn GlyphProvider,
    font: &TrueTypeFont,
) -> Result<(Vec<u8>, CatalogueSummary), String> {
    let jsesh_scale = compute_jsesh_scale(glyphs);
    let unicode_scale = font.a1_scale();

    let column_width =
        (PAGE_WIDTH - 2.0 * MARGIN - (COLUMNS as f64 - 1.0) * COLUMN_GAP) / COLUMNS as f64;
    let rows_per_column = ((PAGE_HEIGHT - 2.0 * MARGIN - HEADER_HEIGHT) / ROW_HEIGHT) as usize;
    let per_page = rows_per_column * COLUMNS;
    let page_count = entries.len().div_ceil(per_page).max(1);

    let mut page_streams = Vec::with_capacity(page_count);
    for page in 0..page_count {
        let mut s = String::new();
        draw_header(&mut s, font.font_name(), page + 1, page_count);
        let first = page * per_page;
        let last = entries.len().min(first + per_page);
        for (idx, entry) in entries[first..last].iter().enumerate() {
            let column = idx / rows_per_column;
            let row = idx % rows_per_column;
            let x = MARGIN + (column as f64) * (column_width + COLUMN_GAP);
            let y = MARGIN + HEADER_HEIGHT + (row as f64) * ROW_HEIGHT;
            draw_entry(
                &mut s,
                entry,
                x,
                y,
                column_width,
                jsesh_scale,
                unicode_scale,
                font,
            );
        }
        page_streams.push(s.into_bytes());
    }

    let pdf = assemble_catalogue_pdf(&page_streams);
    let missing_signs = entries.iter().filter(|e| !e.displayable).count();
    let summary = CatalogueSummary {
        total_signs: entries.len(),
        missing_signs,
        page_count,
        font_name: font.font_name().to_string(),
    };
    Ok((pdf, summary))
}

/// Generates and writes the Unicode catalogue PDF to `output_path`, creating
/// parent directories if needed.
pub fn generate_unicode_catalogue_to_file(
    font_path: &Path,
    output_path: &Path,
    glyphs: Option<&dyn GlyphProvider>,
) -> Result<CatalogueSummary, String> {
    let font = TrueTypeFont::from_file(font_path)?;
    let default_provider;
    let provider: &dyn GlyphProvider = match glyphs {
        Some(p) => p,
        None => {
            default_provider = default_glyph_provider();
            default_provider
        }
    };
    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create output directory: {e}"))?;
        }
    }
    let (pdf, summary) = render_unicode_catalogue_pdf(provider, &font)?;
    std::fs::write(output_path, &pdf)
        .map_err(|e| format!("Failed to write {}: {e}", output_path.display()))?;
    Ok(summary)
}

fn compute_jsesh_scale(glyphs: &dyn GlyphProvider) -> f64 {
    let a1_code = glyphs.canonical_code("A1");
    if let Ok(shape) = glyphs.shape(&a1_code) {
        let bounds = path_bounds(&parse_path(&shape.d));
        if !bounds.is_empty() && bounds.height > 0.0 {
            return SIGN_HEIGHT / bounds.height;
        }
    }
    1.0
}

fn draw_header(out: &mut String, font_name: &str, page: usize, page_count: usize) {
    let baseline = MARGIN + 10.0;
    let title = format!("JSesh signs and their Unicode equivalents \u{2014} Unicode font: {font_name}");
    draw_text(out, "/F1", LABEL_SIZE, BLACK, MARGIN, baseline, &title);

    let page_label = format!("{page} / {page_count}");
    let width = helvetica_width(&page_label, LABEL_SIZE, false);
    draw_text(
        out,
        "/F1",
        LABEL_SIZE,
        BLACK,
        PAGE_WIDTH - MARGIN - width,
        baseline,
        &page_label,
    );

    let rule_y = PAGE_HEIGHT - (MARGIN + HEADER_HEIGHT - 4.0);
    set_stroke_color(out, RULE_COLOR);
    out.push_str(&format!(
        "1 w\n{} {} m\n{} {} l\nS\n",
        pdf_num(MARGIN),
        pdf_num(rule_y),
        pdf_num(PAGE_WIDTH - MARGIN),
        pdf_num(rule_y)
    ));
}

#[allow(clippy::too_many_arguments)]
fn draw_entry(
    out: &mut String,
    entry: &CatalogueEntry,
    x: f64,
    y: f64,
    width: f64,
    jsesh_scale: f64,
    unicode_scale: f64,
    font: &TrueTypeFont,
) {
    let middle = y + ROW_HEIGHT / 2.0;
    let text_color = if !entry.displayable {
        MISSING_COLOR
    } else if entry.approximate {
        APPROXIMATE_COLOR
    } else {
        BLACK
    };

    let code_width = helvetica_width(&entry.code, CODE_SIZE, true).max(0.01);
    let code_size = CODE_SIZE * 1.0_f64.min((CODE_WIDTH - CELL_PADDING) / code_width);
    draw_text(out, "/F2", code_size, text_color, x, middle + 3.0, &entry.code);

    let jsesh_x = x + CODE_WIDTH;
    let unicode_x = jsesh_x + SIGN_BOX_WIDTH + CELL_PADDING;
    let box_top = y + (ROW_HEIGHT - SIGN_HEIGHT) / 2.0;

    let jsesh_segments = transform_path(&parse_path(&entry.shape.d), scaling(jsesh_scale, jsesh_scale));
    fill_in_box(
        out,
        &jsesh_segments,
        jsesh_x,
        box_top,
        BLACK,
        entry.shape.even_odd,
    );

    if entry.displayable {
        let unicode_segments = font.string_outline(&entry.unicode, unicode_scale);
        let glyph_color = if entry.approximate {
            APPROXIMATE_COLOR
        } else {
            BLACK
        };
        fill_in_box(out, &unicode_segments, unicode_x, box_top, glyph_color, false);
    } else {
        set_stroke_color(out, MISSING_COLOR);
        let pdf_y_bottom = PAGE_HEIGHT - (box_top + SIGN_HEIGHT);
        let pdf_y_top = PAGE_HEIGHT - box_top;
        out.push_str(&format!(
            "1 w\n{} {} {} {} re S\n{} {} m\n{} {} l\nS\n",
            pdf_num(unicode_x),
            pdf_num(pdf_y_bottom),
            pdf_num(SIGN_HEIGHT),
            pdf_num(SIGN_HEIGHT),
            pdf_num(unicode_x),
            pdf_num(pdf_y_top),
            pdf_num(unicode_x + SIGN_HEIGHT),
            pdf_num(pdf_y_bottom),
        ));
    }

    let text_x = unicode_x + SIGN_BOX_WIDTH + CELL_PADDING;
    let code_points: Vec<String> = entry
        .unicode
        .chars()
        .map(|c| format!("U+{:04X}", c as u32))
        .collect();
    let mut line_y = middle - (code_points.len() as f64 - 1.0) * 3.5 + 2.0;
    for cp in &code_points {
        draw_text(out, "/F3", SMALL_SIZE, text_color, text_x, line_y, cp);
        line_y += 7.0;
    }

    let rule_y = PAGE_HEIGHT - (y + ROW_HEIGHT);
    set_stroke_color(out, RULE_COLOR);
    out.push_str(&format!(
        "1 w\n{} {} m\n{} {} l\nS\n",
        pdf_num(x),
        pdf_num(rule_y),
        pdf_num(x + width),
        pdf_num(rule_y)
    ));
}

fn fill_in_box(
    out: &mut String,
    segments: &[PathSegment],
    x: f64,
    top: f64,
    color: (u8, u8, u8),
    even_odd: bool,
) {
    let bounds = path_bounds(segments);
    if bounds.is_empty() || bounds.width <= 0.0 || bounds.height <= 0.0 {
        return;
    }
    let scale = 1.0_f64.min((SIGN_BOX_WIDTH / bounds.width).min(SIGN_HEIGHT / bounds.height));
    let w = bounds.width * scale;
    let h = bounds.height * scale;

    let mut m = translation(
        x + (SIGN_BOX_WIDTH - w) / 2.0,
        top + (SIGN_HEIGHT - h) / 2.0,
    );
    m = concatenate(m, scaling(scale, scale));
    m = concatenate(m, translation(-bounds.min_x(), -bounds.min_y()));
    let fitted = transform_path(segments, m);

    set_fill_color(out, color);
    write_pdf_path(out, &fitted, &|px, py| (px, PAGE_HEIGHT - py));
    out.push_str(if even_odd { "f*\n" } else { "f\n" });
}

fn set_fill_color(out: &mut String, (r, g, b): (u8, u8, u8)) {
    out.push_str(&format!(
        "{} {} {} rg\n",
        pdf_num(r as f64 / 255.0),
        pdf_num(g as f64 / 255.0),
        pdf_num(b as f64 / 255.0)
    ));
}

fn set_stroke_color(out: &mut String, (r, g, b): (u8, u8, u8)) {
    out.push_str(&format!(
        "{} {} {} RG\n",
        pdf_num(r as f64 / 255.0),
        pdf_num(g as f64 / 255.0),
        pdf_num(b as f64 / 255.0)
    ));
}

fn draw_text(
    out: &mut String,
    font_res: &str,
    size: f64,
    color: (u8, u8, u8),
    x: f64,
    y_top_down: f64,
    text: &str,
) {
    out.push_str("q\nBT\n");
    out.push_str(&format!("{font_res} {} Tf\n", pdf_num(size)));
    set_fill_color(out, color);
    out.push_str(&format!(
        "1 0 0 1 {} {} Tm\n",
        pdf_num(x),
        pdf_num(PAGE_HEIGHT - y_top_down)
    ));
    out.push_str(&format!("({}) Tj\nET\nQ\n", pdf_encode_winansi(text)));
}

fn pdf_encode_winansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let byte = match ch {
            '\r' | '\n' | '\t' => b' ',
            c if c.is_ascii() && (c as u32) >= 0x20 && (c as u32) <= 0x7E => c as u8,
            '\u{20AC}' => 0x80,
            '\u{201A}' => 0x82,
            '\u{0192}' => 0x83,
            '\u{201E}' => 0x84,
            '\u{2026}' => 0x85,
            '\u{2020}' => 0x86,
            '\u{2021}' => 0x87,
            '\u{02C6}' => 0x88,
            '\u{2030}' => 0x89,
            '\u{0160}' => 0x8A,
            '\u{2039}' => 0x8B,
            '\u{0152}' => 0x8C,
            '\u{017D}' => 0x8E,
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201C}' => 0x93,
            '\u{201D}' => 0x94,
            '\u{2022}' => 0x95,
            '\u{2013}' => 0x96,
            '\u{2014}' => 0x97,
            '\u{02DC}' => 0x98,
            '\u{2122}' => 0x99,
            '\u{0161}' => 0x9A,
            '\u{203A}' => 0x9B,
            '\u{0153}' => 0x9C,
            '\u{017E}' => 0x9E,
            '\u{0178}' => 0x9F,
            c if (0xA0..=0xFF).contains(&(c as u32)) => c as u8,
            _ => b'?',
        };
        match byte {
            b'(' => out.push_str("\\("),
            b')' => out.push_str("\\)"),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7E => out.push(byte as char),
            other => out.push_str(&format!("\\{other:03o}")),
        }
    }
    out
}

/// Standard PDF AFM character widths (1/1000 em) for Helvetica and Helvetica-Bold.
fn helvetica_width(text: &str, size: f64, bold: bool) -> f64 {
    let sum: u32 = text
        .chars()
        .map(|ch| {
            let idx = ch as u32;
            if !(0x20..=0x7E).contains(&idx) {
                return if bold { 611 } else { 556 };
            }
            let widths = if bold {
                &HELVETICA_BOLD_WIDTHS
            } else {
                &HELVETICA_WIDTHS
            };
            widths[(idx - 0x20) as usize] as u32
        })
        .sum();
    (sum as f64) * size / 1000.0
}

// ASCII 0x20..=0x7E standard AFM widths (units of 1/1000 em).
const HELVETICA_WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

const HELVETICA_BOLD_WIDTHS: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611,
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556,
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

fn assemble_catalogue_pdf(page_streams: &[Vec<u8>]) -> Vec<u8> {
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets: Vec<usize> = vec![0];
    let mut push_obj = |body: &[u8], out: &mut Vec<u8>| -> usize {
        let id = offsets.len();
        offsets.push(out.len());
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        if !body.ends_with(b"\n") {
            out.push(b'\n');
        }
        out.extend_from_slice(b"endobj\n");
        id
    };

    // Object IDs: 1=Catalog, 2=Pages, 3=Helvetica, 4=Helvetica-Bold, 5=Courier, 6=Info, 7..=Pages+Streams
    let num_pages = page_streams.len().max(1);
    let first_page_id = 7usize;
    let page_ids: Vec<usize> = (0..num_pages).map(|i| first_page_id + i * 2).collect();
    let kids = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");

    push_obj(b"<< /Type /Catalog /Pages 2 0 R >>", &mut pdf);
    push_obj(
        format!("<< /Type /Pages /Kids [ {kids} ] /Count {num_pages} >>").as_bytes(),
        &mut pdf,
    );
    push_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        &mut pdf,
    );
    push_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
        &mut pdf,
    );
    push_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>",
        &mut pdf,
    );

    let info_dict = format!(
        "<< /Title {} /Creator {} /Producer (jsesh-rust) >>",
        pdf_encode_info_string("JSesh signs and their Unicode equivalents"),
        pdf_encode_info_string("JSesh"),
    );
    let info_id = push_obj(info_dict.as_bytes(), &mut pdf);

    for (idx, stream) in page_streams.iter().enumerate() {
        let content_id = first_page_id + idx * 2 + 1;
        let page_dict = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {content_id} 0 R >>",
            pdf_num(PAGE_WIDTH),
            pdf_num(PAGE_HEIGHT)
        );
        push_obj(page_dict.as_bytes(), &mut pdf);

        let mut content_obj = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
        content_obj.extend_from_slice(stream);
        if !stream.ends_with(b"\n") {
            content_obj.push(b'\n');
        }
        content_obj.extend_from_slice(b"endstream");
        push_obj(&content_obj, &mut pdf);
    }

    let xref_offset = pdf.len();
    let total_objs = offsets.len();
    pdf.extend_from_slice(format!("xref\n0 {total_objs}\n").as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for &off in &offsets[1..] {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {total_objs} /Root 1 0 R /Info {info_id} 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
        )
        .as_bytes(),
    );
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ModelError, ModelResult};
    use std::collections::HashMap;

    struct StubGlyphs {
        shapes: HashMap<String, GlyphShape>,
    }

    impl StubGlyphs {
        fn with_codes(codes: &[&str]) -> Self {
            let mut shapes = HashMap::new();
            for &code in codes {
                shapes.insert(
                    code.to_string(),
                    GlyphShape {
                        d: "M0 0 L10 0 L10 18 L0 18 Z".to_string(),
                        even_odd: false,
                    },
                );
            }
            Self { shapes }
        }
    }

    impl GlyphProvider for StubGlyphs {
        fn canonical_code(&self, code: &str) -> String {
            match code {
                "a1_alias" => "A1".to_string(),
                other => other.to_string(),
            }
        }

        fn shape(&self, code: &str) -> ModelResult<GlyphShape> {
            self.shapes
                .get(code)
                .cloned()
                .ok_or_else(|| ModelError::InvalidMdCCode(code.to_string()))
        }

        fn codes(&self) -> Vec<String> {
            self.shapes.keys().cloned().collect()
        }
    }

    fn push_u16(buf: &mut Vec<u8>, v: u16) {
        buf.extend_from_slice(&v.to_be_bytes());
    }

    fn push_i16(buf: &mut Vec<u8>, v: i16) {
        buf.extend_from_slice(&v.to_be_bytes());
    }

    fn push_u32(buf: &mut Vec<u8>, v: u32) {
        buf.extend_from_slice(&v.to_be_bytes());
    }

    fn encode_simple_glyph(pts: &[(i16, i16, bool)]) -> Vec<u8> {
        let mut out = Vec::new();
        push_i16(&mut out, 1); // 1 contour
        let min_x = pts.iter().map(|p| p.0).min().unwrap_or(0);
        let min_y = pts.iter().map(|p| p.1).min().unwrap_or(0);
        let max_x = pts.iter().map(|p| p.0).max().unwrap_or(0);
        let max_y = pts.iter().map(|p| p.1).max().unwrap_or(0);
        push_i16(&mut out, min_x);
        push_i16(&mut out, min_y);
        push_i16(&mut out, max_x);
        push_i16(&mut out, max_y);
        push_u16(&mut out, (pts.len() - 1) as u16); // endPtsOfContours
        push_u16(&mut out, 0); // instructionLength
        for &(_, _, on_curve) in pts {
            // flags: ON_CURVE (0x01); use 16-bit x and y deltas (bits 0x02, 0x04, 0x10, 0x20 = 0)
            out.push(if on_curve { 0x01 } else { 0x00 });
        }
        let mut prev_x = 0i16;
        for &(x, _, _) in pts {
            push_i16(&mut out, x - prev_x);
            prev_x = x;
        }
        let mut prev_y = 0i16;
        for &(_, y, _) in pts {
            push_i16(&mut out, y - prev_y);
            prev_y = y;
        }
        while out.len() % 2 != 0 {
            out.push(0);
        }
        out
    }

    fn encode_composite_glyph(component_gid: u16, dx: i16, dy: i16) -> Vec<u8> {
        let mut out = Vec::new();
        push_i16(&mut out, -1); // composite
        push_i16(&mut out, 0);
        push_i16(&mut out, 0);
        push_i16(&mut out, 600);
        push_i16(&mut out, 900);
        // ARG_1_AND_2_ARE_WORDS (0x0001) | ARGS_ARE_XY_VALUES (0x0002)
        push_u16(&mut out, 0x0003);
        push_u16(&mut out, component_gid);
        push_i16(&mut out, dx);
        push_i16(&mut out, dy);
        while out.len() % 2 != 0 {
            out.push(0);
        }
        out
    }

    /// Builds a valid minimal TrueType font with:
    /// - gid 0: .notdef (empty)
    /// - gid 1: U+13000 (A1, simple rectangle 0..500 x 0..800)
    /// - gid 2: U+13001 (A2, composite shifting gid 1 by +50,+100)
    /// - gid 3: U+13080 (all-off-curve diamond contour)
    /// - gid 4: U+0041 ('A', BMP format 4)
    fn build_synthetic_ttf(font_name: &str) -> Vec<u8> {
        let mut head = vec![0u8; 54];
        head[18..20].copy_from_slice(&1000u16.to_be_bytes()); // unitsPerEm = 1000
        head[50..52].copy_from_slice(&1i16.to_be_bytes()); // long loca format

        let mut maxp = vec![0u8; 6];
        maxp[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        maxp[4..6].copy_from_slice(&5u16.to_be_bytes()); // 5 glyphs

        let mut hhea = vec![0u8; 36];
        hhea[34..36].copy_from_slice(&5u16.to_be_bytes());

        let mut hmtx = Vec::new();
        for adv in [500u16, 600, 650, 500, 600] {
            push_u16(&mut hmtx, adv);
            push_i16(&mut hmtx, 0);
        }

        let g1 = encode_simple_glyph(&[(0, 0, true), (500, 0, true), (500, 800, true), (0, 800, true)]);
        let g2 = encode_composite_glyph(1, 50, 100);
        let g3 = encode_simple_glyph(&[
            (250, 0, false),
            (500, 250, false),
            (250, 500, false),
            (0, 250, false),
        ]);
        let g4 = encode_simple_glyph(&[(0, 0, true), (400, 0, true), (200, 700, true)]);

        let glyphs = [Vec::new(), g1, g2, g3, g4];
        let mut glyf = Vec::new();
        let mut loca = Vec::new();
        for g in &glyphs {
            push_u32(&mut loca, glyf.len() as u32);
            glyf.extend_from_slice(g);
        }
        push_u32(&mut loca, glyf.len() as u32);

        // cmap with Format 4 (BMP 'A') and Format 12 (SMP U+13000, U+13001, U+13080)
        let mut fmt4 = Vec::new();
        push_u16(&mut fmt4, 4); // format
        push_u16(&mut fmt4, 32); // length
        push_u16(&mut fmt4, 0); // language
        push_u16(&mut fmt4, 4); // segCountX2 (2 segments: 'A' and 0xFFFF)
        push_u16(&mut fmt4, 4);
        push_u16(&mut fmt4, 2);
        push_u16(&mut fmt4, 0);
        push_u16(&mut fmt4, 0x0041); // endCode[0]
        push_u16(&mut fmt4, 0xFFFF); // endCode[1]
        push_u16(&mut fmt4, 0); // reservedPad
        push_u16(&mut fmt4, 0x0041); // startCode[0]
        push_u16(&mut fmt4, 0xFFFF); // startCode[1]
        push_i16(&mut fmt4, 4i16 - 0x0041i16); // idDelta[0] -> gid 4
        push_i16(&mut fmt4, 1); // idDelta[1] -> gid 0
        push_u16(&mut fmt4, 0); // idRangeOffset[0]
        push_u16(&mut fmt4, 0); // idRangeOffset[1]

        let mut fmt12 = Vec::new();
        push_u16(&mut fmt12, 12);
        push_u16(&mut fmt12, 0);
        push_u32(&mut fmt12, 16 + 2 * 12);
        push_u32(&mut fmt12, 0);
        push_u32(&mut fmt12, 2); // 2 groups
        push_u32(&mut fmt12, 0x13000);
        push_u32(&mut fmt12, 0x13001);
        push_u32(&mut fmt12, 1);
        push_u32(&mut fmt12, 0x13080);
        push_u32(&mut fmt12, 0x13080);
        push_u32(&mut fmt12, 3);

        let mut cmap = Vec::new();
        push_u16(&mut cmap, 0); // version
        push_u16(&mut cmap, 2); // numTables
        let fmt4_off = 4 + 16;
        let fmt12_off = fmt4_off + fmt4.len();
        push_u16(&mut cmap, 3);
        push_u16(&mut cmap, 1);
        push_u32(&mut cmap, fmt4_off as u32);
        push_u16(&mut cmap, 3);
        push_u16(&mut cmap, 10);
        push_u32(&mut cmap, fmt12_off as u32);
        cmap.extend_from_slice(&fmt4);
        cmap.extend_from_slice(&fmt12);

        let utf16_name: Vec<u8> = font_name
            .encode_utf16()
            .flat_map(|u| u.to_be_bytes())
            .collect();
        let mut name = Vec::new();
        push_u16(&mut name, 0);
        push_u16(&mut name, 1); // 1 record
        push_u16(&mut name, 6 + 12); // stringOffset
        push_u16(&mut name, 3); // Windows
        push_u16(&mut name, 1);
        push_u16(&mut name, 0x0409);
        push_u16(&mut name, 4); // Full font name
        push_u16(&mut name, utf16_name.len() as u16);
        push_u16(&mut name, 0);
        name.extend_from_slice(&utf16_name);

        let tables: [([u8; 4], Vec<u8>); 8] = [
            (*b"cmap", cmap),
            (*b"glyf", glyf),
            (*b"head", head),
            (*b"hhea", hhea),
            (*b"hmtx", hmtx),
            (*b"loca", loca),
            (*b"maxp", maxp),
            (*b"name", name),
        ];

        let mut out = Vec::new();
        push_u32(&mut out, 0x0001_0000);
        push_u16(&mut out, tables.len() as u16);
        push_u16(&mut out, 128);
        push_u16(&mut out, 3);
        push_u16(&mut out, 0);

        let mut data_offset = 12 + tables.len() * 16;
        for (tag, bytes) in &tables {
            out.extend_from_slice(tag);
            push_u32(&mut out, 0);
            push_u32(&mut out, data_offset as u32);
            push_u32(&mut out, bytes.len() as u32);
            data_offset += (bytes.len() + 3) & !3;
        }
        for (_, bytes) in tables {
            out.extend_from_slice(&bytes);
            while out.len() % 4 != 0 {
                out.push(0);
            }
        }
        out
    }

    #[test]
    fn parses_synthetic_ttf_smp_composite_and_offcurve() {
        let ttf = build_synthetic_ttf("SyntheticGardiner");
        let font = TrueTypeFont::from_bytes(ttf).expect("parse synthetic TTF");

        assert_eq!(font.font_name(), "SyntheticGardiner");
        assert_eq!(font.glyph_id('\u{13000}'), Some(1));
        assert_eq!(font.glyph_id('\u{13001}'), Some(2));
        assert_eq!(font.glyph_id('\u{13080}'), Some(3));
        assert_eq!(font.glyph_id('A'), Some(4));
        assert_eq!(font.glyph_id('\u{13099}'), None);

        // Variation selectors do not block displayability
        assert!(font.is_displayable("\u{13000}\u{FE00}"));
        assert!(!font.is_displayable("\u{13000}\u{13099}"));

        // A1 height = 800 in font units => a1_scale = 26 / 800
        let scale = font.a1_scale();
        assert!((scale - (26.0 / 800.0)).abs() < 1e-6);

        // Composite glyph A2 shifts A1 by (+50, +100) in Y-up font units
        let composite_bounds = path_bounds(&font.string_outline("\u{13001}", 1.0));
        assert!((composite_bounds.width - 500.0).abs() < 1e-6);
        assert!((composite_bounds.height - 800.0).abs() < 1e-6);
        assert!((composite_bounds.min_x() - 50.0).abs() < 1e-6);

        // All-off-curve contour decomposes into 4 quadratic segments + Z
        let offcurve = font.glyph_outline(3);
        assert_eq!(offcurve.len(), 6); // M + 4 Q + Z
        assert!(!path_bounds(&offcurve).is_empty());
    }

    #[test]
    fn imports_bmp_glyphs_from_ttf_as_custom_sign_candidates() {
        let candidates =
            crate::sign_import::inspect_ttf_bytes(&build_synthetic_ttf("SyntheticGardiner"))
                .expect("inspect synthetic TTF");

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].suggested_code, "TTF0041");
        assert!((candidates[0].height - 18.0).abs() < 1e-3);
        assert!(candidates[0].svg.contains("<path"));
    }

    #[test]
    fn rejects_opentype_cff_header() {
        let mut fake_otf = b"OTTO\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
        fake_otf.resize(32, 0);
        let err = TrueTypeFont::from_bytes(fake_otf).unwrap_err();
        assert!(err.contains("OTTO"));
    }

    #[test]
    fn collects_sorts_deduplicates_and_excludes_bold() {
        let font = TrueTypeFont::from_bytes(build_synthetic_ttf("TestFont")).unwrap();
        let glyphs = StubGlyphs::with_codes(&["G17", "A1", "a1_alias", "A1_BOLD", "A2"]);
        let entries = collect_catalogue_entries(&glyphs, &font);
        let codes: Vec<&str> = entries.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(codes, vec!["A1", "A2", "G17"]);
        assert!(entries[0].displayable); // A1 -> U+13000 present
        assert!(entries[1].displayable); // A2 -> U+13001 present
        assert!(!entries[2].displayable); // G17 -> U+13171 absent
    }

    #[test]
    fn renders_multipage_pdf_with_colors_and_metrics() {
        let font = TrueTypeFont::from_bytes(build_synthetic_ttf("TestFont")).unwrap();
        let glyphs = StubGlyphs::with_codes(&["A1"]);

        // 45 entries => 2 pages (40 per page on A4 2-column layout)
        let mut entries = Vec::new();
        for i in 0..45 {
            entries.push(CatalogueEntry {
                code: format!("A{}", i + 1),
                shape: GlyphShape {
                    d: "M0 0 L10 0 L10 18 L0 18 Z".to_string(),
                    even_odd: i % 2 == 1,
                },
                unicode: if i <= 1 {
                    "\u{13000}".to_string()
                } else {
                    "\u{13099}".to_string()
                },
                approximate: i == 1,
                displayable: i <= 1,
            });
        }

        let (pdf, summary) = render_catalogue_entries_pdf(&entries, &glyphs, &font).unwrap();
        assert_eq!(summary.total_signs, 45);
        assert_eq!(summary.page_count, 2);
        assert_eq!(summary.missing_signs, 43);

        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4\n"));
        assert!(text.contains("%%EOF"));
        assert!(text.contains("/Count 2"));
        assert!(text.contains("/MediaBox [0 0 595 842]"));
        assert!(text.contains("/BaseFont /Helvetica"));
        assert!(text.contains("/BaseFont /Helvetica-Bold"));
        assert!(text.contains("/BaseFont /Courier"));
        assert!(text.contains("Unicode font: TestFont"));
        assert!(text.contains("(1 / 2) Tj"));
        assert!(text.contains("(2 / 2) Tj"));
        assert!(text.contains("(U+13000) Tj"));
        assert!(text.contains("0.784 0 0 RG")); // missing color stroke
        assert!(text.contains("0 0.502 0 rg")); // approximate color fill
        assert!(text.contains("f*\n")); // even_odd shape rule
    }
}

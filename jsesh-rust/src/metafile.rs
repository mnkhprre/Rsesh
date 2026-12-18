//! Vector picture formats of old office programs: EMF, WMF and Mac PICT.
//!
//! These are ports of the `Graphics2D` implementations of jvectclipboard
//! (`org.qenherkhopeshef.graphics.emf.EMFGraphics2D`,
//! `org.qenherkhopeshef.graphics.wmf.WMFGraphics2D` and
//! `org.qenherkhopeshef.graphics.pict.MacPictGraphics2D`, version 8.3), which
//! JSesh 7.11 used for its "Export as EMF / WMF / MacPict" commands. The
//! records, their order and their rounding are those of the Java classes,
//! including their oddities (the brush style and hatch fields of the WMF and
//! EMF brushes are swapped, the WMF header counts records as "objects"…),
//! so that the same drawing calls give the same bytes.
//!
//! Each `…Graphics` type keeps the part of the `Graphics2D` state those
//! classes use: a scaling transform, the colour, the background colour and
//! the stroke. A shape is either a rectangle (`Rectangle2D`, which WMF and
//! PICT draw with a rectangle record) or a path, given by its
//! `PathIterator` segments.
//!
//! jvectclipboard is by Serge Rosmorduc, under the GNU Lesser General Public
//! License v2.1.

use crate::awt_geom::area::rect_segments;
use crate::awt_geom::curve::{SEG_CLOSE, SEG_CUBICTO, SEG_LINETO, SEG_MOVETO, SEG_QUADTO};
use crate::awt_geom::path::flatten;
use crate::awt_geom::stroker::{create_stroked_shape, JOIN_MITER};
use crate::awt_geom::{Area, Segment, WIND_NON_ZERO};

/// An opaque colour, as `java.awt.Color` (the alpha is not used by these
/// formats).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
    pub const WHITE: Rgb = Rgb {
        r: 255,
        g: 255,
        b: 255,
    };

    pub const fn new(r: u8, g: u8, b: u8) -> Rgb {
        Rgb { r, g, b }
    }

    /// `Color.getRGB()`: `0xFFrrggbb`.
    fn argb(self) -> i32 {
        (0xFF00_0000u32 | (self.r as u32) << 16 | (self.g as u32) << 8 | self.b as u32) as i32
    }

    /// `WMFDeviceContext.buildColor(Color)`: a `COLORREF`, `0x00bbggrr`.
    fn colorref(self) -> i64 {
        (self.r as i64) | (self.g as i64) << 8 | (self.b as i64) << 16
    }
}

/// `new BasicStroke(width, cap, JOIN_MITER, 10f)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub width: f32,
    pub cap: i32,
}

/// A shape given to `fill` or `draw`.
#[derive(Debug, Clone, Copy)]
pub enum Shape<'a> {
    /// A `Rectangle2D`.
    Rect { x: f64, y: f64, w: f64, h: f64 },
    /// Any other shape: its `getPathIterator(null)` segments and winding
    /// rule.
    Path {
        segments: &'a [Segment],
        winding_rule: i32,
    },
}

impl Shape<'_> {
    fn segments(&self) -> Vec<Segment> {
        match *self {
            Shape::Rect { x, y, w, h } => rect_segments(x, y, w, h),
            Shape::Path { segments, .. } => segments.to_vec(),
        }
    }

    fn winding_rule(&self) -> i32 {
        match *self {
            Shape::Rect { .. } => WIND_NON_ZERO,
            Shape::Path { winding_rule, .. } => winding_rule,
        }
    }
}

/// The drawing operations shared by the three formats.
pub trait MetafileGraphics {
    fn set_color(&mut self, color: Rgb);
    fn color(&self) -> Rgb;
    fn set_background(&mut self, color: Rgb);
    fn set_stroke(&mut self, stroke: Stroke);
    /// `Graphics2D.scale(sx, sy)`.
    fn scale(&mut self, sx: f64, sy: f64);
    fn fill(&mut self, shape: &Shape);
    fn draw(&mut self, shape: &Shape);
    /// `dispose()` on the top-level graphics, then the file's bytes.
    fn finish(self: Box<Self>) -> Vec<u8>;

    /// `BaseGraphics2D.clearRect`: fills a `Rectangle2D.Float` with the
    /// background colour.
    fn clear_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let saved = self.color();
        let background = self.background();
        self.set_color(background);
        self.fill(&Shape::Rect {
            x: x as f32 as f64,
            y: y as f32 as f64,
            w: w as f32 as f64,
            h: h as f32 as f64,
        });
        self.set_color(saved);
    }

    fn background(&self) -> Rgb;
}

/// The common `Graphics2D` state.
#[derive(Debug, Clone, Copy)]
struct State {
    /// `AffineTransform` scale factors (the transform is only ever scaled).
    sx: f64,
    sy: f64,
    color: Rgb,
    background: Rgb,
    stroke: Stroke,
}

impl State {
    fn new() -> State {
        State {
            sx: 1.0,
            sy: 1.0,
            color: Rgb::BLACK,
            background: Rgb::WHITE,
            stroke: Stroke {
                width: 1.0,
                cap: crate::awt_geom::stroker::CAP_SQUARE,
            },
        }
    }

    /// `getTransform().transform(p, null)`.
    fn transform(&self, x: f64, y: f64) -> (f64, f64) {
        (x * self.sx, y * self.sy)
    }

    /// `getStroke().createStrokedShape(shape)`.
    fn stroked(&self, shape: &Shape) -> Vec<Segment> {
        create_stroked_shape(
            &shape.segments(),
            self.stroke.width,
            self.stroke.cap,
            JOIN_MITER,
            10.0,
        )
        .segments()
    }
}

/// `Math.round(double)`.
fn java_round(a: f64) -> i64 {
    if a.is_nan() {
        return 0;
    }
    let f = a.floor();
    let r = if a - f >= 0.5 { f + 1.0 } else { f };
    r as i64
}

/// `(short) (int) a`.
fn to_short(a: f64) -> i16 {
    (a as i32) as i16
}

/// `RandomAccessByteArray` / `SimpleByteBuffer`: bytes written at a
/// position that can be moved back.
#[derive(Debug, Default)]
struct Bytes {
    data: Vec<u8>,
    pos: usize,
}

impl Bytes {
    fn seek(&mut self, pos: usize) {
        self.pos = pos;
    }

    fn write(&mut self, b: u8) {
        if self.pos >= self.data.len() {
            self.data.resize(self.pos, 0);
            self.data.push(b);
        } else {
            self.data[self.pos] = b;
        }
        self.pos += 1;
    }

    /// `RandomAccessStreamUtils.writeU16` / `writeS16`.
    fn le16(&mut self, v: i32) {
        self.write(v as u8);
        self.write((v >> 8) as u8);
    }

    /// `RandomAccessStreamUtils.writeU32` / `writeS32`.
    fn le32(&mut self, v: i64) {
        let v = v as u32;
        for i in 0..4 {
            self.write((v >> (8 * i)) as u8);
        }
    }

    /// `SimpleByteBuffer.writeShortBigEndian`.
    fn be16(&mut self, v: i32) {
        self.write((v >> 8) as u8);
        self.write(v as u8);
    }

    /// `SimpleByteBuffer.writeIntBigEndian`.
    fn be32(&mut self, v: i32) {
        for i in (0..4).rev() {
            self.write((v >> (8 * i)) as u8);
        }
    }
}

/// The polygons of a filled shape, as WMF and PICT draw them: the shape is
/// turned into an `Area`, flattened with a precision of 0.05, cut at each
/// `moveTo` and `closePath`, and sorted by their leftmost point. A polygon
/// is drawn with the foreground colour when its signed area is positive,
/// with the background otherwise; both are swapped when the total area is
/// negative.
fn fill_polygons(shape: &Shape) -> (Vec<Vec<(f64, f64)>>, bool) {
    let area = match Area::from_segments(&shape.segments(), shape.winding_rule()) {
        Ok(area) => area,
        Err(_) => return (Vec::new(), false),
    };
    let flat = flatten(&area.segments(), 0.05, 10);
    let mut polygons: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut current: Vec<(f64, f64)> = Vec::new();
    for seg in &flat {
        let c = seg.coords;
        match seg.kind {
            SEG_CLOSE => polygons.push(std::mem::take(&mut current)),
            SEG_CUBICTO => current.extend([(c[0], c[1]), (c[2], c[3]), (c[4], c[5])]),
            SEG_LINETO => current.push((c[0], c[1])),
            SEG_MOVETO => {
                if !current.is_empty() {
                    polygons.push(std::mem::take(&mut current));
                }
                current.push((c[0], c[1]));
            }
            SEG_QUADTO => current.extend([(c[0], c[1]), (c[2], c[3])]),
            _ => {}
        }
    }
    if !current.is_empty() {
        polygons.push(current);
    }
    if polygons.is_empty() {
        return (polygons, false);
    }
    let mut total = 0.0;
    for p in &polygons {
        total += algebric_area(p);
    }
    // `Arrays.sort` on `SortablePolygon`s: a stable sort on the smallest x.
    let min_x = |p: &Vec<(f64, f64)>| {
        let mut m = p.first().map_or(0.0, |q| q.0);
        for q in p.iter().skip(1) {
            if q.0 < m {
                m = q.0;
            }
        }
        m
    };
    polygons.sort_by(|a, b| {
        let d = min_x(a) - min_x(b);
        if d < 0.0 {
            std::cmp::Ordering::Less
        } else if d > 0.0 {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });
    (polygons, total < 0.0)
}

/// `GeometryUtils.algebricArea`: twice the signed area of a polygon.
fn algebric_area(points: &[(f64, f64)]) -> f64 {
    let mut area = 0.0;
    if let Some(&first) = points.first() {
        let mut previous = first;
        for &p in &points[1..] {
            area += (p.0 - previous.0) * (p.1 + previous.1);
            previous = p;
        }
        area += (first.0 - previous.0) * (first.1 + previous.1);
    }
    area
}

// ============================================================
// EMF
// ============================================================

/// `EMFDeviceContext.EMFHeader`.
#[derive(Debug)]
struct EmfHeader {
    record_size: i32,
    bounds_right: i64,
    bounds_bottom: i64,
    frame_right: i64,
    frame_bottom: i64,
    metafile_size: i32,
    number_of_records: i32,
    num_of_handles: i16,
    width_dev_pixels: i64,
    height_dev_pixels: i64,
    width_dev_mm: i64,
    height_dev_mm: i64,
    comment: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy)]
struct EmfPen {
    pen: i16,
    brush: i16,
}

/// `EMFDeviceContext`.
#[derive(Debug)]
struct EmfDeviceContext {
    objects: Vec<bool>,
    out: Bytes,
    header: EmfHeader,
}

impl EmfDeviceContext {
    fn new(width: i64, height: i64, description: Option<&str>, comment: Option<&str>) -> Self {
        let mut dc = EmfDeviceContext {
            objects: vec![false],
            out: Bytes::default(),
            header: EmfHeader {
                record_size: 88,
                bounds_right: (width as f64).ceil() as i32 as i64,
                bounds_bottom: (height as f64).ceil() as i32 as i64,
                frame_right: 1000,
                frame_bottom: 1000,
                metafile_size: 88,
                number_of_records: 1,
                num_of_handles: 1,
                width_dev_pixels: 1000,
                height_dev_pixels: 1000,
                width_dev_mm: 10,
                height_dev_mm: 10,
                comment: None,
            },
        };
        dc.set_device_point_size(0.01);
        if description.is_some() || comment.is_some() {
            dc.prepare_comment_array(description, comment);
        }
        dc.write_header();
        dc
    }

    fn set_device_point_size(&mut self, size: f64) {
        let h = &mut self.header;
        h.frame_right = (h.bounds_right as f64 * size * 100.0).ceil() as i64;
        h.frame_bottom = (h.bounds_bottom as f64 * size * 100.0).ceil() as i64;
        h.width_dev_mm = (h.width_dev_pixels as f64 * size).ceil() as i64;
        h.height_dev_mm = (h.height_dev_pixels as f64 * size).ceil() as i64;
    }

    fn prepare_comment_array(&mut self, description: Option<&str>, comment: Option<&str>) {
        let description = match (description, comment) {
            (None, Some(_)) => "org.qenherkhopeshef",
            (d, _) => d.unwrap_or(""),
        };
        let comment = comment.unwrap_or("");
        let mut bytes = Vec::new();
        for u in description.encode_utf16() {
            bytes.extend(u.to_le_bytes());
        }
        bytes.extend([0, 0]);
        for u in comment.encode_utf16() {
            bytes.extend(u.to_le_bytes());
        }
        bytes.extend([0, 0, 0, 0]);
        // EMFHeader.setComment
        let len = bytes.len() as i32;
        self.header.metafile_size = self.header.metafile_size.wrapping_add(len);
        self.header.record_size = self.header.record_size.wrapping_add(len);
        if len % 4 != 0 {
            self.header.metafile_size = self.header.metafile_size.wrapping_add(2);
            self.header.record_size = self.header.record_size.wrapping_add(2);
        }
        self.header.comment = Some(bytes);
    }

    fn write_header(&mut self) {
        let h = &self.header;
        let out = &mut self.out;
        out.seek(0);
        out.le32(1);
        out.le32(h.record_size as i64);
        out.le32(0);
        out.le32(0);
        out.le32(h.bounds_right);
        out.le32(h.bounds_bottom);
        out.le32(0);
        out.le32(0);
        out.le32(h.frame_right);
        out.le32(h.frame_bottom);
        out.le32(0x464D_4520);
        out.le32(0x10000);
        out.le32(h.metafile_size as i64);
        out.le32(h.number_of_records as i64);
        out.le16(h.num_of_handles as i32);
        out.le16(0);
        match &h.comment {
            None => {
                out.le32(0);
                out.le32(0);
            }
            Some(c) => {
                out.le32(c.len() as i64 / 2);
                out.le32(88);
            }
        }
        out.le32(0);
        out.le32(h.width_dev_pixels);
        out.le32(h.height_dev_pixels);
        out.le32(h.width_dev_mm);
        out.le32(h.height_dev_mm);
        if let Some(c) = &h.comment {
            for &b in c {
                out.write(b);
            }
            if c.len() % 4 != 0 {
                out.write(0);
                out.write(0);
            }
        }
    }

    fn add_record_with_byte_number(&mut self, kind: i64, bytes: i64) {
        let size = 8 + bytes;
        self.header.number_of_records += 1;
        self.header.metafile_size = (self.header.metafile_size as i64 + size) as i32;
        self.out.le32(kind);
        self.out.le32(size);
    }

    fn add_record(&mut self, kind: i64, dwords: i64) {
        self.add_record_with_byte_number(kind, dwords * 4);
    }

    fn add_command(&mut self, kind: i64) {
        self.add_record(kind, 0);
    }

    fn add_command_x(&mut self, kind: i64, x: i64) {
        self.add_record(kind, 1);
        self.out.le32(x);
    }

    fn add_command_xy(&mut self, kind: i64, x: i64, y: i64) {
        self.add_record(kind, 2);
        self.out.le32(x);
        self.out.le32(y);
    }

    fn alloc_object(&mut self) -> i16 {
        let mut i = 1;
        while i < self.objects.len() && self.objects[i] {
            i += 1;
        }
        if i == self.objects.len() {
            self.objects.push(true);
        } else {
            self.objects[i] = true;
        }
        self.header.num_of_handles = self.header.num_of_handles.wrapping_add(1);
        i as i16
    }

    fn write_color(&mut self, color: i32) {
        self.out.write(((color & 0xFF_0000) >> 16) as u8);
        self.out.write(((color & 0xFF00) >> 8) as u8);
        self.out.write((color & 0xFF) as u8);
        self.out.write(0);
    }

    fn create_pen(&mut self, style: i32, width: i32, color: i64) -> i16 {
        self.add_record_with_byte_number(38, 20);
        let n = self.alloc_object();
        self.out.le32(n as i64);
        self.out.le32(style as i64);
        self.out.le32(width as i64);
        self.out.le32(0);
        self.write_color(color as i32);
        n
    }

    fn create_brush(&mut self, style: i64, color: i64, hatch: i64) -> i16 {
        self.add_record_with_byte_number(39, 16);
        let n = self.alloc_object();
        self.out.le32(n as i64);
        self.out.le32(hatch);
        self.write_color(color as i32);
        self.out.le32(style);
        n
    }

    /// `createFillPen(long)`: `createPenBrush(5, 0, c, 1, c, 0)`.
    fn create_fill_pen(&mut self, color: i64) -> EmfPen {
        let pen = self.create_pen(5, 0, color);
        let brush = self.create_brush(1, color, 0);
        EmfPen { pen, brush }
    }

    fn select_pen(&mut self, pen: EmfPen) {
        self.add_command_x(37, pen.pen as i64);
        self.add_command_x(37, pen.brush as i64);
    }

    fn delete_object(&mut self, n: i16) {
        if let Some(slot) = self.objects.get_mut(n as usize) {
            *slot = false;
        }
        self.add_command_x(40, n as i64);
    }

    fn free_pen(&mut self, pen: EmfPen) {
        self.delete_object(pen.pen);
        self.delete_object(pen.brush);
    }

    fn poly_bezier_to(&mut self, points: &[(i64, i64)]) {
        self.add_record(5, points.len() as i64 * 2 + 1 + 4);
        let (mut minx, mut miny, mut maxx, mut maxy) = (0i64, 0i64, 0i64, 0i64);
        for &(x, y) in points {
            if x > maxx {
                maxx = x;
            }
            if x < minx {
                minx = x;
            }
            if y > maxy {
                maxy = y;
            }
            if y < miny {
                miny = y;
            }
        }
        self.out.le32(minx);
        self.out.le32(miny);
        self.out.le32(maxx);
        self.out.le32(maxy);
        self.out.le32(points.len() as i64);
        for &(x, y) in points {
            self.out.le32(x);
            self.out.le32(y);
        }
    }

    fn fill_path(&mut self) {
        self.add_record_with_byte_number(62, 16);
        self.out.le32(0);
        self.out.le32(0);
        self.out.le32(0x7FFF_FFFF);
        self.out.le32(0x7FFF_FFFF);
    }

    fn close_metafile(mut self) -> Vec<u8> {
        self.add_record(14, 3);
        self.out.le32(0);
        self.out.le32(16);
        self.out.le32(20);
        self.write_header();
        self.out.data
    }
}

/// `EMFGraphics2D`: EMF in units of 1/35.3 of a point (hundredths of a
/// millimetre), the whole file built as it is drawn.
#[derive(Debug)]
pub struct EmfGraphics {
    dc: EmfDeviceContext,
    state: State,
}

impl EmfGraphics {
    const DEVICE_SCALE: f64 = 35.3;

    /// `new EMFGraphics2D(file, dimension, description, comment)`.
    pub fn new(width: f64, height: f64, description: Option<&str>, comment: Option<&str>) -> Self {
        let w = width.ceil() as i32 as i64;
        let h = height.ceil() as i32 as i64;
        let dev_w = (w as f64 * Self::DEVICE_SCALE).ceil() as i32;
        let dev_h = (h as f64 * Self::DEVICE_SCALE).ceil() as i32;
        let mut dc = EmfDeviceContext::new(dev_w as i64, dev_h as i64, description, comment);
        dc.add_command_xy(10, 0, 0);
        dc.add_command_xy(9, dev_w as i64, dev_h as i64);
        EmfGraphics {
            dc,
            state: State::new(),
        }
    }

    fn device_coords(&self, x: f64, y: f64) -> (i64, i64) {
        let (x, y) = self.state.transform(x, y);
        (
            java_round(x * Self::DEVICE_SCALE),
            java_round(y * Self::DEVICE_SCALE),
        )
    }

    fn fill_segments(&mut self, segments: &[Segment]) {
        let pen = self.dc.create_fill_pen(self.state.color.argb() as i64);
        self.dc.select_pen(pen);
        self.dc.add_command(59);
        let mut last = self.device_coords(0.0, 0.0);
        let mut start = self.device_coords(0.0, 0.0);
        let mut open = false;
        for seg in segments {
            let c = seg.coords;
            match seg.kind {
                SEG_CLOSE => {
                    self.dc.add_command(61);
                    open = false;
                    last = start;
                }
                SEG_CUBICTO => {
                    let points = [
                        self.device_coords(c[0], c[1]),
                        self.device_coords(c[2], c[3]),
                        self.device_coords(c[4], c[5]),
                    ];
                    self.dc.poly_bezier_to(&points);
                    last = points[2];
                    open = true;
                }
                SEG_LINETO => {
                    last = self.device_coords(c[0], c[1]);
                    self.dc.add_command_xy(54, last.0, last.1);
                    open = true;
                }
                SEG_MOVETO => {
                    if open {
                        self.dc.add_command(61);
                        open = false;
                    }
                    start = self.device_coords(c[0], c[1]);
                    last = start;
                    self.dc.add_command_xy(27, start.0, start.1);
                }
                SEG_QUADTO => {
                    let p1 = self.device_coords(c[0], c[1]);
                    let p2 = self.device_coords(c[2], c[3]);
                    let points = [
                        (
                            last.0 + 2 * (p1.0 - last.0) / 3,
                            last.1 + 2 * (p1.1 - last.1) / 3,
                        ),
                        (p2.0 + 2 * (p1.0 - p2.0) / 3, p2.1 + 2 * (p1.1 - p2.1) / 3),
                        p2,
                    ];
                    last = p2;
                    self.dc.poly_bezier_to(&points);
                    open = true;
                }
                _ => {}
            }
        }
        self.dc.add_command(60);
        self.dc.fill_path();
        self.dc.free_pen(pen);
    }
}

impl MetafileGraphics for EmfGraphics {
    fn set_color(&mut self, color: Rgb) {
        self.state.color = color;
    }

    fn color(&self) -> Rgb {
        self.state.color
    }

    fn set_background(&mut self, color: Rgb) {
        self.state.background = color;
    }

    fn background(&self) -> Rgb {
        self.state.background
    }

    fn set_stroke(&mut self, stroke: Stroke) {
        self.state.stroke = stroke;
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.state.sx *= sx;
        self.state.sy *= sy;
    }

    fn fill(&mut self, shape: &Shape) {
        self.fill_segments(&shape.segments());
    }

    fn draw(&mut self, shape: &Shape) {
        let stroked = self.state.stroked(shape);
        self.fill_segments(&stroked);
    }

    fn finish(self: Box<Self>) -> Vec<u8> {
        self.dc.close_metafile()
    }
}

// ============================================================
// WMF
// ============================================================

#[derive(Debug, Clone, Copy)]
struct WmfPen {
    pen: i16,
    brush: i16,
}

/// `WMFDeviceContext`, with its placeable (Aldus) header.
#[derive(Debug)]
struct WmfDeviceContext {
    objects: Vec<bool>,
    out: Bytes,
    right: i32,
    bottom: i32,
    file_size: i64,
    num_of_objects: i16,
    max_record_size: i64,
}

impl WmfDeviceContext {
    fn new(width: f64, height: f64) -> Self {
        let mut dc = WmfDeviceContext {
            objects: Vec::new(),
            out: Bytes::default(),
            right: width.ceil() as i32,
            bottom: height.ceil() as i32,
            file_size: 9,
            num_of_objects: 0,
            max_record_size: 0,
        };
        dc.write_header();
        dc
    }

    fn write_header(&mut self) {
        const KEY: i64 = -1_698_247_209;
        const INCH: i16 = 1440;
        // PlaceableMetaHeader.compute_checksum
        let words: [i16; 9] = [
            (KEY & 255) as i16,
            ((KEY & 0xFF00) >> 16) as i16,
            0,
            0,
            self.right as i16,
            self.bottom as i16,
            INCH,
            0,
            0,
        ];
        let mut checksum: i16 = 0;
        for w in words {
            checksum ^= w;
        }
        let out = &mut self.out;
        out.le32(KEY);
        out.le16(0);
        out.le16(0);
        out.le16(0);
        out.le16(self.right);
        out.le16(self.bottom);
        out.le16(INCH as i32);
        out.le32(0);
        out.le16(checksum as i32);
        // WindowsMetaHeader
        out.le16(1);
        out.le16(9);
        out.le16(0x300);
        out.le32(self.file_size);
        out.le16(self.num_of_objects as i32);
        out.le32(self.max_record_size);
        out.le16(0);
    }

    fn add_record(&mut self, code: i16, params: i32) {
        let size = 3 + params;
        self.num_of_objects = self.num_of_objects.wrapping_add(1);
        if self.max_record_size < size as i64 {
            self.max_record_size = size as i64;
        }
        self.file_size += size as i64;
        self.out.le32(size as i64);
        self.out.le16(code as i32);
    }

    fn add_command_x(&mut self, code: i16, x: i16) {
        self.add_record(code, 1);
        self.out.le16(x as i32);
    }

    fn add_command_xy(&mut self, code: i16, x: i16, y: i16) {
        self.add_record(code, 2);
        self.out.le16(y as i32);
        self.out.le16(x as i32);
    }

    fn add_command_l(&mut self, code: i16, l: i64) {
        self.add_record(code, 2);
        self.out.le32(l);
    }

    fn alloc_object(&mut self) -> i16 {
        let mut i = 0;
        while i < self.objects.len() && self.objects[i] {
            i += 1;
        }
        if i == self.objects.len() {
            self.objects.push(true);
        } else {
            self.objects[i] = true;
        }
        i as i16
    }

    fn create_pen_indirect(&mut self, style: i32, width: i16, color: i64) -> i16 {
        self.add_record(762, 5);
        self.out.le16(style);
        self.out.le16(width as i32);
        self.out.le16(0);
        self.out.le32(color);
        self.alloc_object()
    }

    fn create_brush_indirect(&mut self, style: i16, color: i64, hatch: i32) -> i16 {
        self.add_record(764, 4);
        self.out.le16(hatch);
        self.out.le32(color);
        self.out.le16(style as i32);
        self.alloc_object()
    }

    fn create_pen_brush(
        &mut self,
        pen_style: i32,
        width: i16,
        pen_color: i64,
        brush_style: i16,
        brush_color: i64,
        hatch: i32,
    ) -> WmfPen {
        let pen = self.create_pen_indirect(pen_style, width, pen_color);
        let brush = self.create_brush_indirect(brush_style, brush_color, hatch);
        WmfPen { pen, brush }
    }

    fn select_object(&mut self, n: i16) {
        self.add_command_x(301, n);
    }

    fn select_pen(&mut self, pen: WmfPen) {
        self.select_object(pen.pen);
        self.select_object(pen.brush);
    }

    fn delete_object(&mut self, n: i16) {
        if let Some(slot) = self.objects.get_mut(n as usize) {
            *slot = false;
        }
        self.add_command_x(496, n);
    }

    fn free_pen(&mut self, pen: WmfPen) {
        self.delete_object(pen.pen);
        self.delete_object(pen.brush);
    }

    fn polygon(&mut self, points: &[(i16, i16)]) {
        let n = points.len() as i16;
        self.add_record(804, 2 * n as i32 + 1);
        self.out.le16(n as i32);
        for &(x, y) in points.iter().take(n.max(0) as usize) {
            self.out.le16(x as i32);
            self.out.le16(y as i32);
        }
    }

    fn rectangle(&mut self, left: i16, top: i16, right: i16, bottom: i16) {
        self.add_record(1051, 4);
        self.out.le16(bottom as i32);
        self.out.le16(right as i32);
        self.out.le16(top as i32);
        self.out.le16(left as i32);
    }

    fn close(mut self) -> Vec<u8> {
        self.add_record(0, 0);
        self.out.seek(0);
        self.write_header();
        self.out.data
    }
}

/// `WMFGraphics2D`: a placeable WMF in twips (1/20 of a point).
#[derive(Debug)]
pub struct WmfGraphics {
    dc: WmfDeviceContext,
    state: State,
    /// `currentLineWidth`, set by `setStroke` only.
    line_width: f32,
}

impl WmfGraphics {
    const BASE_SCALE: f64 = 20.0;

    /// `new WMFGraphics2D(file, dimension)`.
    pub fn new(width: f64, height: f64) -> Self {
        let w = width * Self::BASE_SCALE;
        let h = height * Self::BASE_SCALE;
        let mut dc = WmfDeviceContext::new(w, h);
        let mut state = State::new();
        state.sx = Self::BASE_SCALE;
        state.sy = Self::BASE_SCALE;
        // writeHeader
        dc.add_command_xy(523, 0, 0);
        dc.add_command_xy(524, to_short(w), to_short(h));
        dc.add_record(30, 0);
        dc.add_command_l(260, 13);
        dc.add_command_l(513, 0);
        dc.add_command_x(258, 1);
        dc.create_pen_indirect(0, 20, 0);
        dc.select_object(0);
        dc.create_brush_indirect(0, 0, 0);
        dc.select_object(1);
        dc.add_command_x(262, 2);
        WmfGraphics {
            dc,
            state,
            line_width: 0.0,
        }
    }

    fn device_coords(&self, x: f64, y: f64) -> (i16, i16) {
        let (x, y) = self.state.transform(x, y);
        (to_short(x), to_short(y))
    }

    fn create_fill_pen(&mut self, color: Rgb) -> WmfPen {
        let c = color.colorref();
        self.dc.create_pen_brush(5, 0, c, 1, c, 0)
    }

    fn fill_polygon(&mut self, polygon: &[(f64, f64)], pen: WmfPen) {
        if polygon.is_empty() {
            return;
        }
        let points: Vec<(i16, i16)> = polygon
            .iter()
            .map(|&(x, y)| self.device_coords(x, y))
            .collect();
        self.dc.select_pen(pen);
        self.dc.polygon(&points);
    }
}

impl MetafileGraphics for WmfGraphics {
    fn set_color(&mut self, color: Rgb) {
        self.state.color = color;
    }

    fn color(&self) -> Rgb {
        self.state.color
    }

    fn set_background(&mut self, color: Rgb) {
        self.state.background = color;
    }

    fn background(&self) -> Rgb {
        self.state.background
    }

    fn set_stroke(&mut self, stroke: Stroke) {
        self.state.stroke = stroke;
        self.line_width = stroke.width;
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.state.sx *= sx;
        self.state.sy *= sy;
    }

    fn fill(&mut self, shape: &Shape) {
        let mut fg = self.create_fill_pen(self.state.color);
        let mut bg = self.create_fill_pen(self.state.background);
        if let Shape::Rect { x, y, w, h } = *shape {
            let p1 = self.device_coords(x, y);
            let p2 = self.device_coords(x + w, y + h);
            self.dc.select_pen(fg);
            self.dc.rectangle(p1.0, p1.1, p2.0, p2.1);
        } else {
            let (polygons, swap) = fill_polygons(shape);
            if !polygons.is_empty() {
                if swap {
                    std::mem::swap(&mut fg, &mut bg);
                }
                for polygon in &polygons {
                    let pen = if algebric_area(polygon) > 0.0 { fg } else { bg };
                    self.fill_polygon(polygon, pen);
                }
            }
        }
        self.dc.free_pen(fg);
        self.dc.free_pen(bg);
    }

    fn draw(&mut self, shape: &Shape) {
        let width = to_short(self.line_width as f64 * self.state.sy);
        let c = self.state.color.colorref();
        let pen = self.dc.create_pen_brush(0, width, c, 1, c, 1);
        self.dc.select_pen(pen);
        let mut last: Option<(i16, i16)> = None;
        for seg in flatten(&shape.segments(), 0.05, 10) {
            let c = seg.coords;
            match seg.kind {
                SEG_CLOSE => {
                    if let Some(p) = last {
                        self.dc.add_command_xy(531, p.0, p.1);
                    }
                }
                SEG_CUBICTO => {
                    for i in 0..3 {
                        let p = self.device_coords(c[2 * i], c[2 * i + 1]);
                        self.dc.add_command_xy(531, p.0, p.1);
                    }
                }
                SEG_LINETO => {
                    let p = self.device_coords(c[0], c[1]);
                    self.dc.add_command_xy(531, p.0, p.1);
                }
                SEG_MOVETO => {
                    let p = self.device_coords(c[0], c[1]);
                    last = Some(p);
                    self.dc.add_command_xy(532, p.0, p.1);
                }
                SEG_QUADTO => {
                    for i in 0..2 {
                        let p = self.device_coords(c[2 * i], c[2 * i + 1]);
                        self.dc.add_command_xy(531, p.0, p.1);
                    }
                }
                _ => {}
            }
        }
        self.dc.free_pen(pen);
    }

    fn finish(mut self: Box<Self>) -> Vec<u8> {
        self.dc.add_command_x(295, -1);
        self.dc.close()
    }
}

// ============================================================
// Mac PICT
// ============================================================

/// `MacPictDeviceContext.MPRectangle`.
#[derive(Debug, Clone, Copy, Default)]
struct PictRect {
    min_x: i16,
    min_y: i16,
    max_x: i16,
    max_y: i16,
}

impl PictRect {
    fn add(&mut self, x: i16, y: i16) {
        if self.min_x > x {
            self.min_x = x;
        }
        if self.min_y > y {
            self.min_y = y;
        }
        if self.max_x < x {
            self.max_x = x;
        }
        if self.max_y < y {
            self.max_y = y;
        }
    }
}

/// `MacPictDeviceContext`: a version 2 PICT file, with its 512 bytes of
/// empty file header, in 2048 dpi units.
#[derive(Debug)]
struct PictDeviceContext {
    buffer: Bytes,
    bounding_box: PictRect,
    inner_bb_pos: usize,
    clip_pos: usize,
}

impl PictDeviceContext {
    const DPI: i32 = 2048;

    fn new() -> Self {
        let mut dc = PictDeviceContext {
            buffer: Bytes::default(),
            bounding_box: PictRect::default(),
            inner_bb_pos: 0,
            clip_pos: 0,
        };
        let b = &mut dc.buffer;
        b.seek(512);
        for _ in 0..5 {
            b.be16(0);
        }
        b.be16(0x0011);
        b.be16(0x02FF);
        b.be16(0x0C00);
        b.be16(-2);
        b.be16(0);
        b.be32(Self::DPI << 16);
        b.be32(Self::DPI << 16);
        dc.inner_bb_pos = dc.buffer.pos;
        for _ in 0..6 {
            dc.buffer.be16(0);
        }
        dc.buffer.be16(0x0001);
        dc.buffer.be16(10);
        dc.clip_pos = dc.buffer.pos;
        for _ in 0..4 {
            dc.buffer.be16(0);
        }
        dc
    }

    fn write_point(&mut self, (x, y): (i16, i16)) {
        self.buffer.be16(y as i32);
        self.buffer.be16(x as i32);
    }

    fn set_foreground_color(&mut self, (r, g, b): (i32, i32, i32)) {
        self.buffer.be16(0x1A);
        self.buffer.be16(r);
        self.buffer.be16(g);
        self.buffer.be16(b);
    }

    fn paint_rectangle(&mut self, p1: (i16, i16), p2: (i16, i16)) {
        self.buffer.be16(0x31);
        self.write_point(p1);
        self.write_point(p2);
    }

    fn fill_poly(&mut self, points: &[(i16, i16)]) {
        self.buffer.be16(0x74);
        self.buffer.be16(2 * (5 + 2 * points.len() as i32));
        if let Some(&(x0, y0)) = points.first() {
            let (mut min_x, mut min_y, mut max_x, mut max_y) = (x0, y0, x0, y0);
            for &(x, y) in &points[1..] {
                if min_x > x {
                    min_x = x;
                }
                if max_x < x {
                    max_x = x;
                }
                if min_y > y {
                    min_y = y;
                }
                if max_y < y {
                    max_y = y;
                }
            }
            self.buffer.be16(min_y as i32);
            self.buffer.be16(min_x as i32);
            self.buffer.be16(max_y as i32);
            self.buffer.be16(max_x as i32);
            for &p in points {
                self.write_point(p);
                self.bounding_box.add(p.0, p.1);
            }
        } else {
            for _ in 0..4 {
                self.buffer.be16(0);
            }
        }
    }

    /// Writes a rectangle (y, x, y, x) at `pos`, then comes back.
    fn write_rect_at(&mut self, pos: usize, r: PictRect) {
        let saved = self.buffer.pos;
        self.buffer.seek(pos);
        self.buffer.be16(r.min_y as i32);
        self.buffer.be16(r.min_x as i32);
        self.buffer.be16(r.max_y as i32);
        self.buffer.be16(r.max_x as i32);
        self.buffer.seek(saved);
    }

    fn close_picture(mut self) -> Vec<u8> {
        self.buffer.be16(0x00FF);
        self.buffer.seek(512);
        let size = self.buffer.data.len() as i32 - 512;
        self.buffer.be16(size);
        let bb = self.bounding_box;
        self.buffer.be16(bb.min_y as i32);
        self.buffer.be16(bb.min_x as i32);
        self.buffer.be16(bb.max_y as i32);
        self.buffer.be16(bb.max_x as i32);
        let (inner, clip) = (self.inner_bb_pos, self.clip_pos);
        self.write_rect_at(inner, bb);
        self.write_rect_at(clip, bb);
        self.buffer.data
    }
}

/// `MacPictGraphics2D`: a PICT 2 picture at 2048 dpi.
#[derive(Debug)]
pub struct PictGraphics {
    dc: PictDeviceContext,
    state: State,
}

impl Default for PictGraphics {
    fn default() -> Self {
        Self::new()
    }
}

impl PictGraphics {
    const DEVICE_SCALE: f64 = 28.444444444444443;

    /// `new MacPictGraphics2D()`.
    pub fn new() -> Self {
        PictGraphics {
            dc: PictDeviceContext::new(),
            state: State::new(),
        }
    }

    fn device_coords(&self, x: f64, y: f64) -> (i16, i16) {
        let (x, y) = self.state.transform(x, y);
        (
            to_short(x * Self::DEVICE_SCALE),
            to_short(y * Self::DEVICE_SCALE),
        )
    }

    /// `build48bitColor`.
    fn color48(c: Rgb) -> (i32, i32, i32) {
        ((c.r as i32) << 8, (c.g as i32) << 8, (c.b as i32) << 8)
    }

    fn fill_polygon(&mut self, polygon: &[(f64, f64)], color: (i32, i32, i32)) {
        if polygon.is_empty() {
            return;
        }
        let points: Vec<(i16, i16)> = polygon
            .iter()
            .map(|&(x, y)| self.device_coords(x, y))
            .collect();
        self.dc.set_foreground_color(color);
        self.dc.fill_poly(&points);
    }

    fn fill_segments(&mut self, shape: &Shape) {
        if let Shape::Rect { x, y, w, h } = *shape {
            let p1 = self.device_coords(x, y);
            let p2 = self.device_coords(x + w, y + h);
            self.dc
                .set_foreground_color(Self::color48(self.state.color));
            self.dc.paint_rectangle(p1, p2);
            return;
        }
        let (polygons, swap) = fill_polygons(shape);
        if polygons.is_empty() {
            return;
        }
        let (mut fg, mut bg) = (
            Self::color48(self.state.color),
            Self::color48(self.state.background),
        );
        if swap {
            std::mem::swap(&mut fg, &mut bg);
        }
        for polygon in &polygons {
            let color = if algebric_area(polygon) > 0.0 { fg } else { bg };
            self.fill_polygon(polygon, color);
        }
    }
}

impl MetafileGraphics for PictGraphics {
    fn set_color(&mut self, color: Rgb) {
        self.state.color = color;
    }

    fn color(&self) -> Rgb {
        self.state.color
    }

    fn set_background(&mut self, color: Rgb) {
        self.state.background = color;
    }

    fn background(&self) -> Rgb {
        self.state.background
    }

    fn set_stroke(&mut self, stroke: Stroke) {
        self.state.stroke = stroke;
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.state.sx *= sx;
        self.state.sy *= sy;
    }

    fn fill(&mut self, shape: &Shape) {
        self.fill_segments(shape);
    }

    fn draw(&mut self, shape: &Shape) {
        let stroked = self.state.stroked(shape);
        self.fill_segments(&Shape::Path {
            segments: &stroked,
            winding_rule: WIND_NON_ZERO,
        });
    }

    fn finish(self: Box<Self>) -> Vec<u8> {
        self.dc.close_picture()
    }
}

/// Wraps the graphics of a format and writes down every call made to it, one
/// per line, so that the same calls can be replayed on jvectclipboard's
/// Java classes and the bytes compared. Lines: `N format width height
/// hex(comment)`, then `C r g b` (colour), `B r g b` (background), `S width
/// cap` (stroke), `K sx sy` (scale), `X x y w h` (clearRect), and `F`/`D`
/// (fill/draw) followed by `R x y w h` or `P winding count` and the
/// segments (type, then coordinates).
pub struct Recorder {
    inner: Box<dyn MetafileGraphics>,
    log: std::rc::Rc<std::cell::RefCell<String>>,
}

impl Recorder {
    pub fn new(
        inner: Box<dyn MetafileGraphics>,
        log: std::rc::Rc<std::cell::RefCell<String>>,
    ) -> Recorder {
        Recorder { inner, log }
    }

    fn line(&self, text: String) {
        let mut log = self.log.borrow_mut();
        log.push_str(&text);
        log.push('\n');
    }

    fn shape(&self, op: &str, shape: &Shape) {
        match *shape {
            Shape::Rect { x, y, w, h } => self.line(format!("{op}R {x:?} {y:?} {w:?} {h:?}")),
            Shape::Path {
                segments,
                winding_rule,
            } => {
                let mut text = format!("{op}P {winding_rule} {}", segments.len());
                for seg in segments {
                    let n = crate::awt_geom::path::coord_count(seg.kind);
                    text.push_str(&format!(" {}", seg.kind));
                    for c in &seg.coords[..n] {
                        text.push_str(&format!(" {c:?}"));
                    }
                }
                self.line(text);
            }
        }
    }
}

impl MetafileGraphics for Recorder {
    fn set_color(&mut self, color: Rgb) {
        self.line(format!("C {} {} {}", color.r, color.g, color.b));
        self.inner.set_color(color);
    }

    fn color(&self) -> Rgb {
        self.inner.color()
    }

    fn set_background(&mut self, color: Rgb) {
        self.line(format!("B {} {} {}", color.r, color.g, color.b));
        self.inner.set_background(color);
    }

    fn background(&self) -> Rgb {
        self.inner.background()
    }

    fn set_stroke(&mut self, stroke: Stroke) {
        self.line(format!("S {:?} {}", stroke.width, stroke.cap));
        self.inner.set_stroke(stroke);
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.line(format!("K {sx:?} {sy:?}"));
        self.inner.scale(sx, sy);
    }

    fn fill(&mut self, shape: &Shape) {
        self.shape("F", shape);
        self.inner.fill(shape);
    }

    fn draw(&mut self, shape: &Shape) {
        self.shape("D", shape);
        self.inner.draw(shape);
    }

    fn clear_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.line(format!("X {x} {y} {w} {h}"));
        let saved = self.inner.color();
        let background = self.inner.background();
        self.inner.set_color(background);
        self.inner.fill(&Shape::Rect {
            x: x as f32 as f64,
            y: y as f32 as f64,
            w: w as f32 as f64,
            h: h as f32 as f64,
        });
        self.inner.set_color(saved);
    }

    fn finish(self: Box<Self>) -> Vec<u8> {
        self.inner.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<Segment> {
        let mut s = rect_segments(1.0, 2.0, 3.0, 4.0);
        // Keep it a path rather than a rectangle.
        s.truncate(6);
        s
    }

    #[test]
    fn java_round_matches_math_round() {
        assert_eq!(java_round(2.5), 3);
        assert_eq!(java_round(-2.5), -2);
        assert_eq!(java_round(0.49999999999999994), 0);
        assert_eq!(java_round(-0.5), 0);
    }

    #[test]
    fn emf_header_and_eof() {
        let mut g: Box<dyn MetafileGraphics> =
            Box::new(EmfGraphics::new(10.0, 20.0, Some("JSesh"), Some("A1")));
        g.clear_rect(0, 0, 11, 21);
        let bytes = g.finish();
        assert_eq!(&bytes[0..4], &[1, 0, 0, 0]);
        assert_eq!(&bytes[40..44], b" EMF");
        let size = u32::from_le_bytes(bytes[48..52].try_into().unwrap()) as usize;
        assert_eq!(size, bytes.len());
        // EMR_EOF
        assert_eq!(&bytes[bytes.len() - 20..bytes.len() - 16], &[14, 0, 0, 0]);
    }

    #[test]
    fn wmf_sizes_are_consistent() {
        let mut g: Box<dyn MetafileGraphics> = Box::new(WmfGraphics::new(10.0, 20.0));
        let segs = square();
        g.fill(&Shape::Path {
            segments: &segs,
            winding_rule: WIND_NON_ZERO,
        });
        let bytes = g.finish();
        assert_eq!(&bytes[0..4], &[0xD7, 0xCD, 0xC6, 0x9A]);
        let words = u32::from_le_bytes(bytes[28..32].try_into().unwrap()) as usize;
        assert_eq!(words * 2 + 22, bytes.len());
        assert_eq!(&bytes[bytes.len() - 6..], &[3, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn pict_has_header_and_end() {
        let mut g: Box<dyn MetafileGraphics> = Box::new(PictGraphics::new());
        let segs = square();
        g.fill(&Shape::Path {
            segments: &segs,
            winding_rule: WIND_NON_ZERO,
        });
        let bytes = g.finish();
        assert!(bytes[..512].iter().all(|&b| b == 0));
        let size = u16::from_be_bytes([bytes[512], bytes[513]]) as usize;
        assert_eq!(size, bytes.len() - 512);
        assert_eq!(&bytes[bytes.len() - 2..], &[0, 0xFF]);
    }
}

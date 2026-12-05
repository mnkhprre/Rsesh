//! Drawing of cartouches, serekhs, hwts, fortified enclosures, and circular
//! enclosures as SVG: faithful Rust port of `jsesh.render.elements.cartouche`
//! and `jsesh-js/packages/core/src/render/cartouches.ts`.

use crate::mdc::symbols::CartoucheType;
use crate::render::style::{compute_cartouche_part_length, JSeshStyle};
use crate::render::svg_writer::{filled_path, stroked_path, PathBuilder};
use crate::render::view::{Point, TextDirection, TextOrientation};

#[allow(clippy::too_many_arguments)]
pub fn draw_cartouche(
    ctype: CartoucheType,
    start_part: u8,
    end_part: u8,
    style: &JSeshStyle,
    width: f64,
    height: f64,
    color: &str,
    direction: TextDirection,
    orientation: TextOrientation,
) -> String {
    let mut drawer = CartoucheDrawer::new(style, direction, orientation, width, height, color);
    let horizontal = orientation == TextOrientation::Horizontal;
    match ctype {
        CartoucheType::Castle => {
            if horizontal {
                drawer.enclosure_horizontal(start_part, end_part)
            } else {
                drawer.enclosure_vertical(start_part, end_part)
            }
        }
        CartoucheType::Serekh => {
            if horizontal {
                drawer.serekh_horizontal(ctype, start_part, end_part)
            } else {
                drawer.serekh_vertical(ctype, start_part, end_part)
            }
        }
        CartoucheType::Hwt => {
            if horizontal {
                drawer.hwt_horizontal(ctype, start_part, end_part)
            } else {
                drawer.hwt_vertical(ctype, start_part, end_part)
            }
        }
        CartoucheType::CircularEnclosure => {
            if horizontal {
                drawer.circular_horizontal(ctype, start_part, end_part)
            } else {
                drawer.circular_vertical(ctype, start_part, end_part)
            }
        }
        CartoucheType::Cartouche => {
            if horizontal {
                drawer.normal_horizontal(ctype, start_part, end_part)
            } else {
                drawer.normal_vertical(ctype, start_part, end_part)
            }
        }
    }
}

struct CartoucheDrawer<'a> {
    style: &'a JSeshStyle,
    direction: TextDirection,
    orientation: TextOrientation,
    width: f64,
    height: f64,
    color: &'a str,
    lines: PathBuilder,
    fine_lines: PathBuilder,
    fills: PathBuilder,
}

impl<'a> CartoucheDrawer<'a> {
    fn new(
        style: &'a JSeshStyle,
        direction: TextDirection,
        orientation: TextOrientation,
        width: f64,
        height: f64,
        color: &'a str,
    ) -> Self {
        Self {
            style,
            direction,
            orientation,
            width,
            height,
            color,
            lines: PathBuilder::new(),
            fine_lines: PathBuilder::new(),
            fills: PathBuilder::new(),
        }
    }

    fn finish(&self) -> String {
        let g = &self.style.geometry;
        let mut out = String::new();
        out.push_str(&stroked_path(
            self.lines.as_str(),
            self.color,
            g.cartouche_line_width,
        ));
        out.push_str(&stroked_path(
            self.fine_lines.as_str(),
            self.color,
            g.fine_line_width,
        ));
        out.push_str(&filled_path(self.fills.as_str(), self.color, false));
        out
    }

    fn line(&mut self, a: Point, b: Point) {
        self.lines.line(a.x, a.y, b.x, b.y);
    }

    fn sides(&self, start_part: u8, end_part: u8) -> (u8, u8) {
        if self.direction == TextDirection::LeftToRight {
            (start_part, end_part)
        } else {
            (end_part, start_part)
        }
    }

    fn part_len(&self, ctype: CartoucheType, part: u8) -> f64 {
        compute_cartouche_part_length(self.style, ctype, part)
    }

    fn horizontal_corners(&self, w1: f64, w2: f64) -> (Point, Point, Point, Point) {
        let d = self.style.geometry.cartouche_line_width * 0.5;
        (
            Point::new(w1, d),
            Point::new(w1, self.height - d),
            Point::new(self.width - w2, d),
            Point::new(self.width - w2, self.height - d),
        )
    }

    fn vertical_corners(&self, w1: f64, w2: f64) -> (Point, Point, Point, Point) {
        let d = self.style.geometry.cartouche_line_width * 0.5;
        (
            Point::new(self.width - d, w1),
            Point::new(d, w1),
            Point::new(self.width - d, self.height - d - w2),
            Point::new(d, self.height - d - w2),
        )
    }

    // ---- Normal cartouche ----

    fn normal_horizontal(&mut self, ctype: CartoucheType, start: u8, end: u8) -> String {
        let g = &self.style.geometry;
        let (left_el, right_el) = self.sides(start, end);
        let (p1, p2, p3, p4) =
            self.horizontal_corners(self.part_len(ctype, left_el), self.part_len(ctype, right_el));
        let dx = g.cartouche_line_width * 0.5;
        let loop_skip = g.cartouche_loop_length / 3.0;
        if left_el != 0 {
            let mut p0x = dx;
            if left_el == 2 {
                p0x += g.cartouche_line_width;
                self.lines.line(dx * 1.5, p1.y, dx * 1.5, p2.y);
            }
            self.lines.move_to(p1.x, p1.y).curve_to(
                p0x - loop_skip,
                p1.y,
                p0x - loop_skip,
                p2.y,
                p2.x,
                p2.y,
            );
        }
        self.line(p1, p3);
        self.line(p2, p4);
        if right_el != 0 {
            let mut p0x = -dx;
            if right_el == 2 {
                p0x -= g.cartouche_line_width;
                self.lines
                    .line(self.width - dx * 1.5, p3.y, self.width - dx * 1.5, p4.y);
            }
            self.lines.move_to(p3.x, p3.y).curve_to(
                self.width + loop_skip + p0x,
                p3.y,
                self.width + loop_skip + p0x,
                p4.y,
                p4.x,
                p4.y,
            );
        }
        self.finish()
    }

    fn normal_vertical(&mut self, ctype: CartoucheType, start: u8, end: u8) -> String {
        let g = &self.style.geometry;
        let w1 = self.part_len(ctype, start);
        let w2 = self.part_len(ctype, end);
        let dy = g.cartouche_line_width * 0.5;
        let dx = dy;
        let p1 = Point::new(self.width - dx, w1);
        let p2 = Point::new(dx, w1);
        let p3 = Point::new(self.width - dx, self.height - w2);
        let p4 = Point::new(dx, self.height - w2);
        let loop_skip = g.cartouche_loop_length / 3.0;
        if start != 0 {
            let mut p0x = dy;
            if start == 2 {
                p0x += g.cartouche_line_width;
                self.lines.line(p2.x, dy * 1.5, p1.x, dy * 1.5);
            }
            self.lines.move_to(p1.x, p1.y).curve_to(
                p1.x,
                p0x - loop_skip,
                p2.x,
                p0x - loop_skip,
                p2.x,
                p2.y,
            );
        }
        self.line(p1, p3);
        self.line(p2, p4);
        if end != 0 {
            let mut p0x = -dy;
            if end == 2 {
                p0x -= g.cartouche_line_width;
                self.lines
                    .line(p4.x, self.height - dy * 1.5, p3.x, self.height - dy * 1.5);
            }
            self.lines.move_to(p3.x, p3.y).curve_to(
                p3.x,
                self.height + loop_skip + p0x,
                p4.x,
                self.height + loop_skip + p0x,
                p4.x,
                p4.y,
            );
        }
        self.finish()
    }

    // ---- Hwt ----

    fn hwt_horizontal(&mut self, ctype: CartoucheType, start: u8, end: u8) -> String {
        let d = self.style.geometry.cartouche_line_width * 0.5;
        let (left_el, right_el) = self.sides(start, end);
        let (p1, p2, p3, p4) =
            self.horizontal_corners(self.part_len(ctype, left_el), self.part_len(ctype, right_el));
        if left_el != 0 {
            self.draw_hut_end(left_el, Point::new(d, d), Point::new(d, self.height - d), p1, p2);
        }
        self.line(p1, p3);
        self.line(p2, p4);
        if right_el != 0 {
            self.draw_hut_end(
                right_el,
                Point::new(self.width - d, d),
                Point::new(self.width - d, self.height - d),
                p3,
                p4,
            );
        }
        self.finish()
    }

    fn hwt_vertical(&mut self, ctype: CartoucheType, start: u8, end: u8) -> String {
        let d = self.style.geometry.cartouche_line_width * 0.5;
        let (p1, p2, p3, p4) =
            self.vertical_corners(self.part_len(ctype, start), self.part_len(ctype, end));
        if start != 0 {
            self.draw_hut_end(start, Point::new(self.width - d, d), Point::new(d, d), p1, p2);
        }
        self.line(p1, p3);
        self.line(p2, p4);
        if end != 0 {
            self.draw_hut_end(
                end,
                Point::new(self.width - d, self.height - d),
                Point::new(d, self.height - d),
                p3,
                p4,
            );
        }
        self.finish()
    }

    fn draw_hut_end(&mut self, mut part: u8, pa: Point, pb: Point, p1: Point, p2: Point) {
        if part == 0 {
            return;
        }
        let g = &self.style.geometry;
        let mut x_sign = 1.0_f64;
        let mut y_sign = 1.0_f64;
        self.line(pa, pb);
        self.line(pa, p1);
        self.line(pb, p2);
        let sq = g.hwt_square_size - g.cartouche_line_width * 0.5;
        let horizontal = self.orientation == TextOrientation::Horizontal;
        if horizontal {
            if p1.x < pa.x {
                x_sign = -1.0;
            }
        } else {
            if pa.x < pb.x {
                x_sign = -1.0;
            }
            if p1.y > pa.y {
                y_sign = -1.0;
            }
            if self.direction != TextDirection::LeftToRight {
                if part == 2 {
                    part = 3;
                } else if part == 3 {
                    part = 2;
                }
            }
        }
        if part == 2 {
            let pca = if horizontal {
                Point::new(pb.x, pb.y - sq)
            } else {
                Point::new(pb.x, pb.y - sq * y_sign)
            };
            let pcb = Point::new(pb.x + x_sign * sq, pb.y);
            let pc = if horizontal {
                Point::new(pb.x + x_sign * sq, pb.y - sq)
            } else {
                Point::new(pb.x + x_sign * sq, pb.y - sq * y_sign)
            };
            self.line(pca, pc);
            self.line(pc, pcb);
        } else if part == 3 {
            let (pca, pcb, pc) = if horizontal {
                (
                    Point::new(pa.x, pa.y + sq),
                    Point::new(pa.x + x_sign * sq, pa.y),
                    Point::new(pa.x + x_sign * sq, p1.y + sq),
                )
            } else {
                (
                    Point::new(pa.x, pa.y - sq * y_sign),
                    Point::new(pa.x - x_sign * sq, pa.y),
                    Point::new(pa.x - x_sign * sq, pa.y - sq * y_sign),
                )
            };
            self.line(pca, pc);
            self.line(pc, pcb);
        }
    }

    // ---- Serekh ----

    fn serekh_horizontal(&mut self, ctype: CartoucheType, start: u8, end: u8) -> String {
        let d = self.style.geometry.cartouche_line_width * 0.5;
        let (left_el, right_el) = self.sides(start, end);
        let (p1, p2, p3, p4) =
            self.horizontal_corners(self.part_len(ctype, left_el), self.part_len(ctype, right_el));
        if left_el != 0 {
            let pa = Point::new(d, d);
            let pb = Point::new(d, self.height - d);
            if left_el == 1 {
                self.draw_hut_end(1, pa, pb, p1, p2);
            } else {
                self.draw_serekh_end(p1, p2, pa, pb);
            }
        }
        self.line(p1, p3);
        self.line(p2, p4);
        if right_el != 0 {
            let pa = Point::new(self.width - d, d);
            let pb = Point::new(self.width - d, self.height - d);
            if right_el == 1 {
                self.draw_hut_end(1, pa, pb, p3, p4);
            } else {
                self.draw_serekh_end(p3, p4, pa, pb);
            }
        }
        self.finish()
    }

    fn serekh_vertical(&mut self, ctype: CartoucheType, start: u8, end: u8) -> String {
        let d = self.style.geometry.cartouche_line_width * 0.5;
        let (p1, p2, p3, p4) =
            self.vertical_corners(self.part_len(ctype, start), self.part_len(ctype, end));
        if start != 0 {
            let pb = Point::new(d, d);
            let pa = Point::new(self.width - d, d);
            if start == 1 {
                self.draw_hut_end(1, pa, pb, p1, p2);
            } else {
                self.draw_serekh_end(p1, p2, pa, pb);
            }
        }
        self.line(p1, p3);
        self.line(p2, p4);
        if end != 0 {
            let pb = Point::new(d, self.height - d);
            let pa = Point::new(self.width - d, self.height - d);
            if end == 1 {
                self.draw_hut_end(1, pa, pb, p3, p4);
            } else {
                self.draw_serekh_end(p3, p4, pa, pb);
            }
        }
        self.finish()
    }

    fn draw_serekh_end(&mut self, p1: Point, p2: Point, pa: Point, pb: Point) {
        self.line(p1, pa);
        self.line(p2, pb);
        if self.orientation == TextOrientation::Horizontal {
            let dx = pa.x - p1.x;
            let dy = p2.y - p1.y;
            let l1 = p1.x + dx * 0.1;
            let l2 = p1.x + dx * 0.3;
            let l3 = p1.x + dx * 0.4;
            self.lines.line(l1, p1.y, l1, p2.y);
            self.fine_lines.line(l2, p1.y, l2, p2.y);
            self.fine_lines.line(l3, p1.y, l3, p2.y);
            let rx = p1.x + dx * 0.5;
            let mut i = 1;
            while i < 10 {
                let y1 = p1.y + 0.1 * dy * (i as f64);
                let y2 = p1.y + 0.1 * dy * ((i + 1) as f64);
                let y3 = p1.y + 0.1 * dy * ((i + 2) as f64);
                self.fine_lines.line(rx, y1, pa.x, y1);
                self.fine_lines.line(rx, y3, pa.x, y3);
                self.fine_lines.line(rx, y1, rx, y3);
                let inner_x = rx + 0.2 * (pa.x - rx);
                self.fine_lines.line(inner_x, y2, pa.x, y2);
                i += 3;
            }
        } else {
            let dx = p2.x - p1.x;
            let dy = pa.y - p1.y;
            let l1 = p1.y + dy * 0.1;
            let l2 = p1.y + dy * 0.3;
            let l3 = p1.y + dy * 0.4;
            self.lines.line(p1.x, l1, p2.x, l1);
            self.fine_lines.line(p1.x, l2, p2.x, l2);
            self.fine_lines.line(p1.x, l3, p2.x, l3);
            let ry = p1.y + dy * 0.5;
            let mut i = 1;
            while i < 10 {
                let x1 = p1.x + 0.1 * dx * (i as f64);
                let x2 = p1.x + 0.1 * dx * ((i + 1) as f64);
                let x3 = p1.x + 0.1 * dx * ((i + 2) as f64);
                self.fine_lines.line(x1, ry, x1, pa.y);
                self.fine_lines.line(x3, ry, x3, pa.y);
                self.fine_lines.line(x1, ry, x3, ry);
                let inner_y = ry + 0.2 * (pa.y - ry);
                self.fine_lines.line(x2, inner_y, x2, pa.y);
                i += 3;
            }
        }
    }

    // ---- Fortified enclosure (Castle) ----

    fn enclosure_horizontal(&mut self, start: u8, end: u8) -> String {
        let (left_el, right_el) = self.sides(start, end);
        self.draw_enclosure(true, true, left_el != 0, right_el != 0);
        self.finish()
    }

    fn enclosure_vertical(&mut self, start: u8, end: u8) -> String {
        self.draw_enclosure(start != 0, end != 0, true, true);
        self.finish()
    }

    fn draw_enclosure(
        &mut self,
        draw_top: bool,
        draw_bottom: bool,
        draw_left: bool,
        draw_right: bool,
    ) {
        let g = &self.style.geometry;
        let bl = g.bastion_length;
        let bw = g.bastion_depth;
        let mut top_x = 0.0;
        let mut top_y = 0.0;
        let mut inner_w = self.width;
        let mut inner_h = self.height;
        if draw_left {
            top_x += bw;
            inner_w -= bw;
        }
        if draw_top {
            top_y += bw;
            inner_h -= bw;
        }
        if draw_bottom {
            inner_h -= bw;
        }
        if draw_right {
            inner_w -= bw;
        }
        let tl = Point::new(top_x, top_y);
        let bl_pt = Point::new(tl.x, tl.y + inner_h);
        let tr = Point::new(tl.x + inner_w, tl.y);
        let br = Point::new(tl.x + inner_w, bl_pt.y);
        let (h_num, h_skip) = self.bastion_info(inner_w);
        let (v_num, v_skip) = self.bastion_info(inner_h);

        if draw_top {
            self.line(tl, tr);
            let mut x = tl.x + h_skip + bl;
            for _ in 0..h_num {
                self.fills.rect(x, tr.y - bw, bl, bw);
                x += bl + h_skip;
            }
        }
        if draw_bottom {
            self.line(bl_pt, br);
            let mut x = bl_pt.x + h_skip + bl;
            for _ in 0..h_num {
                self.fills.rect(x, bl_pt.y, bl, bw);
                x += bl + h_skip;
            }
        }
        if draw_left {
            self.line(tl, bl_pt);
            let mut y = tl.y + v_skip + bl;
            for _ in 0..v_num {
                self.fills.rect(tl.x - bw, y, bw, bl);
                y += bl + v_skip;
            }
        }
        if draw_right {
            self.line(tr, br);
            let mut y = tr.y + v_skip + bl;
            for _ in 0..v_num {
                self.fills.rect(tr.x, y, bw, bl);
                y += bl + v_skip;
            }
        }
        if draw_top && draw_left {
            let (x, y) = (tl.x - bw, tl.y - bw);
            self.fills.rect(x, y, bw + bl, bw);
            self.fills.rect(x, y, bw, bw + bl);
        }
        if draw_bottom && draw_left {
            let (x, y) = (tl.x - bw, bl_pt.y);
            self.fills.rect(x, y - bl, bw, bl);
            self.fills.rect(x, y, bw + bl, bw);
        }
        if draw_top && draw_right {
            let (x, y) = (tr.x, tr.y - bw);
            self.fills.rect(x - bl, y, bw + bl, bw);
            self.fills.rect(x, y, bw, bw + bl);
        }
        if draw_bottom && draw_right {
            let (x, y) = (tr.x, br.y);
            self.fills.rect(x, y - bl, bw, bl);
            self.fills.rect(x - bl, y, bw + bl, bw);
        }
    }

    fn bastion_info(&self, available: f64) -> (i32, f64) {
        let bw = self.style.geometry.bastion_length;
        let mut n = ((available - 3.0 * bw) / (2.0 * bw)).trunc() as i32;
        if n <= 1 {
            return (0, 0.0);
        }
        let skip = (available - ((n + 2) as f64) * bw) / ((n + 1) as f64);
        if n < 0 {
            n = 0;
        }
        (n, skip)
    }

    // ---- Circular enclosure ----

    fn circular_horizontal(&mut self, ctype: CartoucheType, start: u8, end: u8) -> String {
        let g = &self.style.geometry;
        let (left_el, right_el) = self.sides(start, end);
        let (p1, p2, p3, p4) =
            self.horizontal_corners(self.part_len(ctype, left_el), self.part_len(ctype, right_el));
        let dx = g.cartouche_line_width * 0.5;
        let loop_skip = g.cartouche_loop_length / 3.0;
        let center = Point::new(self.width * 0.5, self.height * 0.5);
        let left_c = if left_el != 0 {
            let c1 = Point::new(dx - loop_skip, p1.y);
            let c2 = Point::new(dx - loop_skip, p2.y);
            self.lines.move_to(p1.x, p1.y).curve_to(c1.x, c1.y, c2.x, c2.y, p2.x, p2.y);
            Some((c1, c2))
        } else {
            None
        };
        self.line(p1, p3);
        self.line(p2, p4);
        let right_c = if right_el != 0 {
            let c1 = Point::new(self.width + loop_skip - dx, p3.y);
            let c2 = Point::new(self.width + loop_skip - dx, p4.y);
            self.lines.move_to(p3.x, p3.y).curve_to(c1.x, c1.y, c2.x, c2.y, p4.x, p4.y);
            Some((c1, c2))
        } else {
            None
        };
        self.bastion_row(p1, p3, 0.0, -1.0);
        self.bastion_row(p2, p4, 0.0, 1.0);
        if let Some((c1, c2)) = left_c {
            self.bastions_along_cubic(p1, c1, c2, p2, center);
        }
        if let Some((c1, c2)) = right_c {
            self.bastions_along_cubic(p3, c1, c2, p4, center);
        }
        self.finish()
    }

    fn circular_vertical(&mut self, ctype: CartoucheType, start: u8, end: u8) -> String {
        let g = &self.style.geometry;
        let (p1, p2, p3, p4) =
            self.vertical_corners(self.part_len(ctype, start), self.part_len(ctype, end));
        let d = g.cartouche_line_width * 0.5;
        let loop_skip = g.cartouche_line_width / 3.0;
        let center = Point::new(self.width * 0.5, self.height * 0.5);
        let top_c = if start != 0 {
            let c1 = Point::new(p1.x, d - loop_skip);
            let c2 = Point::new(p2.x, d - loop_skip);
            self.lines.move_to(p1.x, p1.y).curve_to(c1.x, c1.y, c2.x, c2.y, p2.x, p2.y);
            Some((c1, c2))
        } else {
            None
        };
        self.line(p1, p3);
        self.line(p2, p4);
        let bottom_c = if end != 0 {
            let c1 = Point::new(p3.x, self.height + loop_skip - d);
            let c2 = Point::new(p4.x, self.height + loop_skip - d);
            self.lines.move_to(p3.x, p3.y).curve_to(c1.x, c1.y, c2.x, c2.y, p4.x, p4.y);
            Some((c1, c2))
        } else {
            None
        };
        self.bastion_row(p1, p3, 1.0, 0.0);
        self.bastion_row(p2, p4, -1.0, 0.0);
        if let Some((c1, c2)) = top_c {
            self.bastions_along_cubic(p1, c1, c2, p2, center);
        }
        if let Some((c1, c2)) = bottom_c {
            self.bastions_along_cubic(p3, c1, c2, p4, center);
        }
        self.finish()
    }

    fn bastion_radius(&self) -> f64 {
        self.style.geometry.cartouche_line_width * 1.5
    }

    fn bastion_row(&mut self, start: Point, end: Point, nx: f64, ny: f64) {
        let length = (end.x - start.x).hypot(end.y - start.y);
        let radius = self.bastion_radius();
        let n = (length / (radius * 3.0)).round() as i32;
        if n <= 0 || length <= 0.0 {
            return;
        }
        let spacing = length / (n as f64);
        let ux = (end.x - start.x) / length;
        let uy = (end.y - start.y) / length;
        for i in 0..n {
            let t = spacing * ((i as f64) + 0.5);
            self.bastion(start.x + ux * t, start.y + uy * t, nx, ny);
        }
    }

    fn bastions_along_cubic(
        &mut self,
        p0: Point,
        c1: Point,
        c2: Point,
        p3: Point,
        inside: Point,
    ) {
        const SAMPLES: usize = 48;
        let mut pts = Vec::with_capacity(SAMPLES + 1);
        let mut lens = Vec::with_capacity(SAMPLES + 1);
        for i in 0..=SAMPLES {
            let t = (i as f64) / (SAMPLES as f64);
            let u = 1.0 - t;
            let p = Point::new(
                u * u * u * p0.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * p3.x,
                u * u * u * p0.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * p3.y,
            );
            let d = if i == 0 {
                0.0
            } else {
                let prev: Point = pts[i - 1];
                lens[i - 1] + (p.x - prev.x).hypot(p.y - prev.y)
            };
            pts.push(p);
            lens.push(d);
        }
        let total = lens[SAMPLES];
        let n = (total / (self.bastion_radius() * 3.0)).round() as i32;
        if n <= 0 {
            return;
        }
        let spacing = total / (n as f64);
        let mut seg = 0usize;
        for i in 0..n {
            let target = spacing * ((i as f64) + 0.5);
            while seg < SAMPLES - 1 && lens[seg + 1] < target {
                seg += 1;
            }
            let a = pts[seg];
            let b = pts[seg + 1];
            let seg_len = lens[seg + 1] - lens[seg];
            let frac = if seg_len <= 0.0 {
                0.0
            } else {
                (target - lens[seg]) / seg_len
            };
            let x = a.x + (b.x - a.x) * frac;
            let y = a.y + (b.y - a.y) * frac;
            let tx = b.x - a.x;
            let ty = b.y - a.y;
            let t_len = tx.hypot(ty);
            if t_len == 0.0 {
                continue;
            }
            let mut nx = -ty / t_len;
            let mut ny = tx / t_len;
            if nx * (x - inside.x) + ny * (y - inside.y) < 0.0 {
                nx = -nx;
                ny = -ny;
            }
            self.bastion(x, y, nx, ny);
        }
    }

    fn bastion(&mut self, x: f64, y: f64, vx: f64, vy: f64) {
        let r = self.bastion_radius();
        let k = r * 0.552_284_749_830_793_6;
        let stem = r * 0.25;
        let nx = -vy;
        let ny = vx;
        let a0x = x - r * nx;
        let a0y = y - r * ny;
        let a1x = x + r * vx;
        let a1y = y + r * vy;
        let a2x = x + r * nx;
        let a2y = y + r * ny;
        self.fills
            .move_to(a0x - stem * vx, a0y - stem * vy)
            .line_to(a0x, a0y)
            .curve_to(
                x + k * vx - r * nx,
                y + k * vy - r * ny,
                x + r * vx - k * nx,
                y + r * vy - k * ny,
                a1x,
                a1y,
            )
            .curve_to(
                x + r * vx + k * nx,
                y + r * vy + k * ny,
                x + k * vx + r * nx,
                y + k * vy + r * ny,
                a2x,
                a2y,
            )
            .line_to(a2x - stem * vx, a2y - stem * vy)
            .close_path();
    }
}

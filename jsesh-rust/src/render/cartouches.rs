//! Drawing of cartouches and enclosures as SVG.
//! Port of `jsesh-js/packages/core/src/render/cartouches.ts`.

use crate::model::{Cartouche, CartouchePart, CartoucheType, TextDirection, TextOrientation};
use crate::render::path::{parse_path, PathSegment};
use crate::render::style::{compute_cartouche_part_length, JSeshStyle};
use crate::render::svg_writer::{filled_path, stroked_path, PathBuilder};
use crate::render::view::Point;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

#[derive(Debug, Clone)]
pub struct CartoucheGeometry {
    pub lines: Vec<PathSegment>,
    pub fine_lines: Vec<PathSegment>,
    pub fills: Vec<PathSegment>,
    pub line_width: f64,
    pub fine_line_width: f64,
}

pub fn draw_cartouche_geometry(
    c: &Cartouche,
    style: &JSeshStyle,
    width: f64,
    height: f64,
    direction: TextDirection,
    orientation: TextOrientation,
) -> CartoucheGeometry {
    let mut drawer = CartoucheDrawer {
        style,
        direction,
        orientation,
        width,
        height,
        color: "",
        lines: PathBuilder::new(),
        fine_lines: PathBuilder::new(),
        fills: PathBuilder::new(),
    };
    let horizontal = orientation == TextOrientation::Horizontal;
    match c.cartouche_type {
        CartoucheType::Castle => {
            if horizontal {
                let _ = drawer.enclosure_horizontal(c);
            } else {
                let _ = drawer.enclosure_vertical(c);
            }
        }
        CartoucheType::Serekh => {
            if horizontal {
                let _ = drawer.serekh_horizontal(c);
            } else {
                let _ = drawer.serekh_vertical(c);
            }
        }
        CartoucheType::Hwt => {
            if horizontal {
                let _ = drawer.hwt_horizontal(c);
            } else {
                let _ = drawer.hwt_vertical(c);
            }
        }
        CartoucheType::CircularEnclosure => {
            if horizontal {
                let _ = drawer.circular_horizontal(c);
            } else {
                let _ = drawer.circular_vertical(c);
            }
        }
        CartoucheType::Cartouche => {
            if horizontal {
                let _ = drawer.normal_horizontal(c);
            } else {
                let _ = drawer.normal_vertical(c);
            }
        }
    }
    CartoucheGeometry {
        lines: parse_path(drawer.lines.as_str()),
        fine_lines: parse_path(drawer.fine_lines.as_str()),
        fills: parse_path(drawer.fills.as_str()),
        line_width: style.geometry.cartouche_line_width,
        fine_line_width: style.geometry.fine_line_width,
    }
}

pub fn draw_cartouche(
    c: &Cartouche,
    style: &JSeshStyle,
    width: f64,
    height: f64,
    color: &str,
    direction: TextDirection,
    orientation: TextOrientation,
) -> String {
    let mut drawer = CartoucheDrawer {
        style,
        direction,
        orientation,
        width,
        height,
        color,
        lines: PathBuilder::new(),
        fine_lines: PathBuilder::new(),
        fills: PathBuilder::new(),
    };
    let horizontal = orientation == TextOrientation::Horizontal;
    match c.cartouche_type {
        CartoucheType::Castle => {
            if horizontal {
                drawer.enclosure_horizontal(c)
            } else {
                drawer.enclosure_vertical(c)
            }
        }
        CartoucheType::Serekh => {
            if horizontal {
                drawer.serekh_horizontal(c)
            } else {
                drawer.serekh_vertical(c)
            }
        }
        CartoucheType::Hwt => {
            if horizontal {
                drawer.hwt_horizontal(c)
            } else {
                drawer.hwt_vertical(c)
            }
        }
        CartoucheType::CircularEnclosure => {
            if horizontal {
                drawer.circular_horizontal(c)
            } else {
                drawer.circular_vertical(c)
            }
        }
        CartoucheType::Cartouche => {
            if horizontal {
                drawer.normal_horizontal(c)
            } else {
                drawer.normal_vertical(c)
            }
        }
    }
}

struct BastionInfo {
    number_of_bastions: i32,
    inter_bastion_skip: f64,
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
    fn result(&self) -> String {
        let g = &self.style.geometry;
        format!(
            "{}{}{}",
            stroked_path(self.lines.as_str(), self.color, g.cartouche_line_width),
            stroked_path(self.fine_lines.as_str(), self.color, g.fine_line_width),
            filled_path(self.fills.as_str(), self.color, false),
        )
    }

    fn line(&mut self, a: Point, b: Point) {
        self.lines.line(a.x, a.y, b.x, b.y);
    }

    fn sides(&self, c: &Cartouche) -> (CartouchePart, CartouchePart) {
        if self.direction == TextDirection::LeftToRight {
            (c.start_part, c.end_part)
        } else {
            (c.end_part, c.start_part)
        }
    }

    fn part_length(&self, c: &Cartouche, part: CartouchePart) -> f64 {
        compute_cartouche_part_length(self.style, c.cartouche_type, part)
    }

    fn horizontal_corners(&self, w1: f64, w2: f64) -> [Point; 4] {
        let d = self.style.geometry.cartouche_line_width / 2.0;
        [
            pt(w1, d),
            pt(w1, self.height - d),
            pt(self.width - w2, d),
            pt(self.width - w2, self.height - d),
        ]
    }

    fn vertical_corners(&self, w1: f64, w2: f64) -> [Point; 4] {
        let d = self.style.geometry.cartouche_line_width / 2.0;
        [
            pt(self.width - d, w1),
            pt(d, w1),
            pt(self.width - d, self.height - d - w2),
            pt(d, self.height - d - w2),
        ]
    }

    fn normal_horizontal(&mut self, c: &Cartouche) -> String {
        let g = &self.style.geometry;
        let (left_el, right_el) = self.sides(c);
        let [p1, p2, p3, p4] =
            self.horizontal_corners(self.part_length(c, left_el), self.part_length(c, right_el));
        let dx = g.cartouche_line_width / 2.0;
        let loop_skip = g.cartouche_loop_length / 3.0;
        let left_d = left_el.digit();
        if left_d != 0 {
            let mut p0x = dx;
            if left_d == 2 {
                p0x += g.cartouche_line_width;
                self.lines.line(dx * 1.5, p1.y, dx * 1.5, p2.y);
            }
            self.lines
                .move_to(p1.x, p1.y)
                .curve_to(p0x - loop_skip, p1.y, p0x - loop_skip, p2.y, p2.x, p2.y);
        }
        self.line(p1, p3);
        self.line(p2, p4);
        let right_d = right_el.digit();
        if right_d != 0 {
            let mut p0x = -dx;
            if right_d == 2 {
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
        self.result()
    }

    fn normal_vertical(&mut self, c: &Cartouche) -> String {
        let g = &self.style.geometry;
        let w1 = self.part_length(c, c.start_part);
        let w2 = self.part_length(c, c.end_part);
        let dy = g.cartouche_line_width / 2.0;
        let dx = dy;
        let p1 = pt(self.width - dx, w1);
        let p2 = pt(dx, w1);
        let p3 = pt(self.width - dx, self.height - w2);
        let p4 = pt(dx, self.height - w2);
        let loop_skip = g.cartouche_loop_length / 3.0;
        let start_d = c.start_part.digit();
        if start_d != 0 {
            let mut p0x = dy;
            if start_d == 2 {
                p0x += g.cartouche_line_width;
                self.lines.line(p2.x, dy * 1.5, p1.x, dy * 1.5);
            }
            self.lines
                .move_to(p1.x, p1.y)
                .curve_to(p1.x, p0x - loop_skip, p2.x, p0x - loop_skip, p2.x, p2.y);
        }
        self.line(p1, p3);
        self.line(p2, p4);
        let end_d = c.end_part.digit();
        if end_d != 0 {
            let mut p0x = -dy;
            if end_d == 2 {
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
        self.result()
    }

    fn hwt_horizontal(&mut self, c: &Cartouche) -> String {
        let d = self.style.geometry.cartouche_line_width / 2.0;
        let (left_el, right_el) = self.sides(c);
        let [p1, p2, p3, p4] =
            self.horizontal_corners(self.part_length(c, left_el), self.part_length(c, right_el));
        if left_el.digit() != 0 {
            self.draw_hut_end(left_el.digit(), pt(d, d), pt(d, self.height - d), p1, p2);
        }
        self.line(p1, p3);
        self.line(p2, p4);
        if right_el.digit() != 0 {
            self.draw_hut_end(
                right_el.digit(),
                pt(self.width - d, d),
                pt(self.width - d, self.height - d),
                p3,
                p4,
            );
        }
        self.result()
    }

    fn hwt_vertical(&mut self, c: &Cartouche) -> String {
        let d = self.style.geometry.cartouche_line_width / 2.0;
        let [p1, p2, p3, p4] =
            self.vertical_corners(self.part_length(c, c.start_part), self.part_length(c, c.end_part));
        if c.start_part.digit() != 0 {
            self.draw_hut_end(
                c.start_part.digit(),
                pt(self.width - d, d),
                pt(d, d),
                p1,
                p2,
            );
        }
        self.line(p1, p3);
        self.line(p2, p4);
        if c.end_part.digit() != 0 {
            self.draw_hut_end(
                c.end_part.digit(),
                pt(self.width - d, self.height - d),
                pt(d, self.height - d),
                p3,
                p4,
            );
        }
        self.result()
    }

    fn draw_hut_end(&mut self, mut part: u8, pa: Point, pb: Point, p1: Point, p2: Point) {
        if part == 0 {
            return;
        }
        let g = &self.style.geometry;
        let mut x_sign = 1.0;
        let mut y_sign = 1.0;
        self.line(pa, pb);
        self.line(pa, p1);
        self.line(pb, p2);
        let square_size = g.hwt_square_size - g.cartouche_line_width / 2.0;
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
                pt(pb.x, pb.y - square_size)
            } else {
                pt(pb.x, pb.y - square_size * y_sign)
            };
            let pcb = pt(pb.x + x_sign * square_size, pb.y);
            let pc = if horizontal {
                pt(pb.x + x_sign * square_size, pb.y - square_size)
            } else {
                pt(pb.x + x_sign * square_size, pb.y - square_size * y_sign)
            };
            self.line(pca, pc);
            self.line(pc, pcb);
        } else if part == 3 {
            let (pca, pcb, pc) = if horizontal {
                (
                    pt(pa.x, pa.y + square_size),
                    pt(pa.x + x_sign * square_size, pa.y),
                    pt(pa.x + x_sign * square_size, p1.y + square_size),
                )
            } else {
                (
                    pt(pa.x, pa.y - square_size * y_sign),
                    pt(pa.x - x_sign * square_size, pa.y),
                    pt(pa.x - x_sign * square_size, pa.y - square_size * y_sign),
                )
            };
            self.line(pca, pc);
            self.line(pc, pcb);
        }
    }

    fn serekh_horizontal(&mut self, c: &Cartouche) -> String {
        let d = self.style.geometry.cartouche_line_width / 2.0;
        let (left_el, right_el) = self.sides(c);
        let [p1, p2, p3, p4] =
            self.horizontal_corners(self.part_length(c, left_el), self.part_length(c, right_el));
        let left_d = left_el.digit();
        if left_d != 0 {
            let pa = pt(d, d);
            let pb = pt(d, self.height - d);
            if left_d == 1 {
                self.draw_hut_end(1, pa, pb, p1, p2);
            } else {
                self.draw_serekh_end(p1, p2, pa, pb);
            }
        }
        self.line(p1, p3);
        self.line(p2, p4);
        let right_d = right_el.digit();
        if right_d != 0 {
            let pa = pt(self.width - d, d);
            let pb = pt(self.width - d, self.height - d);
            if right_d == 1 {
                self.draw_hut_end(1, pa, pb, p3, p4);
            } else {
                self.draw_serekh_end(p3, p4, pa, pb);
            }
        }
        self.result()
    }

    fn serekh_vertical(&mut self, c: &Cartouche) -> String {
        let d = self.style.geometry.cartouche_line_width / 2.0;
        let [p1, p2, p3, p4] =
            self.vertical_corners(self.part_length(c, c.start_part), self.part_length(c, c.end_part));
        let start_d = c.start_part.digit();
        if start_d != 0 {
            let pb = pt(d, d);
            let pa = pt(self.width - d, d);
            if start_d == 1 {
                self.draw_hut_end(1, pa, pb, p1, p2);
            } else {
                self.draw_serekh_end(p1, p2, pa, pb);
            }
        }
        self.line(p1, p3);
        self.line(p2, p4);
        let end_d = c.end_part.digit();
        if end_d != 0 {
            let pb = pt(d, self.height - d);
            let pa = pt(self.width - d, self.height - d);
            if end_d == 1 {
                self.draw_hut_end(1, pa, pb, p3, p4);
            } else {
                self.draw_serekh_end(p3, p4, pa, pb);
            }
        }
        self.result()
    }

    fn draw_serekh_end(&mut self, p1: Point, p2: Point, pa: Point, pb: Point) {
        self.line(p1, pa);
        self.line(p2, pb);
        if self.orientation == TextOrientation::Horizontal {
            let dx = pa.x - p1.x;
            let dy = p2.y - p1.y;
            let line1x = p1.x + dx * 0.1;
            let line2x = p1.x + dx * 0.3;
            let line3x = p1.x + dx * 0.4;
            self.lines.line(line1x, p1.y, line1x, p2.y);
            self.fine_lines.line(line2x, p1.y, line2x, p2.y);
            self.fine_lines.line(line3x, p1.y, line3x, p2.y);
            let recess_x = p1.x + dx * 0.5;
            for i in (1..10).step_by(3) {
                let posy1 = p1.y + 0.1 * dy * i as f64;
                let posy2 = p1.y + 0.1 * dy * (i + 1) as f64;
                let posy3 = p1.y + 0.1 * dy * (i + 2) as f64;
                let end_x = pa.x;
                self.fine_lines.line(recess_x, posy1, end_x, posy1);
                self.fine_lines.line(recess_x, posy3, end_x, posy3);
                self.fine_lines.line(recess_x, posy1, recess_x, posy3);
                let inner_x = recess_x + 0.2 * (end_x - recess_x);
                self.fine_lines.line(inner_x, posy2, end_x, posy2);
            }
        } else {
            let dx = p2.x - p1.x;
            let dy = pa.y - p1.y;
            let line1y = p1.y + dy * 0.1;
            let line2y = p1.y + dy * 0.3;
            let line3y = p1.y + dy * 0.4;
            self.lines.line(p1.x, line1y, p2.x, line1y);
            self.fine_lines.line(p1.x, line2y, p2.x, line2y);
            self.fine_lines.line(p1.x, line3y, p2.x, line3y);
            let recess_y = p1.y + dy * 0.5;
            let end_y = pa.y;
            for i in (1..10).step_by(3) {
                let posx1 = p1.x + 0.1 * dx * i as f64;
                let posx2 = p1.x + 0.1 * dx * (i + 1) as f64;
                let posx3 = p1.x + 0.1 * dx * (i + 2) as f64;
                self.fine_lines.line(posx1, recess_y, posx1, end_y);
                self.fine_lines.line(posx3, recess_y, posx3, end_y);
                self.fine_lines.line(posx1, recess_y, posx3, recess_y);
                let inner_y = recess_y + 0.2 * (end_y - recess_y);
                self.fine_lines.line(posx2, inner_y, posx2, end_y);
            }
        }
    }

    fn enclosure_horizontal(&mut self, c: &Cartouche) -> String {
        let (left_part, right_part) = self.sides(c);
        self.draw_enclosure(
            self.width,
            self.height,
            true,
            true,
            left_part.is_present(),
            right_part.is_present(),
        );
        self.result()
    }

    fn enclosure_vertical(&mut self, c: &Cartouche) -> String {
        self.draw_enclosure(
            self.width,
            self.height,
            c.start_part.is_present(),
            c.end_part.is_present(),
            true,
            true,
        );
        self.result()
    }

    fn draw_enclosure(
        &mut self,
        outer_width: f64,
        outer_height: f64,
        draw_top: bool,
        draw_bottom: bool,
        draw_left: bool,
        draw_right: bool,
    ) {
        let g = &self.style.geometry;
        let b_length = g.bastion_length;
        let b_width = g.bastion_depth;
        let mut top_x = 0.0;
        let mut top_y = 0.0;
        let mut inner_width = outer_width;
        let mut inner_height = outer_height;
        if draw_left {
            top_x += b_width;
            inner_width -= b_width;
        }
        if draw_top {
            top_y += b_width;
            inner_height -= b_width;
        }
        if draw_bottom {
            inner_height -= b_width;
        }
        if draw_right {
            inner_width -= b_width;
        }
        let top_left = pt(top_x, top_y);
        let bottom_left = pt(top_left.x, top_left.y + inner_height);
        let top_right = pt(top_left.x + inner_width, top_left.y);
        let bottom_right = pt(top_left.x + inner_width, bottom_left.y);
        let horizontal_info = self.bastion_info(inner_width);
        let vertical_info = self.bastion_info(inner_height);

        if draw_top {
            self.line(top_left, top_right);
            let mut x = top_left.x + horizontal_info.inter_bastion_skip + b_length;
            let y = top_right.y - b_width;
            for _ in 0..horizontal_info.number_of_bastions {
                self.fills.rect(x, y, b_length, b_width);
                x += b_length + horizontal_info.inter_bastion_skip;
            }
        }
        if draw_bottom {
            self.line(bottom_left, bottom_right);
            let mut x = bottom_left.x + horizontal_info.inter_bastion_skip + b_length;
            let y = bottom_left.y;
            for _ in 0..horizontal_info.number_of_bastions {
                self.fills.rect(x, y, b_length, b_width);
                x += b_length + horizontal_info.inter_bastion_skip;
            }
        }
        if draw_left {
            self.line(top_left, bottom_left);
            let mut y = top_left.y + vertical_info.inter_bastion_skip + b_length;
            let x = top_left.x - b_width;
            for _ in 0..vertical_info.number_of_bastions {
                self.fills.rect(x, y, b_width, b_length);
                y += b_length + vertical_info.inter_bastion_skip;
            }
        }
        if draw_right {
            self.line(top_right, bottom_right);
            let mut y = top_right.y + vertical_info.inter_bastion_skip + b_length;
            let x = top_right.x;
            for _ in 0..vertical_info.number_of_bastions {
                self.fills.rect(x, y, b_width, b_length);
                y += b_length + vertical_info.inter_bastion_skip;
            }
        }
        if draw_top && draw_left {
            let x = top_left.x - b_width;
            let y = top_left.y - b_width;
            self.fills.rect(x, y, b_width + b_length, b_width);
            self.fills.rect(x, y, b_width, b_width + b_length);
        }
        if draw_bottom && draw_left {
            let x = top_left.x - b_width;
            let y = bottom_left.y;
            self.fills.rect(x, y - b_length, b_width, b_length);
            self.fills.rect(x, y, b_width + b_length, b_width);
        }
        if draw_top && draw_right {
            let x = top_right.x;
            let y = top_right.y - b_width;
            self.fills.rect(x - b_length, y, b_width + b_length, b_width);
            self.fills.rect(x, y, b_width, b_width + b_length);
        }
        if draw_bottom && draw_right {
            let x = top_right.x;
            let y = bottom_right.y;
            self.fills.rect(x, y - b_length, b_width, b_length);
            self.fills.rect(x - b_length, y, b_width + b_length, b_width);
        }
    }

    fn bastion_info(&self, available: f64) -> BastionInfo {
        let bastion_width = self.style.geometry.bastion_length;
        let mut number_of_bastions =
            ((available - 3.0 * bastion_width) / (2.0 * bastion_width)).trunc() as i32;
        let mut inter_bastion_skip =
            (available - (number_of_bastions as f64 + 2.0) * bastion_width)
                / (number_of_bastions as f64 + 1.0);
        if number_of_bastions == 1 {
            number_of_bastions = 0;
            inter_bastion_skip = 0.0;
        }
        BastionInfo {
            number_of_bastions,
            inter_bastion_skip,
        }
    }

    fn circular_horizontal(&mut self, c: &Cartouche) -> String {
        let g = &self.style.geometry;
        let (left_el, right_el) = self.sides(c);
        let [p1, p2, p3, p4] =
            self.horizontal_corners(self.part_length(c, left_el), self.part_length(c, right_el));
        let dx = g.cartouche_line_width / 2.0;
        let loop_skip = g.cartouche_loop_length / 3.0;
        let center = pt(self.width / 2.0, self.height / 2.0);
        let mut left_c: Option<[Point; 2]> = None;
        if left_el.is_present() {
            let c1 = pt(dx - loop_skip, p1.y);
            let c2 = pt(dx - loop_skip, p2.y);
            left_c = Some([c1, c2]);
            self.lines.move_to(p1.x, p1.y).curve_to(c1.x, c1.y, c2.x, c2.y, p2.x, p2.y);
        }
        self.line(p1, p3);
        self.line(p2, p4);
        let mut right_c: Option<[Point; 2]> = None;
        if right_el.is_present() {
            let c1 = pt(self.width + loop_skip - dx, p3.y);
            let c2 = pt(self.width + loop_skip - dx, p4.y);
            right_c = Some([c1, c2]);
            self.lines.move_to(p3.x, p3.y).curve_to(c1.x, c1.y, c2.x, c2.y, p4.x, p4.y);
        }
        self.bastion_row(p1, p3, 0.0, -1.0);
        self.bastion_row(p2, p4, 0.0, 1.0);
        if let Some([c1, c2]) = left_c {
            self.bastions_along_cubic(p1, c1, c2, p2, center);
        }
        if let Some([c1, c2]) = right_c {
            self.bastions_along_cubic(p3, c1, c2, p4, center);
        }
        self.result()
    }

    fn circular_vertical(&mut self, c: &Cartouche) -> String {
        let g = &self.style.geometry;
        let [p1, p2, p3, p4] =
            self.vertical_corners(self.part_length(c, c.start_part), self.part_length(c, c.end_part));
        let d = g.cartouche_line_width / 2.0;
        let loop_skip = g.cartouche_line_width / 3.0;
        let center = pt(self.width / 2.0, self.height / 2.0);
        let mut top_c: Option<[Point; 2]> = None;
        if c.start_part.is_present() {
            let c1 = pt(p1.x, d - loop_skip);
            let c2 = pt(p2.x, d - loop_skip);
            top_c = Some([c1, c2]);
            self.lines.move_to(p1.x, p1.y).curve_to(c1.x, c1.y, c2.x, c2.y, p2.x, p2.y);
        }
        self.line(p1, p3);
        self.line(p2, p4);
        let mut bottom_c: Option<[Point; 2]> = None;
        if c.end_part.is_present() {
            let c1 = pt(p3.x, self.height + loop_skip - d);
            let c2 = pt(p4.x, self.height + loop_skip - d);
            bottom_c = Some([c1, c2]);
            self.lines.move_to(p3.x, p3.y).curve_to(c1.x, c1.y, c2.x, c2.y, p4.x, p4.y);
        }
        self.bastion_row(p1, p3, 1.0, 0.0);
        self.bastion_row(p2, p4, -1.0, 0.0);
        if let Some([c1, c2]) = top_c {
            self.bastions_along_cubic(p1, c1, c2, p2, center);
        }
        if let Some([c1, c2]) = bottom_c {
            self.bastions_along_cubic(p3, c1, c2, p4, center);
        }
        self.result()
    }

    fn bastion_radius(&self) -> f64 {
        self.style.geometry.cartouche_line_width * 1.5
    }

    fn bastion_row(&mut self, start: Point, end: Point, nx: f64, ny: f64) {
        let length = (end.x - start.x).hypot(end.y - start.y);
        let radius = self.bastion_radius();
        let n = (length / (radius * 3.0)).round() as i32;
        if n <= 0 || length == 0.0 {
            return;
        }
        let actual_spacing = length / n as f64;
        let ux = (end.x - start.x) / length;
        let uy = (end.y - start.y) / length;
        for i in 0..n {
            let t = actual_spacing * (i as f64 + 0.5);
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
        let samples = 48usize;
        let mut pts = Vec::with_capacity(samples + 1);
        let mut len = Vec::with_capacity(samples + 1);
        for i in 0..=samples {
            let t = i as f64 / samples as f64;
            let u = 1.0 - t;
            let x = u * u * u * p0.x
                + 3.0 * u * u * t * c1.x
                + 3.0 * u * t * t * c2.x
                + t * t * t * p3.x;
            let y = u * u * u * p0.y
                + 3.0 * u * u * t * c1.y
                + 3.0 * u * t * t * c2.y
                + t * t * t * p3.y;
            let p = pt(x, y);
            let prev_len = if i == 0 {
                0.0
            } else {
                let prev: Point = pts[i - 1];
                len[i - 1] + (x - prev.x).hypot(y - prev.y)
            };
            pts.push(p);
            len.push(prev_len);
        }
        let total_length = len[samples];
        let n = (total_length / (self.bastion_radius() * 3.0)).round() as i32;
        if n <= 0 {
            return;
        }
        let actual_spacing = total_length / n as f64;
        let mut segment = 0usize;
        for i in 0..n {
            let target = actual_spacing * (i as f64 + 0.5);
            while segment < samples - 1 && len[segment + 1] < target {
                segment += 1;
            }
            let a = pts[segment];
            let b = pts[segment + 1];
            let seg_length = len[segment + 1] - len[segment];
            let fraction = if seg_length <= 0.0 {
                0.0
            } else {
                (target - len[segment]) / seg_length
            };
            let x = a.x + (b.x - a.x) * fraction;
            let y = a.y + (b.y - a.y) * fraction;
            let mut tx = b.x - a.x;
            let mut ty = b.y - a.y;
            let t_len = tx.hypot(ty);
            if t_len == 0.0 {
                continue;
            }
            tx /= t_len;
            ty /= t_len;
            let mut nx = -ty;
            let mut ny = tx;
            if nx * (x - inside.x) + ny * (y - inside.y) < 0.0 {
                nx = -nx;
                ny = -ny;
            }
            self.bastion(x, y, nx, ny);
        }
    }

    fn bastion(&mut self, x: f64, y: f64, vx: f64, vy: f64) {
        let radius = self.bastion_radius();
        let k = radius * 0.552_284_749_830_793_6;
        let stem = radius / 4.0;
        let nx = -vy;
        let ny = vx;
        let a0x = x - radius * nx;
        let a0y = y - radius * ny;
        let a1x = x + radius * vx;
        let a1y = y + radius * vy;
        let a2x = x + radius * nx;
        let a2y = y + radius * ny;
        self.fills
            .move_to(a0x - stem * vx, a0y - stem * vy)
            .line_to(a0x, a0y)
            .curve_to(
                x + k * vx - radius * nx,
                y + k * vy - radius * ny,
                x + radius * vx - k * nx,
                y + radius * vy - k * ny,
                a1x,
                a1y,
            )
            .curve_to(
                x + radius * vx + k * nx,
                y + radius * vy + k * ny,
                x + k * vx + radius * nx,
                y + k * vy + radius * ny,
                a2x,
                a2y,
            )
            .line_to(a2x - stem * vx, a2y - stem * vy)
            .close_path();
    }
}

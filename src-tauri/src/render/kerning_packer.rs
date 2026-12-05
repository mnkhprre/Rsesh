//! Places subviews along an axis while honouring `%hkern` and `%vkern` operators:
//! faithful Rust port of `jsesh.render.layout.KerningPacker` and
//! `jsesh-js/packages/core/src/render/kerning-packer.ts`.

use crate::mdc::symbols::KerningAxis;
use crate::render::insert::kerner::Kerner;
use crate::render::view::{MDCView, ViewElement};

/// Returns the kerning axis represented by `view`, if it is a kerning operator or
/// an HBox/Cadrat composed solely of kerning operators (matching `HBox.getKerningAxis`
/// / `Cadrat.getKerningAxis`).
pub fn kerning_of(view: &MDCView) -> Option<KerningAxis> {
    match &view.element {
        ViewElement::Kerning { axis } => Some(*axis),
        ViewElement::HBox | ViewElement::Cadrat { .. } => {
            if view.sub_views.is_empty() {
                return None;
            }
            let mut found: Option<KerningAxis> = None;
            for sub in &view.sub_views {
                let axis = kerning_of(sub)?;
                if found.is_none() || axis == KerningAxis::Horizontal {
                    found = Some(axis);
                }
            }
            found
        }
        _ => None,
    }
}

/// Returns true if any direct subview of `view` stands for a kerning operator.
pub fn has_kerning(view: &MDCView) -> bool {
    view.sub_views.iter().any(|sub| kerning_of(sub).is_some())
}

pub struct KerningPacker<'a> {
    kerner: &'a Kerner<'a>,
    axis: KerningAxis,
    skip: f64,
}

impl<'a> KerningPacker<'a> {
    pub fn new(kerner: &'a Kerner<'a>, axis: KerningAxis, skip: f64) -> Self {
        Self { kerner, axis, skip }
    }

    /// Groups direct subview indices into rigid blocks joined by same-axis kerning operators.
    pub fn blocks(&self, parent: &MDCView) -> Vec<Vec<usize>> {
        let mut blocks: Vec<Vec<usize>> = Vec::new();
        let mut current: Option<usize> = None;
        let mut leading: Vec<usize> = Vec::new();
        let mut kern = false;

        for (i, sub) in parent.sub_views.iter().enumerate() {
            if let Some(k) = kerning_of(sub) {
                if let Some(cur_idx) = current {
                    blocks[cur_idx].push(i);
                    if k == self.axis {
                        kern = true;
                    }
                } else {
                    leading.push(i);
                }
            } else {
                if current.is_none() || !kern {
                    blocks.push(Vec::new());
                    current = Some(blocks.len() - 1);
                }
                let cur_idx = current.expect("current block");
                blocks[cur_idx].push(i);
                kern = false;
                if !leading.is_empty() {
                    let mut prepended = std::mem::take(&mut leading);
                    prepended.extend(blocks[cur_idx].iter().copied());
                    blocks[cur_idx] = prepended;
                }
            }
        }
        if !leading.is_empty() {
            blocks.push(leading);
        }
        blocks
    }

    /// Positions `parent.sub_views` along `self.axis` starting at 0, computing optical
    /// kerning shifts for active operators, and returns total extent along the axis.
    pub fn pack(&self, parent: &mut MDCView) -> f64 {
        let mut block_indices: Vec<usize> = Vec::new();
        let mut pending_kernings: Vec<usize> = Vec::new();
        let mut has_previous = false;
        let mut end = 0.0_f64;
        let mut kern = false;

        let n = parent.sub_views.len();
        for i in 0..n {
            if let Some(k) = kerning_of(&parent.sub_views[i]) {
                if has_previous && k == self.axis {
                    kern = true;
                }
                pending_kernings.push(i);
                continue;
            }

            let mut start = 0.0_f64;
            if has_previous {
                start = end + self.skip;
                self.set_main(&mut parent.sub_views[i], start);
                if kern {
                    let shift = {
                        let before_refs: Vec<&MDCView> = block_indices
                            .iter()
                            .map(|&idx| &parent.sub_views[idx])
                            .collect();
                        self.kerner
                            .shift(&before_refs, &parent.sub_views[i], self.axis, self.skip)
                    };
                    start -= shift;
                } else {
                    block_indices.clear();
                }
            }

            self.set_main(&mut parent.sub_views[i], start);
            let k_pos = if !has_previous {
                start
            } else {
                (end + start) * 0.5
            };
            for &p_idx in &pending_kernings {
                self.set_main(&mut parent.sub_views[p_idx], k_pos);
            }
            pending_kernings.clear();

            block_indices.push(i);
            let len = self.length(&parent.sub_views[i]);
            end = end.max(start + len);
            has_previous = true;
            kern = false;
        }

        for &p_idx in &pending_kernings {
            self.set_main(&mut parent.sub_views[p_idx], end);
        }
        end
    }

    /// Distributes rigid blocks evenly over `length`, preserving internal kerning offsets.
    pub fn distribute(&self, parent: &mut MDCView, blocks: &[Vec<usize>], length: f64) {
        if blocks.len() <= 1 {
            return;
        }
        let sum: f64 = blocks.iter().map(|b| self.block_length(parent, b)).sum();
        let inter_space = (length - sum) / ((blocks.len() - 1) as f64);
        let mut pos = 0.0;
        for b in blocks {
            self.move_block_to(parent, b, pos);
            pos += self.block_length(parent, b) + inter_space;
        }
    }

    /// Shifts every view in `block` rigidly so the block starts at `pos`.
    pub fn move_block_to(&self, parent: &mut MDCView, block: &[usize], pos: f64) {
        if block.is_empty() {
            return;
        }
        let delta = pos - self.block_start(parent, block);
        for &i in block {
            let cur = self.main(&parent.sub_views[i]);
            self.set_main(&mut parent.sub_views[i], cur + delta);
        }
    }

    /// Extent of non-kerning elements in `block` along `self.axis`.
    pub fn block_length(&self, parent: &MDCView, block: &[usize]) -> f64 {
        let mut start = f64::INFINITY;
        let mut end = f64::NEG_INFINITY;
        for &i in block {
            let v = &parent.sub_views[i];
            if kerning_of(v).is_none() {
                start = start.min(self.main(v));
                end = end.max(self.main(v) + self.length(v));
            }
        }
        if start > end {
            0.0
        } else {
            end - start
        }
    }

    fn block_start(&self, parent: &MDCView, block: &[usize]) -> f64 {
        let mut start = f64::INFINITY;
        for &i in block {
            let v = &parent.sub_views[i];
            if kerning_of(v).is_none() {
                start = start.min(self.main(v));
            }
        }
        if start.is_infinite() {
            self.main(&parent.sub_views[block[0]])
        } else {
            start
        }
    }

    fn main(&self, v: &MDCView) -> f64 {
        if self.axis == KerningAxis::Horizontal {
            v.position.x
        } else {
            v.position.y
        }
    }

    fn set_main(&self, v: &mut MDCView, pos: f64) {
        if self.axis == KerningAxis::Horizontal {
            v.position.x = pos;
        } else {
            v.position.y = pos;
        }
    }

    fn length(&self, v: &MDCView) -> f64 {
        if self.axis == KerningAxis::Horizontal {
            v.width
        } else {
            v.height
        }
    }
}

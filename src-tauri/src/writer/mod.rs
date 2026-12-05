//! Canonical Manuel de Codage writer: faithful Rust port of
//! `jsesh.io.mdc.MdCModelWriter` and `jsesh-js/packages/core/src/writer/writer.ts`.

use crate::mdc::symbols::{
    CartoucheType, InsertDirection, KerningAxis, PhilologyKind, RunningAnnotationKind, WordEnding,
};
use crate::model::{
    BasicItem, Cadrat, Cartouche, HBox, Hieroglyph, HieroglyphicText, HorizontalListElement,
    InnerGroup, Insert, Kerning, Stack, TopItem, TopItemBody, TopItemState, TAB_AUTO,
};

/// Serializes a `HieroglyphicText` document model back into canonical JSESH1 MdC.
pub fn to_mdc(text: &HieroglyphicText) -> String {
    let mut writer = ModelWriter::default();
    writer.write_top_items(&text.items);
    writer.out
}

#[derive(Default)]
struct ModelWriter {
    out: String,
    state: TopItemState,
}

impl ModelWriter {
    fn write_top_items(&mut self, items: &[TopItem]) {
        for (idx, item) in items.iter().enumerate() {
            if idx > 0 {
                self.out.push('-');
            }
            if !matches!(item.body, TopItemBody::Zone { .. }) {
                self.sync_state(item.state);
            }
            self.write_top_item_body(&item.body);
        }
        // Close open red/shaded states cleanly at end of stream
        if self.state.is_red {
            self.out.push_str("-$b");
            self.state.is_red = false;
        }
        if self.state.is_shaded {
            self.out.push_str("-#e");
            self.state.is_shaded = false;
        }
    }

    fn sync_state(&mut self, target: TopItemState) {
        if target.is_red != self.state.is_red {
            self.out.push_str(if target.is_red { "$r-" } else { "$b-" });
            self.state.is_red = target.is_red;
        }
        if target.is_shaded != self.state.is_shaded {
            self.out
                .push_str(if target.is_shaded { "#b-" } else { "#e-" });
            self.state.is_shaded = target.is_shaded;
        }
    }

    fn write_top_item_body(&mut self, body: &TopItemBody) {
        match body {
            TopItemBody::Basic(b) => self.write_basic_item(b),
            TopItemBody::Superscript { text } => {
                let escaped = text.replace('\\', "\\\\").replace('-', "\\-");
                self.out.push('|');
                self.out.push_str(&escaped);
            }
            TopItemBody::LineBreak { spacing, alignment } => {
                self.out.push('!');
                if *spacing != 100 {
                    self.out.push_str(&format!("={spacing}%"));
                }
                if let Some(align) = alignment {
                    self.out.push_str(&format!("[align={}]", align.to_mdc()));
                }
            }
            TopItemBody::PageBreak { alignment } => {
                self.out.push_str("!!");
                if let Some(align) = alignment {
                    self.out.push_str(&format!("[align={}]", align.to_mdc()));
                }
            }
            TopItemBody::AbsoluteTab { stop_width } => {
                self.out.push_str(&format!("?{stop_width}"));
            }
            TopItemBody::Tab { stop, alignment } => {
                self.out.push_str("%tab");
                let mut opts = Vec::new();
                if *stop != TAB_AUTO {
                    opts.push(format!("n={stop}"));
                }
                if let Some(align) = alignment {
                    opts.push(format!("align={}", align.to_mdc()));
                }
                if !opts.is_empty() {
                    self.out.push('[');
                    self.out.push_str(&opts.join(","));
                    self.out.push(']');
                }
            }
            TopItemBody::HRule {
                line_type,
                start_pos,
                end_pos,
            } => {
                self.out
                    .push_str(&format!("{{{line_type}{start_pos},{end_pos}}}"));
            }
            TopItemBody::RunningAnnotation {
                annotation_kind,
                percent,
                fill,
            } => {
                let kw = match annotation_kind {
                    RunningAnnotationKind::Haplography => "%haplography",
                    RunningAnnotationKind::Lacuna => "%lacuna",
                };
                self.out.push_str(kw);
                if *fill {
                    self.out.push_str("[size=fill]");
                } else if let Some(p) = percent {
                    if *p != 100 {
                        self.out.push_str(&format!("[size={p}]"));
                    }
                }
            }
            TopItemBody::Zone { parameters, items } => {
                self.out.push_str("%zone");
                if !parameters.options.is_empty() {
                    let opts: Vec<String> = parameters
                        .options
                        .iter()
                        .map(|(k, v)| {
                            if v == "true" {
                                k.clone()
                            } else {
                                format!("{k}={v}")
                            }
                        })
                        .collect();
                    self.out.push('[');
                    self.out.push_str(&opts.join(","));
                    self.out.push(']');
                }
                self.out.push('(');
                let saved = self.state;
                self.state = TopItemState::default();
                self.write_top_items(items);
                self.state = saved;
                self.out.push(')');
            }
        }
    }

    fn write_basic_items(&mut self, items: &[BasicItem]) {
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.out.push('-');
            }
            self.write_basic_item(item);
        }
    }

    fn write_basic_item(&mut self, item: &BasicItem) {
        match item {
            BasicItem::Cadrat(c) => self.write_cadrat(c),
            BasicItem::AlphabeticText { script_code, text } => {
                let escaped = text.replace('\\', "\\\\").replace('+', "\\+");
                self.out.push_str(&format!("+{script_code}{escaped}+s"));
            }
            BasicItem::Comment { text } => {
                let escaped = text.replace('\\', "\\\\").replace('+', "\\+");
                self.out.push_str(&format!("++{escaped}+s"));
            }
        }
    }

    fn write_cadrat(&mut self, cadrat: &Cadrat) {
        for (i, hbox) in cadrat.h_boxes.iter().enumerate() {
            if i > 0 {
                self.out.push(':');
            }
            self.write_hbox(hbox);
        }
        if cadrat.shading != 0 {
            self.out.push('#');
            if cadrat.shading != 15 {
                if cadrat.shading & 1 != 0 {
                    self.out.push('1');
                }
                if cadrat.shading & 2 != 0 {
                    self.out.push('2');
                }
                if cadrat.shading & 4 != 0 {
                    self.out.push('3');
                }
                if cadrat.shading & 8 != 0 {
                    self.out.push('4');
                }
            }
        }
    }

    fn write_hbox(&mut self, hbox: &HBox) {
        for (i, el) in hbox.elements.iter().enumerate() {
            if i > 0 {
                self.out.push('*');
            }
            self.write_element(el);
        }
    }

    fn write_element(&mut self, el: &HorizontalListElement) {
        match el {
            HorizontalListElement::Inner(inner) => self.write_inner_group(inner),
            HorizontalListElement::ComplexLigature {
                before_group,
                hieroglyph,
                after_group,
            } => {
                if let Some(before) = before_group {
                    self.write_inner_group(before);
                    self.out.push_str("^^^");
                }
                self.write_hieroglyph(hieroglyph);
                if let Some(after) = after_group {
                    self.out.push_str("&&&");
                    self.write_inner_group(after);
                }
            }
        }
    }

    fn write_inner_group(&mut self, group: &InnerGroup) {
        match group {
            InnerGroup::Hieroglyph(h) => self.write_hieroglyph(h),
            InnerGroup::Ligature { hieroglyphs } => {
                for (i, h) in hieroglyphs.iter().enumerate() {
                    if i > 0 {
                        self.out.push('&');
                    }
                    self.write_hieroglyph(h);
                }
            }
            InnerGroup::AbsoluteGroup { hieroglyphs } => {
                for (i, h) in hieroglyphs.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str("&&");
                    }
                    self.write_hieroglyph(h);
                }
            }
            InnerGroup::Overwrite { first, second } => {
                self.write_hieroglyph(first);
                self.out.push_str("##");
                self.write_hieroglyph(second);
            }
            InnerGroup::SubCadrat { items } => {
                self.out.push('(');
                self.write_basic_items(items);
                self.out.push(')');
            }
            InnerGroup::Philology {
                philology_type,
                items,
            } => {
                let (open, close) = philology_brackets(*philology_type);
                self.out.push('(');
                self.out.push_str(open);
                self.out.push('-');
                self.write_basic_items(items);
                self.out.push('-');
                self.out.push_str(close);
                self.out.push(')');
            }
            InnerGroup::Cartouche(c) => self.write_cartouche(c),
            InnerGroup::Insert(ins) => self.write_insert(ins),
            InnerGroup::Stack(st) => self.write_stack(st),
            InnerGroup::Kerning(k) => self.write_kerning(k),
        }
    }

    fn write_hieroglyph(&mut self, h: &Hieroglyph) {
        if h.grammar {
            self.out.push('=');
        }
        self.out.push_str(&h.code);
        if h.modifiers.reversed {
            self.out.push('\\');
        }
        let explicit_pos = h.x != 0 || h.y != 0;
        if !explicit_pos && h.modifiers.scale != 100 {
            self.out.push_str(&format!("\\{}", h.modifiers.scale));
        }
        if h.modifiers.angle != 0 {
            self.out.push_str(&format!("\\R{}", h.modifiers.angle));
        }
        for m in &h.modifiers.modifiers {
            self.out.push('\\');
            self.out.push_str(&m.name);
            if let Some(v) = m.value {
                self.out.push_str(&v.to_string());
            }
        }
        if explicit_pos {
            self.out
                .push_str(&format!("{{{{{},{},{}}}}}", h.x, h.y, h.modifiers.scale));
        }
        match h.ending_code {
            WordEnding::WordEnd => self.out.push('_'),
            WordEnding::SentenceEnd => self.out.push_str("__"),
            WordEnding::None => {}
        }
    }

    fn write_cartouche(&mut self, c: &Cartouche) {
        let code = match c.cartouche_type {
            CartoucheType::Cartouche => "",
            CartoucheType::Serekh => "s",
            CartoucheType::Hwt => "h",
            CartoucheType::Castle => "f",
            CartoucheType::CircularEnclosure => "g",
        };
        if c.start_part == 1 && c.end_part == 2 {
            self.out
                .push_str(&format!("<{}-", code.to_ascii_uppercase()));
            self.write_basic_items(&c.items);
            self.out.push_str("->");
        } else {
            self.out.push_str(&format!("<{}{}-", code, c.start_part));
            self.write_basic_items(&c.items);
            self.out.push_str(&format!("-{}{}>", code, c.end_part));
        }
        if c.fill {
            self.out.push_str("[fill]");
        }
    }

    fn write_insert(&mut self, ins: &Insert) {
        let dir = match ins.direction {
            InsertDirection::Start => "s",
            InsertDirection::End => "e",
            InsertDirection::Top => "t",
            InsertDirection::Bottom => "b",
            InsertDirection::TopStart => "ts",
            InsertDirection::BottomStart => "bs",
            InsertDirection::TopEnd => "te",
            InsertDirection::BottomEnd => "be",
            InsertDirection::Center => "c",
        };
        self.out.push_str(&format!("%insert[dir={dir}"));
        if ins.target != 1 {
            self.out.push_str(&format!(",target={}", ins.target));
        }
        if ins.dw != 0 {
            self.out.push_str(&format!(",dw={}", ins.dw));
        }
        if ins.dh != 0 {
            self.out.push_str(&format!(",dh={}", ins.dh));
        }
        self.out.push_str("](");
        self.write_basic_items(&ins.first);
        self.out.push(',');
        self.write_basic_items(&ins.second);
        self.out.push(')');
    }

    fn write_stack(&mut self, st: &Stack) {
        self.out.push_str("%stack(");
        self.write_basic_items(&st.first);
        self.out.push(',');
        self.write_basic_items(&st.second);
        self.out.push(')');
    }

    fn write_kerning(&mut self, k: &Kerning) {
        self.out.push_str(match k.axis {
            KerningAxis::Horizontal => "%hkern",
            KerningAxis::Vertical => "%vkern",
        });
        if !k.options.is_empty() {
            self.out.push('[');
            self.out.push_str(&k.options);
            self.out.push(']');
        }
    }
}

fn philology_brackets(kind: PhilologyKind) -> (&'static str, &'static str) {
    match kind {
        PhilologyKind::ErasedSigns => ("[[", "]]"),
        PhilologyKind::EditorSuperfluous => ("[{", "}]"),
        PhilologyKind::PreviouslyReadable => ("[\"", "\"]"),
        PhilologyKind::ScribeAddition => ("['", "']"),
        PhilologyKind::EditorAddition => ("[&", "&]"),
        PhilologyKind::MinorAddition => ("[(", ")]"),
        PhilologyKind::Dubious => ("[?", "?]"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mdcreader::parse_mdc_model;

    #[test]
    fn roundtrips_canonical_mdc() {
        let input = "i-mn:n-Htp:t*p-!-<-ra-mn:n-xpr->-%insert[dir=be](G17,X1)-%stack(D4,N35)";
        let model = parse_mdc_model(input).expect("valid MdC");
        assert_eq!(to_mdc(&model), input);
    }

    #[test]
    fn collapses_useless_subcadrats() {
        let model = parse_mdc_model("i-(mn:n)").expect("valid MdC");
        assert_eq!(to_mdc(&model), "i-mn:n");
    }
}

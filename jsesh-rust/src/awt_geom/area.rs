//! Port of OpenJDK `java.awt.geom.Area`, its `AreaIterator`, and of
//! `sun.awt.geom.AreaOp`, `Edge`, `CurveLink` and `ChainEnd`.
//!
//! Java links these objects through references and compares some of them by
//! identity. Here edges, links and chain ends live in arenas (vectors) and
//! are referred to by index; curves are shared through `Rc` and compared
//! with `Rc::ptr_eq`. The order of every operation is kept, so that the
//! resulting curve lists are the same as Java's.

use super::curve::{
    java_max, java_min, Curve, CurveRef, SEG_CLOSE, SEG_CUBICTO, SEG_LINETO, SEG_MOVETO,
    SEG_QUADTO,
};
use super::path::{Segment, WIND_EVEN_ODD, WIND_NON_ZERO};
use std::rc::Rc;

const CTAG_LEFT: i32 = 0;
const CTAG_RIGHT: i32 = 1;
const ETAG_IGNORE: i32 = 0;
const ETAG_ENTER: i32 = 1;
const ETAG_EXIT: i32 = -1;
const RSTAG_INSIDE: i32 = 1;
const RSTAG_OUTSIDE: i32 = -1;
const MAX_LINK_COUNT: usize = 1024;

#[derive(Clone, Copy)]
enum CagKind {
    Add,
    Sub,
    Int,
    Xor,
}

enum Op {
    NzWind { count: i32 },
    EoWind { inside: bool },
    Cag {
        kind: CagKind,
        in_left: bool,
        in_right: bool,
        in_result: bool,
    },
}

impl Op {
    fn cag(kind: CagKind) -> Op {
        Op::Cag {
            kind,
            in_left: false,
            in_right: false,
            in_result: false,
        }
    }

    fn new_row(&mut self) {
        match self {
            Op::NzWind { count } => *count = 0,
            Op::EoWind { inside } => *inside = false,
            Op::Cag {
                in_left,
                in_right,
                in_result,
                ..
            } => {
                *in_left = false;
                *in_right = false;
                *in_result = false;
            }
        }
    }

    fn classify(&mut self, e: &Edge) -> i32 {
        match self {
            Op::NzWind { count } => {
                let mut new_count = *count;
                let typ = if new_count == 0 {
                    ETAG_ENTER
                } else {
                    ETAG_IGNORE
                };
                new_count += e.curve.direction;
                *count = new_count;
                if new_count == 0 {
                    ETAG_EXIT
                } else {
                    typ
                }
            }
            Op::EoWind { inside } => {
                let new_inside = !*inside;
                *inside = new_inside;
                if new_inside {
                    ETAG_ENTER
                } else {
                    ETAG_EXIT
                }
            }
            Op::Cag {
                kind,
                in_left,
                in_right,
                in_result,
            } => {
                if e.ctag == CTAG_LEFT {
                    *in_left = !*in_left;
                } else {
                    *in_right = !*in_right;
                }
                let l = *in_left;
                let r = *in_right;
                let new_class = match kind {
                    CagKind::Add => l || r,
                    CagKind::Sub => l && !r,
                    CagKind::Int => l && r,
                    CagKind::Xor => l != r,
                };
                if *in_result == new_class {
                    return ETAG_IGNORE;
                }
                *in_result = new_class;
                if new_class {
                    ETAG_ENTER
                } else {
                    ETAG_EXIT
                }
            }
        }
    }

    fn state(&self) -> i32 {
        let inside = match self {
            Op::NzWind { count } => *count != 0,
            Op::EoWind { inside } => *inside,
            Op::Cag { in_result, .. } => *in_result,
        };
        if inside {
            RSTAG_INSIDE
        } else {
            RSTAG_OUTSIDE
        }
    }
}

struct Edge {
    curve: CurveRef,
    ctag: i32,
    etag: i32,
    activey: f64,
    equivalence: i32,
    last_edge: Option<usize>,
    last_result: i32,
    last_limit: f64,
}

impl Edge {
    fn is_active_for(&self, y: f64, etag: i32) -> bool {
        self.etag == etag && self.activey >= y
    }
}

fn edge_compare(
    edges: &mut [Edge],
    a: usize,
    b: usize,
    yrange: &mut [f64; 2],
) -> Result<i32, String> {
    if edges[a].last_edge == Some(b) && yrange[0] < edges[a].last_limit {
        if yrange[1] > edges[a].last_limit {
            yrange[1] = edges[a].last_limit;
        }
        return Ok(edges[a].last_result);
    }
    if edges[b].last_edge == Some(a) && yrange[0] < edges[b].last_limit {
        if yrange[1] > edges[b].last_limit {
            yrange[1] = edges[b].last_limit;
        }
        return Ok(-edges[b].last_result);
    }
    let ret = edges[a].curve.compare_to(&edges[b].curve, yrange)?;
    edges[a].last_edge = Some(b);
    edges[a].last_limit = yrange[1];
    edges[a].last_result = ret;
    Ok(ret)
}

struct CurveLink {
    curve: CurveRef,
    ytop: f64,
    ybot: f64,
    etag: i32,
    next: Option<usize>,
}

impl CurveLink {
    fn new(curve: CurveRef, ystart: f64, yend: f64, etag: i32) -> Result<CurveLink, String> {
        if ystart < curve.y_top() || yend > curve.y_bot() {
            return Err(format!("bad curvelink [{ystart}=>{yend}]"));
        }
        Ok(CurveLink {
            curve,
            ytop: ystart,
            ybot: yend,
            etag,
            next: None,
        })
    }

    fn x_bot(&self) -> f64 {
        self.curve.XforY(self.ybot)
    }

    fn x(&self) -> f64 {
        self.curve.XforY(self.ytop)
    }

    fn sub_curve(&self) -> CurveRef {
        if self.ytop == self.curve.y_top() && self.ybot == self.curve.y_bot() {
            return Curve::with_direction(&self.curve, self.etag);
        }
        Curve::sub_curve(&self.curve, self.ytop, self.ybot, self.etag)
    }

    fn moveto(&self) -> CurveRef {
        Rc::new(Curve::order0(self.curve.XforY(self.ytop), self.ytop))
    }
}

struct ChainEnd {
    head: usize,
    tail: usize,
    partner: Option<usize>,
    etag: i32,
}

/// Arenas shared by one `pruneEdges` run.
struct Pool {
    links: Vec<CurveLink>,
    ends: Vec<ChainEnd>,
}

impl Pool {
    fn absorb(&mut self, into: usize, from: usize) -> Result<bool, String> {
        let (curve, ystart, yend, etag) = {
            let l = &self.links[from];
            (l.curve.clone(), l.ytop, l.ybot, l.etag)
        };
        let me = &mut self.links[into];
        if !Rc::ptr_eq(&me.curve, &curve) || me.etag != etag || me.ybot < ystart || me.ytop > yend
        {
            return Ok(false);
        }
        if ystart < curve.y_top() || yend > curve.y_bot() {
            return Err(format!("bad curvelink [{ystart}=>{yend}]"));
        }
        me.ytop = java_min(me.ytop, ystart);
        me.ybot = java_max(me.ybot, yend);
        Ok(true)
    }

    fn new_end(&mut self, first: usize, partner: Option<usize>) -> usize {
        let etag = self.links[first].etag;
        self.ends.push(ChainEnd {
            head: first,
            tail: first,
            partner,
            etag,
        });
        self.ends.len() - 1
    }

    fn end_x(&self, end: usize) -> f64 {
        let e = &self.ends[end];
        if e.etag == ETAG_ENTER {
            self.links[e.tail].x_bot()
        } else {
            self.links[e.head].x_bot()
        }
    }

    fn add_link(&mut self, end: usize, newlink: usize) {
        if self.ends[end].etag == ETAG_ENTER {
            let tail = self.ends[end].tail;
            self.links[tail].next = Some(newlink);
            self.ends[end].tail = newlink;
        } else {
            self.links[newlink].next = Some(self.ends[end].head);
            self.ends[end].head = newlink;
        }
    }

    fn link_to(&mut self, this: usize, that: usize) -> Result<Option<usize>, String> {
        if self.ends[this].etag == ETAG_IGNORE || self.ends[that].etag == ETAG_IGNORE {
            return Err("ChainEnd linked more than once!".into());
        }
        if self.ends[this].etag == self.ends[that].etag {
            return Err("Linking chains of the same type!".into());
        }
        let (enter, exit) = if self.ends[this].etag == ETAG_ENTER {
            (this, that)
        } else {
            (that, this)
        };
        self.ends[this].etag = ETAG_IGNORE;
        self.ends[that].etag = ETAG_IGNORE;
        let enter_tail = self.ends[enter].tail;
        self.links[enter_tail].next = Some(self.ends[exit].head);
        self.ends[enter].tail = self.ends[exit].tail;
        if self.ends[this].partner == Some(that) {
            return Ok(Some(self.ends[enter].head));
        }
        let otherenter = self.ends[exit].partner.ok_or("missing partner")?;
        let otherexit = self.ends[enter].partner.ok_or("missing partner")?;
        self.ends[otherenter].partner = Some(otherexit);
        self.ends[otherexit].partner = Some(otherenter);
        let enter_head = self.ends[enter].head;
        let otherenter_head = self.ends[otherenter].head;
        if self.links[enter_head].ytop < self.links[otherenter_head].ytop {
            let enter_tail = self.ends[enter].tail;
            self.links[enter_tail].next = Some(otherenter_head);
            self.ends[otherenter].head = enter_head;
        } else {
            let otherexit_tail = self.ends[otherexit].tail;
            self.links[otherexit_tail].next = Some(enter_head);
            self.ends[otherexit].tail = self.ends[enter].tail;
        }
        Ok(None)
    }

    fn finalize_sub_curves(
        &mut self,
        subcurves: &mut Vec<usize>,
        chains: &mut Vec<usize>,
    ) -> Result<(), String> {
        let numchains = chains.len();
        if numchains == 0 {
            return Ok(());
        }
        if numchains & 1 != 0 {
            return Err("Odd number of chains!".into());
        }
        let mut i = 1;
        while i < numchains {
            if let Some(sub) = self.link_to(chains[i - 1], chains[i])? {
                subcurves.push(sub);
            }
            i += 2;
        }
        chains.clear();
        Ok(())
    }

    fn resolve_links(
        &mut self,
        subcurves: &mut Vec<usize>,
        chains: &mut Vec<usize>,
        links: &[usize],
    ) -> Result<(), String> {
        if links.len() & 1 != 0 {
            return Err("Odd number of new curves!".into());
        }
        if chains.len() & 1 != 0 {
            return Err("Odd number of chains!".into());
        }
        let endlist: Vec<usize> = std::mem::take(chains);
        let linklist = links;
        let mut curchain = 0usize;
        let mut curlink = 0usize;
        let mut chain = endlist.first().copied();
        let mut nextchain = endlist.get(1).copied();
        let mut link = linklist.first().copied();
        let mut nextlink = linklist.get(1).copied();
        while chain.is_some() || link.is_some() {
            let mut connectchains = link.is_none();
            let mut connectlinks = chain.is_none();
            if !connectchains && !connectlinks {
                let c = chain.unwrap();
                let l = link.unwrap();
                connectchains = (curchain & 1) == 0
                    && nextchain.is_some_and(|nc| self.end_x(c) == self.end_x(nc));
                connectlinks = (curlink & 1) == 0
                    && nextlink.is_some_and(|nl| self.links[l].x() == self.links[nl].x());
                if !connectchains && !connectlinks {
                    let cx = self.end_x(c);
                    let lx = self.links[l].x();
                    connectchains = nextchain.is_some()
                        && cx < lx
                        && obstructs(self.end_x(nextchain.unwrap()), lx, curchain);
                    connectlinks = nextlink.is_some()
                        && lx < cx
                        && obstructs(self.links[nextlink.unwrap()].x(), cx, curlink);
                }
            }
            if connectchains {
                let c = chain.ok_or("null chain")?;
                let nc = nextchain.ok_or("null chain")?;
                if let Some(sub) = self.link_to(c, nc)? {
                    subcurves.push(sub);
                }
                curchain += 2;
                chain = endlist.get(curchain).copied();
                nextchain = endlist.get(curchain + 1).copied();
            }
            if connectlinks {
                let l = link.ok_or("null link")?;
                let nl = nextlink.ok_or("null link")?;
                let openend = self.new_end(l, None);
                let closeend = self.new_end(nl, Some(openend));
                self.ends[openend].partner = Some(closeend);
                chains.push(openend);
                chains.push(closeend);
                curlink += 2;
                link = linklist.get(curlink).copied();
                nextlink = linklist.get(curlink + 1).copied();
            }
            if !connectchains && !connectlinks {
                let c = chain.unwrap();
                let l = link.unwrap();
                self.add_link(c, l);
                chains.push(c);
                curchain += 1;
                chain = nextchain;
                nextchain = endlist.get(curchain + 1).copied();
                curlink += 1;
                link = nextlink;
                nextlink = linklist.get(curlink + 1).copied();
            }
        }
        Ok(())
    }

    fn consume_sub_curves(
        &mut self,
        subcurves: &mut Vec<usize>,
        chains: &mut Vec<usize>,
        out: &mut Vec<CurveRef>,
    ) -> Result<(), String> {
        self.finalize_sub_curves(subcurves, chains)?;
        for &start in subcurves.iter() {
            let mut link = start;
            out.push(self.links[link].moveto());
            let mut nextlink = link;
            while let Some(n) = self.links[nextlink].next {
                nextlink = n;
                if !self.absorb(link, nextlink)? {
                    out.push(self.links[link].sub_curve());
                    link = nextlink;
                }
            }
            out.push(self.links[link].sub_curve());
        }
        Ok(())
    }
}

fn obstructs(v1: f64, v2: f64, phase: usize) -> bool {
    if phase & 1 == 0 {
        v1 <= v2
    } else {
        v1 < v2
    }
}

fn yx_top_compare(c1: &Curve, c2: &Curve) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let mut v1 = c1.y_top();
    let mut v2 = c2.y_top();
    if v1 == v2 {
        v1 = c1.x_top();
        v2 = c2.x_top();
        if v1 == v2 {
            return Ordering::Equal;
        }
    }
    if v1 < v2 {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

fn calculate(mut op: Op, left: &[CurveRef], right: &[CurveRef]) -> Result<Vec<CurveRef>, String> {
    let mut edges: Vec<Edge> = Vec::new();
    for (curves, tag) in [(left, CTAG_LEFT), (right, CTAG_RIGHT)] {
        for c in curves {
            if c.order() > 0 {
                edges.push(Edge {
                    curve: c.clone(),
                    ctag: tag,
                    etag: ETAG_IGNORE,
                    activey: 0.0,
                    equivalence: 0,
                    last_edge: None,
                    last_result: 0,
                    last_limit: 0.0,
                });
            }
        }
    }
    prune_edges(&mut op, &mut edges)
}

fn prune_edges(op: &mut Op, edges: &mut [Edge]) -> Result<Vec<CurveRef>, String> {
    let numedges = edges.len();
    if numedges < 2 {
        return Ok(Vec::new());
    }
    let mut edgelist: Vec<usize> = (0..numedges).collect();
    // Java's Arrays.sort on objects is a stable merge sort, as is sort_by.
    edgelist.sort_by(|&a, &b| yx_top_compare(&edges[a].curve, &edges[b].curve));
    let mut left = 0usize;
    let mut right = 0usize;
    let mut yrange = [0.0f64; 2];
    let mut pool = Pool {
        links: Vec::new(),
        ends: Vec::new(),
    };
    let mut subcurves: Vec<usize> = Vec::new();
    let mut chains: Vec<usize> = Vec::new();
    let mut links: Vec<usize> = Vec::new();
    let mut ret: Vec<CurveRef> = Vec::new();
    let mut link_count = 0usize;
    while left < numedges {
        let mut y = yrange[0];
        let mut next: isize = right as isize - 1;
        let mut cur: isize = next;
        while cur >= left as isize {
            let e = edgelist[cur as usize];
            if edges[e].curve.y_bot() > y {
                if next > cur {
                    edgelist[next as usize] = e;
                }
                next -= 1;
            }
            cur -= 1;
        }
        left = (next + 1) as usize;
        if left >= right {
            if right >= numedges {
                break;
            }
            y = edges[edgelist[right]].curve.y_top();
            if y > yrange[0] {
                pool.finalize_sub_curves(&mut subcurves, &mut chains)?;
            }
            yrange[0] = y;
        }
        while right < numedges {
            if edges[edgelist[right]].curve.y_top() > y {
                break;
            }
            right += 1;
        }
        yrange[1] = edges[edgelist[left]].curve.y_bot();
        if right < numedges {
            y = edges[edgelist[right]].curve.y_top();
            if yrange[1] > y {
                yrange[1] = y;
            }
        }
        let mut nexteq = 1;
        for cur in left..right {
            let e = edgelist[cur];
            edges[e].equivalence = 0;
            let mut next = cur;
            while next > left {
                let prevedge = edgelist[next - 1];
                let ordering = edge_compare(edges, e, prevedge, &mut yrange)?;
                if yrange[1] <= yrange[0] {
                    return Err(format!(
                        "backstepping to {} from {}",
                        yrange[1], yrange[0]
                    ));
                }
                if ordering >= 0 {
                    if ordering == 0 {
                        let mut eq = edges[prevedge].equivalence;
                        if eq == 0 {
                            eq = nexteq;
                            nexteq += 1;
                            edges[prevedge].equivalence = eq;
                        }
                        edges[e].equivalence = eq;
                    }
                    break;
                }
                edgelist[next] = prevedge;
                next -= 1;
            }
            edgelist[next] = e;
        }
        op.new_row();
        let ystart = yrange[0];
        let yend = yrange[1];
        let mut cur = left;
        while cur < right {
            let mut e = edgelist[cur];
            let mut etag;
            let eq = edges[e].equivalence;
            if eq != 0 {
                let origstate = op.state();
                etag = if origstate == RSTAG_INSIDE {
                    ETAG_EXIT
                } else {
                    ETAG_ENTER
                };
                let mut activematch: Option<usize> = None;
                let mut longestmatch = e;
                let mut furthesty = yend;
                loop {
                    op.classify(&edges[e]);
                    if activematch.is_none() && edges[e].is_active_for(ystart, etag) {
                        activematch = Some(e);
                    }
                    let yb = edges[e].curve.y_bot();
                    if yb > furthesty {
                        longestmatch = e;
                        furthesty = yb;
                    }
                    cur += 1;
                    if cur < right {
                        e = edgelist[cur];
                        if edges[e].equivalence == eq {
                            continue;
                        }
                    }
                    break;
                }
                cur -= 1;
                if op.state() == origstate {
                    etag = ETAG_IGNORE;
                } else {
                    e = activematch.unwrap_or(longestmatch);
                }
            } else {
                etag = op.classify(&edges[e]);
            }
            if etag != ETAG_IGNORE {
                edges[e].activey = yend;
                edges[e].etag = etag;
                pool.links
                    .push(CurveLink::new(edges[e].curve.clone(), ystart, yend, etag)?);
                links.push(pool.links.len() - 1);
            }
            cur += 1;
        }
        if link_count >= MAX_LINK_COUNT {
            pool.consume_sub_curves(&mut subcurves, &mut chains, &mut ret)?;
            link_count = 0;
            chains.clear();
            subcurves.clear();
        }
        link_count += links.len();
        pool.resolve_links(&mut subcurves, &mut chains, &links)?;
        links.clear();
        yrange[0] = yend;
    }
    pool.consume_sub_curves(&mut subcurves, &mut chains, &mut ret)?;
    Ok(ret)
}

/// `java.awt.geom.Area`.
#[derive(Debug, Clone, Default)]
pub struct Area {
    curves: Vec<CurveRef>,
}

impl Area {
    /// `new Area()`.
    pub fn new() -> Area {
        Area { curves: Vec::new() }
    }

    /// `new Area(shape)`, the shape being given by its path iterator.
    pub fn from_segments(segments: &[Segment], winding_rule: i32) -> Result<Area, String> {
        Ok(Area {
            curves: path_to_curves(segments, winding_rule)?,
        })
    }

    /// `new Area(new Rectangle2D.Double(x, y, w, h))`.
    pub fn from_rect(x: f64, y: f64, w: f64, h: f64) -> Result<Area, String> {
        Area::from_segments(&rect_segments(x, y, w, h), WIND_NON_ZERO)
    }

    pub fn add(&mut self, rhs: &Area) -> Result<(), String> {
        self.curves = calculate(Op::cag(CagKind::Add), &self.curves, &rhs.curves)?;
        Ok(())
    }

    pub fn subtract(&mut self, rhs: &Area) -> Result<(), String> {
        self.curves = calculate(Op::cag(CagKind::Sub), &self.curves, &rhs.curves)?;
        Ok(())
    }

    pub fn intersect(&mut self, rhs: &Area) -> Result<(), String> {
        self.curves = calculate(Op::cag(CagKind::Int), &self.curves, &rhs.curves)?;
        Ok(())
    }

    pub fn exclusive_or(&mut self, rhs: &Area) -> Result<(), String> {
        self.curves = calculate(Op::cag(CagKind::Xor), &self.curves, &rhs.curves)?;
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.curves.is_empty()
    }

    /// The segments `getPathIterator(null)` returns, with double coordinates
    /// (`currentSegment(double[])`). Winding rule: non-zero.
    pub fn segments(&self) -> Vec<Segment> {
        let mut out = Vec::new();
        let curves = &self.curves;
        let mut index = 0usize;
        let mut prevcurve: Option<&CurveRef> = None;
        let mut thiscurve: Option<&CurveRef> = curves.first();
        while prevcurve.is_some() || thiscurve.is_some() {
            // currentSegment
            let mut coords = [0.0f64; 6];
            let segtype;
            if prevcurve.is_some() {
                match thiscurve {
                    Some(t) if t.order() != 0 => {
                        coords[0] = t.x0();
                        coords[1] = t.y0();
                        segtype = SEG_LINETO;
                    }
                    _ => segtype = SEG_CLOSE,
                }
            } else {
                segtype = thiscurve.unwrap().segment(&mut coords);
            }
            out.push(Segment {
                kind: segtype,
                coords,
            });
            // next
            if prevcurve.is_some() {
                prevcurve = None;
            } else {
                prevcurve = thiscurve;
                index += 1;
                if index < curves.len() {
                    let t = &curves[index];
                    thiscurve = Some(t);
                    let p = prevcurve.unwrap();
                    if t.order() != 0 && p.x1() == t.x0() && p.y1() == t.y0() {
                        prevcurve = None;
                    }
                } else {
                    thiscurve = None;
                }
            }
        }
        out
    }
}

/// The segments of `Rectangle2D.Double(x, y, w, h).getPathIterator(null)`.
pub fn rect_segments(x: f64, y: f64, w: f64, h: f64) -> Vec<Segment> {
    if w < 0.0 || h < 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for index in 0..6 {
        if index == 5 {
            out.push(Segment {
                kind: SEG_CLOSE,
                coords: [0.0; 6],
            });
            continue;
        }
        let mut c = [0.0f64; 6];
        c[0] = x;
        c[1] = y;
        if index == 1 || index == 2 {
            c[0] += w;
        }
        if index == 2 || index == 3 {
            c[1] += h;
        }
        out.push(Segment {
            kind: if index == 0 { SEG_MOVETO } else { SEG_LINETO },
            coords: c,
        });
    }
    out
}

fn path_to_curves(segments: &[Segment], winding_rule: i32) -> Result<Vec<CurveRef>, String> {
    let mut curves: Vec<CurveRef> = Vec::new();
    let mut coords = [0.0f64; 23];
    let mut movx = 0.0;
    let mut movy = 0.0;
    let mut curx = 0.0;
    let mut cury = 0.0;
    for seg in segments {
        let n = match seg.kind {
            SEG_MOVETO | SEG_LINETO => 2,
            SEG_QUADTO => 4,
            SEG_CUBICTO => 6,
            _ => 0,
        };
        coords[..n].copy_from_slice(&seg.coords[..n]);
        match seg.kind {
            SEG_MOVETO => {
                Curve::insert_line(&mut curves, curx, cury, movx, movy);
                movx = coords[0];
                curx = movx;
                movy = coords[1];
                cury = movy;
                Curve::insert_move(&mut curves, movx, movy);
            }
            SEG_LINETO => {
                let newx = coords[0];
                let newy = coords[1];
                Curve::insert_line(&mut curves, curx, cury, newx, newy);
                curx = newx;
                cury = newy;
            }
            SEG_QUADTO => {
                let newx = coords[2];
                let newy = coords[3];
                Curve::insert_quad(&mut curves, curx, cury, &mut coords);
                curx = newx;
                cury = newy;
            }
            SEG_CUBICTO => {
                let newx = coords[4];
                let newy = coords[5];
                Curve::insert_cubic(&mut curves, curx, cury, &mut coords);
                curx = newx;
                cury = newy;
            }
            SEG_CLOSE => {
                Curve::insert_line(&mut curves, curx, cury, movx, movy);
                curx = movx;
                cury = movy;
            }
            _ => {}
        }
    }
    Curve::insert_line(&mut curves, curx, cury, movx, movy);
    let op = if winding_rule == WIND_EVEN_ODD {
        Op::EoWind { inside: false }
    } else {
        Op::NzWind { count: 0 }
    };
    calculate(op, &curves, &[])
}

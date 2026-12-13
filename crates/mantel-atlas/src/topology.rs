//! Regions with shared borders (design §8, spike S2).
//!
//! Regions are rings of *shared vertices*. Two neighbouring regions use the
//! same vertex ids along their common border, so moving a vertex moves the
//! border for both, and there can be no gaps or overlaps along it.
//!
//! A region is one or more parts; each part has an outer ring and optional
//! holes. Rings are stored counter-clockwise (outer) and clockwise (holes) is
//! not required: areas use absolute values.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub type VertexId = u32;
pub type RegionId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

pub fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Part {
    pub outer: Vec<VertexId>,
    #[serde(default)]
    pub holes: Vec<Vec<VertexId>>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Region {
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TopologyError {
    #[error("a ring needs at least three corners")]
    TooFewVertices,
    #[error("no such vertex {0}")]
    NoVertex(VertexId),
    #[error("no such region {0}")]
    NoRegion(RegionId),
    #[error("both ends of a split must be corners on the same outline")]
    BadSplit,
    #[error("those regions don't share a border")]
    NotAdjacent,
}

/// All the vertices and regions of one map.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Topology {
    vertices: BTreeMap<VertexId, Point>,
    regions: BTreeMap<RegionId, Region>,
    next_vertex: VertexId,
    next_region: RegionId,
}

fn ring_area(points: &[Point]) -> f64 {
    let n = points.len();
    let mut s = 0.0;
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        s += a.x * b.y - b.x * a.y;
    }
    (s / 2.0).abs()
}

impl Topology {
    pub fn add_vertex(&mut self, p: Point) -> VertexId {
        let id = self.next_vertex;
        self.next_vertex += 1;
        self.vertices.insert(id, p);
        id
    }

    pub fn vertex(&self, v: VertexId) -> Option<Point> {
        self.vertices.get(&v).copied()
    }

    /// The vertex within `tolerance` of `p`, if any: what drawing snaps to.
    pub fn snap(&self, p: Point, tolerance: f64) -> Option<VertexId> {
        self.vertices
            .iter()
            .map(|(&id, q)| (id, (q.x - p.x).hypot(q.y - p.y)))
            .filter(|&(_, d)| d <= tolerance)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    pub fn add_region(&mut self, outer: Vec<VertexId>) -> Result<RegionId, TopologyError> {
        self.check_ring(&outer)?;
        let id = self.next_region;
        self.next_region += 1;
        self.regions.insert(
            id,
            Region {
                parts: vec![Part {
                    outer,
                    holes: vec![],
                }],
            },
        );
        Ok(id)
    }

    pub fn add_hole(
        &mut self,
        region: RegionId,
        part: usize,
        hole: Vec<VertexId>,
    ) -> Result<(), TopologyError> {
        self.check_ring(&hole)?;
        let r = self
            .regions
            .get_mut(&region)
            .ok_or(TopologyError::NoRegion(region))?;
        r.parts
            .get_mut(part)
            .ok_or(TopologyError::NoRegion(region))?
            .holes
            .push(hole);
        Ok(())
    }

    fn check_ring(&self, ring: &[VertexId]) -> Result<(), TopologyError> {
        if ring.len() < 3 {
            return Err(TopologyError::TooFewVertices);
        }
        for v in ring {
            if !self.vertices.contains_key(v) {
                return Err(TopologyError::NoVertex(*v));
            }
        }
        Ok(())
    }

    pub fn region(&self, r: RegionId) -> Option<&Region> {
        self.regions.get(&r)
    }

    pub fn region_ids(&self) -> impl Iterator<Item = RegionId> + '_ {
        self.regions.keys().copied()
    }

    /// Move a corner. Every region using it follows.
    pub fn move_vertex(&mut self, v: VertexId, p: Point) -> Result<Point, TopologyError> {
        let slot = self
            .vertices
            .get_mut(&v)
            .ok_or(TopologyError::NoVertex(v))?;
        Ok(std::mem::replace(slot, p))
    }

    /// Add a corner on the border between `a` and `b`, in every ring that has
    /// that border, so both neighbours keep sharing it.
    pub fn insert_on_edge(&mut self, a: VertexId, b: VertexId, p: Point) -> VertexId {
        let v = self.add_vertex(p);
        for r in self.regions.values_mut() {
            for part in &mut r.parts {
                for ring in std::iter::once(&mut part.outer).chain(part.holes.iter_mut()) {
                    let n = ring.len();
                    if let Some(i) = (0..n).find(|&i| {
                        let (x, y) = (ring[i], ring[(i + 1) % n]);
                        (x, y) == (a, b) || (x, y) == (b, a)
                    }) {
                        ring.insert(i + 1, v);
                    }
                }
            }
        }
        v
    }

    pub fn ring_points(&self, ring: &[VertexId]) -> Vec<Point> {
        ring.iter()
            .filter_map(|v| self.vertices.get(v).copied())
            .collect()
    }

    pub fn area(&self, r: RegionId) -> f64 {
        self.regions.get(&r).map_or(0.0, |reg| {
            reg.parts
                .iter()
                .map(|p| {
                    ring_area(&self.ring_points(&p.outer))
                        - p.holes
                            .iter()
                            .map(|h| ring_area(&self.ring_points(h)))
                            .sum::<f64>()
                })
                .sum()
        })
    }

    /// Cut a region's first part in two along a path from corner `a` to corner
    /// `b` of its outline, through `via` (new or existing interior corners).
    /// The region keeps one side; the other becomes a new region. Holes stay
    /// with the original region.
    pub fn split(
        &mut self,
        r: RegionId,
        a: VertexId,
        b: VertexId,
        via: &[VertexId],
    ) -> Result<RegionId, TopologyError> {
        let region = self.regions.get(&r).ok_or(TopologyError::NoRegion(r))?;
        let outer = &region
            .parts
            .first()
            .ok_or(TopologyError::NoRegion(r))?
            .outer;
        let n = outer.len();
        let ia = outer
            .iter()
            .position(|&v| v == a)
            .ok_or(TopologyError::BadSplit)?;
        let ib = outer
            .iter()
            .position(|&v| v == b)
            .ok_or(TopologyError::BadSplit)?;
        if ia == ib || (ia + 1) % n == ib || (ib + 1) % n == ia && via.is_empty() {
            return Err(TopologyError::BadSplit);
        }
        // Walk a → b along the outline, then back b → a along the cut.
        let mut one = vec![];
        let mut i = ia;
        while i != ib {
            one.push(outer[i]);
            i = (i + 1) % n;
        }
        one.push(b);
        one.extend(via.iter().rev());
        // Walk b → a along the outline, then back a → b along the cut.
        let mut two = vec![];
        let mut i = ib;
        while i != ia {
            two.push(outer[i]);
            i = (i + 1) % n;
        }
        two.push(a);
        two.extend(via.iter());
        self.check_ring(&one)?;
        self.check_ring(&two)?;
        let region = self.regions.get_mut(&r).expect("checked above");
        region.parts[0].outer = one;
        let id = self.next_region;
        self.next_region += 1;
        self.regions.insert(
            id,
            Region {
                parts: vec![Part {
                    outer: two,
                    holes: vec![],
                }],
            },
        );
        Ok(id)
    }

    /// Join region `b` into region `a` along their shared border. The shared
    /// stretch must be one continuous run of corners. `b` is removed.
    pub fn merge(&mut self, a: RegionId, b: RegionId) -> Result<(), TopologyError> {
        let ra = self.regions.get(&a).ok_or(TopologyError::NoRegion(a))?;
        let rb = self.regions.get(&b).ok_or(TopologyError::NoRegion(b))?;
        let (pa, pb) = (&ra.parts[0].outer, &rb.parts[0].outer);
        let edges = |ring: &[VertexId]| -> Vec<(VertexId, VertexId)> {
            (0..ring.len())
                .map(|i| (ring[i], ring[(i + 1) % ring.len()]))
                .collect()
        };
        let ea = edges(pa);
        let eb = edges(pb);
        let has = |es: &[(VertexId, VertexId)], x: VertexId, y: VertexId| {
            es.contains(&(x, y)) || es.contains(&(y, x))
        };
        // An edge of either ring that the other ring also has.
        let shared = |x: VertexId, y: VertexId| has(&ea, x, y) && has(&eb, x, y);
        // Rotate A so it starts just after the shared run; then A's unshared
        // part runs from the end of the shared run to its start.
        let n = pa.len();
        let sh: Vec<bool> = (0..n).map(|i| shared(pa[i], pa[(i + 1) % n])).collect();
        if !sh.iter().any(|&s| s) {
            return Err(TopologyError::NotAdjacent);
        }
        if sh.iter().all(|&s| s) {
            return Err(TopologyError::NotAdjacent);
        }
        // First edge after a shared edge that is not shared: the start of A's own outline.
        let start = (0..n)
            .find(|&i| !sh[i] && sh[(i + n - 1) % n])
            .ok_or(TopologyError::NotAdjacent)?;
        let mut out = vec![];
        let mut i = start;
        loop {
            out.push(pa[i]);
            if sh[i] {
                break; // reached the start of the shared run: pa[i] is its first corner
            }
            i = (i + 1) % n;
        }
        let run_start = pa[i];
        let run_end = pa[start];
        // Continue along B from run_start to run_end, the way that avoids the shared edges.
        let m = pb.len();
        let jb = pb
            .iter()
            .position(|&v| v == run_start)
            .ok_or(TopologyError::NotAdjacent)?;
        let step_fwd = !shared(pb[jb], pb[(jb + 1) % m]);
        let mut j = jb;
        loop {
            j = if step_fwd {
                (j + 1) % m
            } else {
                (j + m - 1) % m
            };
            if pb[j] == run_end {
                break;
            }
            out.push(pb[j]);
        }
        let holes_b = rb.parts[0].holes.clone();
        let mut extra_parts: Vec<Part> = rb.parts[1..].to_vec();
        self.check_ring(&out)?;
        let ra = self.regions.get_mut(&a).expect("checked above");
        ra.parts[0].outer = out;
        ra.parts[0].holes.extend(holes_b);
        ra.parts.append(&mut extra_parts);
        self.regions.remove(&b);
        Ok(())
    }

    /// Does region `r` contain point `p`? (Even-odd rule over all its rings.)
    pub fn contains(&self, r: RegionId, p: Point) -> bool {
        let Some(reg) = self.regions.get(&r) else {
            return false;
        };
        let mut inside = false;
        for part in &reg.parts {
            for ring in std::iter::once(&part.outer).chain(part.holes.iter()) {
                let pts = self.ring_points(ring);
                let n = pts.len();
                for i in 0..n {
                    let (a, b) = (pts[i], pts[(i + 1) % n]);
                    if (a.y > p.y) != (b.y > p.y)
                        && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
                    {
                        inside = !inside;
                    }
                }
            }
        }
        inside
    }

    /// The smallest region containing `p` (what a click selects).
    pub fn hit(&self, p: Point) -> Option<RegionId> {
        self.regions
            .keys()
            .filter(|&&r| self.contains(r, p))
            .min_by(|&&x, &&y| self.area(x).total_cmp(&self.area(y)))
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    /// A 2×2 square on a 3×3 grid of corners: A is the left half, B the
    /// top-right quarter, C the bottom-right quarter. The centre corner (1,1)
    /// is shared by all three.
    ///
    /// ```text
    ///  (0,2) 6 --- 7 --- 8 (2,2)
    ///        |     |  B  |
    ///        3  A  4 --- 5
    ///        |     |  C  |
    ///  (0,0) 0 --- 1 --- 2 (2,0)
    /// ```
    fn three_regions() -> (Topology, Vec<VertexId>, [RegionId; 3]) {
        let mut t = Topology::default();
        let v: Vec<_> = (0..9)
            .map(|i| t.add_vertex(pt((i % 3) as f64, (i / 3) as f64)))
            .collect();
        let a = t
            .add_region(vec![v[0], v[1], v[4], v[7], v[6], v[3]])
            .unwrap();
        let b = t.add_region(vec![v[4], v[5], v[8], v[7]]).unwrap();
        let c = t.add_region(vec![v[1], v[2], v[5], v[4]]).unwrap();
        (t, v, [a, b, c])
    }

    fn total(t: &Topology) -> f64 {
        t.region_ids().map(|r| t.area(r)).sum()
    }

    #[test]
    fn moving_a_shared_corner_moves_every_border() {
        let (mut t, v, [a, b, c]) = three_regions();
        assert!((t.area(a) - 2.0).abs() < EPS);
        assert!((t.area(b) - 1.0).abs() < EPS);
        t.move_vertex(v[4], pt(1.5, 1.25)).unwrap();
        // A grew, B and C shrank, and nothing overlaps or leaves a gap.
        assert!(t.area(a) > 2.0);
        assert!(t.area(b) < 1.0 && t.area(c) < 1.0);
        assert!((total(&t) - 4.0).abs() < EPS);
    }

    #[test]
    fn inserting_a_corner_on_a_border_keeps_it_shared() {
        let (mut t, v, [a, b, _c]) = three_regions();
        let m = t.insert_on_edge(v[4], v[7], pt(1.0, 1.5));
        t.move_vertex(m, pt(0.6, 1.5)).unwrap();
        assert!((total(&t) - 4.0).abs() < EPS);
        assert!(t.area(a) < 2.0 && t.area(b) > 1.0);
    }

    #[test]
    fn split_then_merge() {
        let (mut t, v, [a, b, c]) = three_regions();
        // Cut A from corner 1 to corner 7 straight up the middle... A's outline
        // has 1 and 7 as non-adjacent corners; cut through a new corner at (0.5, 1).
        let mid = t.add_vertex(pt(0.5, 1.0));
        let a2 = t.split(a, v[0], v[4], &[mid]).unwrap();
        assert!((t.area(a) + t.area(a2) - 2.0).abs() < EPS);
        assert!((total(&t) - 4.0).abs() < EPS);
        // Merge B into C: they share the border 4–5.
        t.merge(c, b).unwrap();
        assert!(t.region(b).is_none());
        assert!((t.area(c) - 2.0).abs() < EPS);
        assert!((total(&t) - 4.0).abs() < EPS);
        // Merge the two halves of A back.
        t.merge(a, a2).unwrap();
        assert!((t.area(a) - 2.0).abs() < EPS);
        assert_eq!(t.region_ids().count(), 2);
    }

    #[test]
    fn merging_strangers_is_refused() {
        let mut t = Topology::default();
        let sq = |t: &mut Topology, x: f64| {
            let r = [pt(x, 0.), pt(x + 1., 0.), pt(x + 1., 1.), pt(x, 1.)].map(|p| t.add_vertex(p));
            t.add_region(r.to_vec()).unwrap()
        };
        let a = sq(&mut t, 0.0);
        let b = sq(&mut t, 5.0);
        assert_eq!(t.merge(a, b), Err(TopologyError::NotAdjacent));
    }

    #[test]
    fn holes_and_hits() {
        let mut t = Topology::default();
        let outer = [pt(0., 0.), pt(10., 0.), pt(10., 10.), pt(0., 10.)].map(|p| t.add_vertex(p));
        let lake = [pt(4., 4.), pt(6., 4.), pt(6., 6.), pt(4., 6.)].map(|p| t.add_vertex(p));
        let country = t.add_region(outer.to_vec()).unwrap();
        t.add_hole(country, 0, lake.to_vec()).unwrap();
        let isle = t.add_region(lake.to_vec()).unwrap();
        assert!((t.area(country) - 96.0).abs() < EPS);
        assert_eq!(t.hit(pt(1., 1.)), Some(country));
        assert_eq!(
            t.hit(pt(5., 5.)),
            Some(isle),
            "the hole isn't part of the country; the island is hit"
        );
        assert_eq!(t.hit(pt(20., 20.)), None);
        // The lake shore is shared: moving it changes both.
        t.move_vertex(lake[0], pt(3., 3.)).unwrap();
        assert!((t.area(country) + t.area(isle) - 100.0).abs() < EPS);
    }

    #[test]
    fn snapping_finds_the_nearest_corner() {
        let (t, v, _) = three_regions();
        assert_eq!(t.snap(pt(1.02, 0.97), 0.1), Some(v[4]));
        assert_eq!(t.snap(pt(1.5, 1.5), 0.1), None);
    }
}

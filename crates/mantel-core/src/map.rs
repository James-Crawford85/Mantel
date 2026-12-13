//! Maps and the things drawn on them (design §8).
//!
//! A map is an image (or a blank canvas) that belongs to a place. Map
//! coordinates are the image's pixels, with (0, 0) at the top left. A child
//! map is anchored in its parent by the four corners of its image, given in
//! the parent's coordinates, which covers moving, rotating, scaling and a
//! four-corner warp.

use serde::{Deserialize, Serialize};

use crate::{DateRange, Id, Visibility};

/// A point in a map's pixel coordinates.
pub type Point = [f64; 2];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Map {
    pub id: Id,
    /// The place the map shows.
    pub place: Id,
    pub name: String,
    /// The tiled image, by asset name. `None` for a blank canvas.
    #[serde(default)]
    pub image: Option<String>,
    /// Size in pixels (of the image, or of the blank canvas).
    pub width: u32,
    pub height: u32,
    /// The canvas colour of a blank map, as CSS.
    #[serde(default)]
    pub background: Option<String>,
    /// The map this one sits inside, and where: the positions of this map's
    /// top-left, top-right, bottom-right and bottom-left corners on it.
    #[serde(default)]
    pub parent: Option<Id>,
    #[serde(default)]
    pub anchor: Option<[Point; 4]>,
    /// Maps of one place with the same parent and a floor form a stack of
    /// levels shown one at a time. Lower `floor_order` is further down.
    #[serde(default)]
    pub floor: Option<String>,
    #[serde(default)]
    pub floor_order: i32,
    /// Distance units per pixel, set by measuring a known distance.
    #[serde(default)]
    pub scale: Option<f64>,
    /// The unit `scale` is in: "miles", "km", "feet", "leagues" or the GM's own.
    #[serde(default = "default_unit")]
    pub unit: String,
    #[serde(default)]
    pub valid: DateRange,
    #[serde(default)]
    pub visibility: Visibility,
    #[serde(default)]
    pub created: i64,
}

fn default_unit() -> String {
    "miles".into()
}

impl Map {
    /// A blank map of a place, not yet anchored anywhere.
    pub fn new(place: Id, name: impl Into<String>, width: u32, height: u32) -> Map {
        Map {
            id: crate::new_id(),
            place,
            name: name.into(),
            image: None,
            width,
            height,
            background: None,
            parent: None,
            anchor: None,
            floor: None,
            floor_order: 0,
            scale: None,
            unit: default_unit(),
            valid: DateRange::ALWAYS,
            visibility: Visibility::GmOnly,
            created: 0,
        }
    }

    /// Where this map sits in its parent, if it's anchored.
    pub fn placement(&self) -> Option<Homography> {
        let a = self.anchor?;
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        Homography::from_quads([[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]], a)
    }
}

/// Something drawn on a map. Milestone 1 has pins; regions, routes, labels
/// and fronts come with Milestone 2 as more shapes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapItem {
    pub id: Id,
    pub map: Id,
    pub shape: Shape,
    /// The entity it stands for, if any.
    #[serde(default)]
    pub entity: Option<Id>,
    /// Text shown by it; empty means the entity's name.
    #[serde(default)]
    pub label: String,
    /// An icon name and a CSS colour; empty means the entity kind's.
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    /// Shown only while the map is drawn at least / at most this many screen
    /// pixels per map pixel.
    #[serde(default)]
    pub min_zoom: Option<f64>,
    #[serde(default)]
    pub max_zoom: Option<f64>,
    #[serde(default)]
    pub layer: String,
    #[serde(default)]
    pub valid: DateRange,
    #[serde(default)]
    pub visibility: Visibility,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Shape {
    Pin { at: Point },
}

impl Shape {
    pub fn kind(&self) -> &'static str {
        match self {
            Shape::Pin { .. } => "pin",
        }
    }
}

/// A projective transform between two planes: maps a child map's pixels to
/// its parent's. Rows of a 3×3 matrix with `m[2][2] = 1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Homography(pub [[f64; 3]; 3]);

impl Homography {
    /// The transform taking the four points `from` to the four points `to`.
    /// `None` when either quad is degenerate (three points on a line).
    pub fn from_quads(from: [Point; 4], to: [Point; 4]) -> Option<Homography> {
        let a = Self::square_to_quad(from)?;
        let b = Self::square_to_quad(to)?;
        Some(b.then_after(&a.inverse()?))
    }

    /// The transform from the unit square's corners (0,0), (1,0), (1,1), (0,1) to `q`.
    fn square_to_quad(q: [Point; 4]) -> Option<Homography> {
        let [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = q;
        let (dx1, dx2, dx3) = (x1 - x2, x3 - x2, x0 - x1 + x2 - x3);
        let (dy1, dy2, dy3) = (y1 - y2, y3 - y2, y0 - y1 + y2 - y3);
        let det = dx1 * dy2 - dx2 * dy1;
        if det.abs() < 1e-12 {
            return None;
        }
        let g = (dx3 * dy2 - dx2 * dy3) / det;
        let h = (dx1 * dy3 - dx3 * dy1) / det;
        let m = Homography([
            [x1 - x0 + g * x1, x3 - x0 + h * x3, x0],
            [y1 - y0 + g * y1, y3 - y0 + h * y3, y0],
            [g, h, 1.0],
        ]);
        // Reject quads that fold over themselves.
        m.inverse().map(|_| m)
    }

    pub fn apply(&self, [x, y]: Point) -> Point {
        let m = &self.0;
        let w = m[2][0] * x + m[2][1] * y + m[2][2];
        [
            (m[0][0] * x + m[0][1] * y + m[0][2]) / w,
            (m[1][0] * x + m[1][1] * y + m[1][2]) / w,
        ]
    }

    /// `self ∘ other`: apply `other` first, then `self`.
    pub fn then_after(&self, other: &Homography) -> Homography {
        let (a, b) = (&self.0, &other.0);
        let mut m = [[0.0; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|k| a[i][k] * b[k][j]).sum();
            }
        }
        Homography(m).normalized()
    }

    pub fn inverse(&self) -> Option<Homography> {
        let m = &self.0;
        let c = |r1: usize, c1: usize, r2: usize, c2: usize| {
            m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1]
        };
        let inv = [
            [c(1, 1, 2, 2), -c(0, 1, 2, 2), c(0, 1, 1, 2)],
            [-c(1, 0, 2, 2), c(0, 0, 2, 2), -c(0, 0, 1, 2)],
            [c(1, 0, 2, 1), -c(0, 0, 2, 1), c(0, 0, 1, 1)],
        ];
        let det = m[0][0] * inv[0][0] + m[0][1] * inv[1][0] + m[0][2] * inv[2][0];
        if det.abs() < 1e-12 || !det.is_finite() {
            return None;
        }
        let mut out = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                out[i][j] = inv[i][j] / det;
            }
        }
        Some(Homography(out).normalized())
    }

    fn normalized(self) -> Homography {
        let s = self.0[2][2];
        if s.abs() < 1e-15 {
            return self;
        }
        Homography(self.0.map(|r| r.map(|v| v / s)))
    }
}

/// Is this anchor usable: four distinct corners forming a convex quad, in
/// either winding (a mirrored map is allowed).
pub fn anchor_is_valid(a: &[Point; 4]) -> bool {
    if a.iter().flatten().any(|v| !v.is_finite()) {
        return false;
    }
    let cross = |i: usize| {
        let (p, q, r) = (a[i], a[(i + 1) % 4], a[(i + 2) % 4]);
        (q[0] - p[0]) * (r[1] - q[1]) - (q[1] - p[1]) * (r[0] - q[0])
    };
    let signs: Vec<f64> = (0..4).map(cross).collect();
    signs.iter().all(|&s| s > 1e-9) || signs.iter().all(|&s| s < -1e-9)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
    }

    #[test]
    fn corners_land_on_the_anchor() {
        let mut m = Map::new(crate::new_id(), "City", 400, 200);
        // Rotated, scaled and warped.
        m.anchor = Some([[100.0, 50.0], [180.0, 70.0], [170.0, 130.0], [95.0, 100.0]]);
        let h = m.placement().unwrap();
        assert!(close(h.apply([0.0, 0.0]), [100.0, 50.0]));
        assert!(close(h.apply([400.0, 0.0]), [180.0, 70.0]));
        assert!(close(h.apply([400.0, 200.0]), [170.0, 130.0]));
        assert!(close(h.apply([0.0, 200.0]), [95.0, 100.0]));
        let back = h.inverse().unwrap();
        let p = [123.0, 77.0];
        assert!(close(back.apply(h.apply(p)), p));
    }

    #[test]
    fn plain_scaling_is_linear() {
        let mut m = Map::new(crate::new_id(), "Region", 1000, 500);
        m.anchor = Some([[10.0, 20.0], [110.0, 20.0], [110.0, 70.0], [10.0, 70.0]]);
        let h = m.placement().unwrap();
        assert!(close(h.apply([500.0, 250.0]), [60.0, 45.0]));
    }

    #[test]
    fn bad_anchors_are_refused() {
        assert!(anchor_is_valid(&[
            [0.0, 0.0],
            [1.0, 0.0],
            [1.0, 1.0],
            [0.0, 1.0]
        ]));
        assert!(anchor_is_valid(&[
            [0.0, 0.0],
            [0.0, 1.0],
            [1.0, 1.0],
            [1.0, 0.0]
        ]));
        // Bow tie.
        assert!(!anchor_is_valid(&[
            [0.0, 0.0],
            [1.0, 1.0],
            [1.0, 0.0],
            [0.0, 1.0]
        ]));
        // Three corners on a line.
        assert!(!anchor_is_valid(&[
            [0.0, 0.0],
            [1.0, 0.0],
            [2.0, 0.0],
            [0.0, 1.0]
        ]));
        assert!(!anchor_is_valid(&[
            [0.0, f64::NAN],
            [1.0, 0.0],
            [1.0, 1.0],
            [0.0, 1.0]
        ]));
    }
}

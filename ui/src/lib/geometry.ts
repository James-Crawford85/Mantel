// Projective transforms between map planes (mirrors mantel-core map.rs).
// A child map's pixels map to its parent's through the homography given by
// where its four corners sit on the parent.

import type { Point } from "./api";

/** 3×3 matrix, row-major, m[8] = 1. */
export type H = number[];

export const IDENTITY: H = [1, 0, 0, 0, 1, 0, 0, 0, 1];

export function apply(h: H, [x, y]: Point): Point {
  const w = h[6]! * x + h[7]! * y + h[8]!;
  return [(h[0]! * x + h[1]! * y + h[2]!) / w, (h[3]! * x + h[4]! * y + h[5]!) / w];
}

/** a ∘ b: apply b first, then a. */
export function compose(a: H, b: H): H {
  const m: number[] = [];
  for (let i = 0; i < 3; i++)
    for (let j = 0; j < 3; j++) m.push(a[i * 3]! * b[j]! + a[i * 3 + 1]! * b[3 + j]! + a[i * 3 + 2]! * b[6 + j]!);
  return normalize(m);
}

export function invert(h: H): H | null {
  const [a, b, c, d, e, f, g, k, l] = h as [number, number, number, number, number, number, number, number, number];
  const A = e * l - f * k, B = -(d * l - f * g), C = d * k - e * g;
  const det = a * A + b * B + c * C;
  if (!Number.isFinite(det) || Math.abs(det) < 1e-12) return null;
  const inv = [A, -(b * l - c * k), b * f - c * e, B, a * l - c * g, -(a * f - c * d), C, -(a * k - b * g), a * e - b * d];
  return normalize(inv.map((v) => v / det));
}

function normalize(m: number[]): H {
  const s = m[8]!;
  return Math.abs(s) < 1e-15 ? m : m.map((v) => v / s);
}

function squareToQuad(q: Point[]): H | null {
  const [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = q as [Point, Point, Point, Point];
  const dx1 = x1 - x2, dx2 = x3 - x2, dx3 = x0 - x1 + x2 - x3;
  const dy1 = y1 - y2, dy2 = y3 - y2, dy3 = y0 - y1 + y2 - y3;
  const det = dx1 * dy2 - dx2 * dy1;
  if (Math.abs(det) < 1e-12) return null;
  const g = (dx3 * dy2 - dx2 * dy3) / det;
  const h = (dx1 * dy3 - dx3 * dy1) / det;
  return [x1 - x0 + g * x1, x3 - x0 + h * x3, x0, y1 - y0 + g * y1, y3 - y0 + h * y3, y0, g, h, 1];
}

/** The transform taking quad `from` to quad `to` (corners in the same order). */
export function fromQuads(from: Point[], to: Point[]): H | null {
  const a = squareToQuad(from);
  const b = squareToQuad(to);
  const ai = a && invert(a);
  return b && ai ? compose(b, ai) : null;
}

/** A rectangle's corners: top-left, top-right, bottom-right, bottom-left. */
export function rectCorners(w: number, h: number, x = 0, y = 0): [Point, Point, Point, Point] {
  return [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
}

/** Four corners make a convex quad that doesn't fold (either winding). */
export function isConvex(q: Point[]): boolean {
  const s = q.map((p, i) => {
    const b = q[(i + 1) % 4]!, c = q[(i + 2) % 4]!;
    return (b[0] - p[0]) * (c[1] - b[1]) - (b[1] - p[1]) * (c[0] - b[0]);
  });
  return s.every((v) => v > 1e-9) || s.every((v) => v < -1e-9);
}

export function inQuad(q: Point[], [x, y]: Point): boolean {
  let inside = false;
  for (let i = 0, j = q.length - 1; i < q.length; j = i++) {
    const [xi, yi] = q[i]!, [xj, yj] = q[j]!;
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

export const dist = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]);

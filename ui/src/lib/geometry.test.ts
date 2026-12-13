import { describe, expect, it } from "vitest";
import { apply, compose, fromQuads, inQuad, invert, isConvex, rectCorners } from "./geometry";
import type { Point } from "./api";

const near = (a: Point, b: Point) => {
  expect(a[0]).toBeCloseTo(b[0], 6);
  expect(a[1]).toBeCloseTo(b[1], 6);
};

describe("map geometry", () => {
  const anchor: Point[] = [[100, 50], [180, 70], [170, 130], [95, 100]];
  const h = fromQuads(rectCorners(400, 200), anchor)!;

  it("puts the corners on the anchor (as the Rust side does)", () => {
    rectCorners(400, 200).forEach((c, i) => near(apply(h, c), anchor[i]!));
  });

  it("inverts and composes", () => {
    const back = invert(h)!;
    near(apply(back, apply(h, [123, 77])), [123, 77]);
    const twice = compose(h, h);
    near(apply(twice, [3, 4]), apply(h, apply(h, [3, 4])));
  });

  it("checks quads", () => {
    expect(isConvex(anchor)).toBe(true);
    expect(isConvex([[0, 0], [1, 1], [1, 0], [0, 1]])).toBe(false);
    expect(inQuad(anchor, [130, 90])).toBe(true);
    expect(inQuad(anchor, [90, 40])).toBe(false);
  });
});

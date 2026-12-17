import { expect, it } from "vitest";
import { bounds, hit, localPoint, newLayer } from "./composition";
const context = {
  measureText: (text: string) => ({ width: text.length * 10 }),
  font: "",
} as unknown as CanvasRenderingContext2D;
it("uses rotated and scaled layer coordinates for selection and physical alignment", () => {
  const layer = {
    ...newLayer("rectangle"),
    x: 20,
    y: 30,
    width: 100,
    height: 20,
    angle: 90,
    scaleX: 2,
    scaleY: 1,
  };
  const [x, y] = localPoint(layer, 20, 50);
  expect(x).toBeCloseTo(10);
  expect(y).toBeCloseTo(0);
  expect(hit(layer, 20, 50, context)).toBe(true);
  expect(hit(layer, 50, 30, context)).toBe(false);
  const [width, height] = bounds(layer, context);
  expect(width).toBeCloseTo(20);
  expect(height).toBeCloseTo(200);
  expect(hit({ ...layer, visible: false }, 20, 50, context)).toBe(false);
});
it("keeps text scaling independent of its font size and counts explicit lines", () => {
  const layer = {
    ...newLayer("text"),
    text: "AB\nC",
    fontSize: 20,
    scaleX: 2,
    scaleY: 1,
  };
  expect(bounds(layer, context)).toEqual([40, 50]);
  expect(bounds({ ...layer, fontSize: 40 }, context)).toEqual([40, 100]);
});

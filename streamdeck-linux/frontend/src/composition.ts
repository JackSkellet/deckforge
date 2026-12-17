import { newId } from "./ids";
export const SIZE = 288;
export type Kind =
  "rectangle" | "ellipse" | "triangle" | "line" | "text" | "image";
export interface Layer {
  id: string;
  name: string;
  kind: Kind;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleX: number;
  scaleY: number;
  angle: number;
  opacity: number;
  visible: boolean;
  flipX: boolean;
  flipY: boolean;
  fill: string;
  stroke: string;
  strokeWidth: number;
  radius: number;
  text: string;
  fontFamily: string;
  fontSize: number;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  asset?: string;
  gradient?: {
    angle: number;
    stops: { offset: number; color: string }[];
  } | null;
}
export interface Composition {
  version: 1;
  layers: Layer[];
}
export interface Design {
  dirty?: boolean;
  creation_id?: string;
  id?: string;
  revision?: string;
  name: string;
  document: Composition;
  selected: string | null;
}
export const emptyDesign = (): Design => ({
  creation_id: newId(),
  name: "Custom icon",
  document: { version: 1, layers: [] },
  selected: null,
});
export function newLayer(kind: Kind): Layer {
  return {
    id: newId(),
    name: kind === "text" ? "Text" : kind[0].toUpperCase() + kind.slice(1),
    kind,
    x: 144,
    y: 144,
    width: kind === "line" ? 250 : 240,
    height: kind === "line" ? 4 : 240,
    scaleX: 1,
    scaleY: 1,
    angle: 0,
    opacity: 1,
    visible: true,
    flipX: false,
    flipY: false,
    fill: kind === "text" ? "#ffffff" : "#4285e8",
    stroke: "#ffffff",
    strokeWidth: 0,
    radius: 0,
    text: "Text",
    fontFamily: "Arial",
    fontSize: 48,
    bold: false,
    italic: false,
    underline: false,
  };
}
export function font(layer: Layer) {
  return `${layer.italic ? "italic " : ""}${layer.bold ? "bold " : ""}${layer.fontSize}px ${JSON.stringify(layer.fontFamily.trim() || "Arial")}`;
}
export function dimensions(
  layer: Layer,
  context: CanvasRenderingContext2D,
): [number, number] {
  if (layer.kind !== "text") return [layer.width, layer.height];
  context.font = font(layer);
  const lines = layer.text.split("\n");
  return [
    Math.max(1, ...lines.map((line) => context.measureText(line).width)),
    layer.fontSize * 1.25 * lines.length,
  ];
}
export function localPoint(
  layer: Layer,
  x: number,
  y: number,
): [number, number] {
  const angle = (-layer.angle * Math.PI) / 180,
    dx = x - layer.x,
    dy = y - layer.y;
  return [
    (dx * Math.cos(angle) - dy * Math.sin(angle)) / layer.scaleX,
    (dx * Math.sin(angle) + dy * Math.cos(angle)) / layer.scaleY,
  ];
}
export function bounds(
  layer: Layer,
  context: CanvasRenderingContext2D,
): [number, number] {
  const [width, height] = dimensions(layer, context),
    a = (layer.angle * Math.PI) / 180;
  const w = (width + layer.strokeWidth) * layer.scaleX,
    h = (height + layer.strokeWidth) * layer.scaleY;
  return [
    Math.abs(Math.cos(a)) * w + Math.abs(Math.sin(a)) * h,
    Math.abs(Math.sin(a)) * w + Math.abs(Math.cos(a)) * h,
  ];
}
export function hit(
  layer: Layer,
  x: number,
  y: number,
  context: CanvasRenderingContext2D,
) {
  if (!layer.visible) return false;
  const [px, py] = localPoint(layer, x, y),
    [w, h] = dimensions(layer, context);
  return Math.abs(px) <= w / 2 && Math.abs(py) <= h / 2;
}
export function renderComposition(
  canvas: HTMLCanvasElement,
  document: Composition,
  images: Map<string, HTMLImageElement>,
  selected?: string | null,
) {
  canvas.width = SIZE;
  canvas.height = SIZE;
  const c = canvas.getContext("2d")!;
  c.clearRect(0, 0, SIZE, SIZE);
  for (const layer of document.layers) {
    if (!layer.visible) continue;
    for (const color of [
      layer.fill,
      layer.stroke,
      ...(layer.gradient?.stops.map((s) => s.color) ?? []),
    ]) {
      if (!/^(#[0-9a-f]{6}([0-9a-f]{2})?|transparent)$/i.test(color))
        throw Error("Use a hexadecimal color or transparent");
    }
    const [w, h] = dimensions(layer, c);
    c.save();
    c.translate(layer.x, layer.y);
    c.rotate((layer.angle * Math.PI) / 180);
    c.scale(
      layer.scaleX * (layer.flipX ? -1 : 1),
      layer.scaleY * (layer.flipY ? -1 : 1),
    );
    c.translate(-w / 2, -h / 2);
    c.globalAlpha = layer.opacity;
    c.fillStyle = layer.fill;
    c.strokeStyle = layer.stroke;
    c.lineWidth = layer.strokeWidth;
    if (layer.gradient) {
      const a = (layer.gradient.angle * Math.PI) / 180,
        dx = (Math.cos(a) * w) / 2,
        dy = (Math.sin(a) * h) / 2;
      const gradient = c.createLinearGradient(
        w / 2 - dx,
        h / 2 - dy,
        w / 2 + dx,
        h / 2 + dy,
      );
      for (const stop of [...layer.gradient.stops].sort(
        (a, b) => a.offset - b.offset,
      ))
        gradient.addColorStop(stop.offset, stop.color);
      c.fillStyle = gradient;
    }
    if (layer.kind === "image") {
      const image = layer.asset && images.get(layer.asset);
      if (!image) throw Error("Image layer is still loading");
      c.drawImage(image, 0, 0, w, h);
    } else if (layer.kind === "text") {
      c.font = font(layer);
      c.textBaseline = "middle";
      c.textAlign = "center";
      layer.text.split("\n").forEach((line, i) => {
        const y = layer.fontSize * 1.25 * (i + 0.5);
        if (layer.strokeWidth) c.strokeText(line, w / 2, y);
        c.fillText(line, w / 2, y);
        if (layer.underline)
          c.fillRect(
            (w - c.measureText(line).width) / 2,
            y + layer.fontSize * 0.45,
            c.measureText(line).width,
            Math.max(1, layer.fontSize / 16),
          );
      });
    } else {
      c.beginPath();
      if (layer.kind === "ellipse")
        c.ellipse(w / 2, h / 2, w / 2, h / 2, 0, 0, Math.PI * 2);
      else if (layer.kind === "triangle") {
        c.moveTo(w / 2, 0);
        c.lineTo(w, h);
        c.lineTo(0, h);
        c.closePath();
      } else c.roundRect(0, 0, w, h, Math.min(layer.radius, w / 2, h / 2));
      c.fill();
      if (layer.strokeWidth) c.stroke();
    }
    c.restore();
  }
  const layer = document.layers.find((l) => l.id === selected && l.visible);
  if (layer) {
    const [w, h] = dimensions(layer, c);
    c.save();
    c.translate(layer.x, layer.y);
    c.rotate((layer.angle * Math.PI) / 180);
    c.strokeStyle = "#ffffff";
    c.lineWidth = 1;
    c.setLineDash([3, 3]);
    c.strokeRect(
      (-w * layer.scaleX) / 2,
      (-h * layer.scaleY) / 2,
      w * layer.scaleX,
      h * layer.scaleY,
    );
    c.setLineDash([]);
    c.fillStyle = "#8fdbc5";
    for (const x of [-1, 1])
      for (const y of [-1, 1])
        c.fillRect(
          (x * w * layer.scaleX) / 2 - 4,
          (y * h * layer.scaleY) / 2 - 4,
          8,
          8,
        );
    c.beginPath();
    c.arc(0, (-h * layer.scaleY) / 2 - 18, 5, 0, 2 * Math.PI);
    c.fill();
    c.restore();
  }
}

import { newId } from "./ids";
import { useEffect, useRef, useState } from "react";
import { pick, request } from "./bridge";
import { Modal } from "./Panels";
import { Field, Check } from "./Fields";
import { IconLibrary } from "./IconLibrary";
import { getFormDraft, setFormDraft } from "./transient";
import {
  SIZE,
  bounds,
  dimensions,
  emptyDesign,
  font,
  hit,
  localPoint,
  newLayer,
  renderComposition,
  type Composition,
  type Design,
  type Kind,
  type Layer,
} from "./composition";
interface Source {
  asset: string;
  image: string;
  width: number;
  height: number;
  frames: number;
  source_hash: string;
}
interface Saved {
  id: string;
  revision: string;
  name: string;
  document: Composition;
  image_path: string;
}
const api = <T,>(payload: object) => request<T>("icon_composer", payload);
const clamp = (v: number, min: number, max: number) =>
  Math.max(min, Math.min(max, v));
export function IconComposer({
  draftKey,
  onChoose,
  onClose,
}: {
  draftKey: string;
  onChoose?: (path: string) => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState<Design>(
    () => getFormDraft(draftKey) ?? emptyDesign(),
  );
  const current = useRef(draft);
  current.current = draft;
  const [past, setPast] = useState<Design[]>([]),
    [future, setFuture] = useState<Design[]>([]);
  const [catalog, setCatalog] = useState<Saved[]>([]),
    [fonts, setFonts] = useState<string[]>([]);
  const [renderError, setRenderError] = useState("");
  const [previewRetry, setPreviewRetry] = useState(0);
  const [error, setError] = useState(""),
    [notice, setNotice] = useState(""),
    [busy, setBusy] = useState(false),
    [ready, setReady] = useState(false);
  const [library, setLibrary] = useState(false),
    [remove, setRemove] = useState(false);
  const [pendingImage, setPendingImage] = useState<{
    path: string;
    frame: number;
    source: Source;
  } | null>(null);
  const canvas = useRef<HTMLCanvasElement>(null),
    alive = useRef(true);
  const images = useRef(new Map<string, Promise<HTMLImageElement>>()),
    revisions = useRef(new Map<string, string>());
  const drag = useRef<{
    pointer: number;
    x: number;
    y: number;
    layer: Layer;
    before: Design;
    mode: "move" | "resize" | "rotate";
    moved: boolean;
  } | null>(null);
  const selected = draft.document.layers.find((l) => l.id === draft.selected);
  function replace(value: Design, persist = true) {
    current.current = value;
    setDraft(value);
    if (persist) setFormDraft(draftKey, value);
  }
  function commit(value: Design, dirty = true) {
    setPast((p) => [...p.slice(-49), current.current]);
    setFuture([]);
    replace({ ...value, dirty });
    setNotice("");
  }
  function patch(changes: Partial<Layer>) {
    if (selected)
      commit({
        ...draft,
        document: {
          version: 1,
          layers: draft.document.layers.map((l) =>
            l.id === selected.id ? { ...l, ...changes } : l,
          ),
        },
      });
  }
  async function refresh() {
    const value = await api<{ designs: Saved[]; errors: string[] }>({
      operation: "list",
    });
    if (alive.current) {
      setCatalog(value.designs);
      if (value.errors.length) setError(value.errors.join("; "));
    }
  }
  useEffect(() => {
    alive.current = true;
    void refresh().catch((e) => setError(String(e)));
    void request<string[]>("fonts")
      .then(setFonts)
      .catch(() => {});
    return () => {
      alive.current = false;
    };
  }, []);
  async function loadImages(document: Composition) {
    const ids = [
      ...new Set(
        document.layers.filter((l) => l.kind === "image").map((l) => l.asset!),
      ),
    ];
    for (const key of images.current.keys())
      if (!ids.includes(key)) images.current.delete(key);
    const pairs = await Promise.all(
      ids.map(async (id) => {
        if (!images.current.has(id))
          images.current.set(
            id,
            api<string>({ operation: "asset", id }).then(
              (data) =>
                new Promise<HTMLImageElement>((resolve, reject) => {
                  const image = new Image();
                  image.onload = () => resolve(image);
                  image.onerror = () =>
                    reject(Error("Cannot decode image layer"));
                  image.src = data;
                }),
            ),
          );
        const pending = images.current.get(id)!;
        try {
          return [id, await pending] as const;
        } catch (error) {
          if (images.current.get(id) === pending) images.current.delete(id);
          throw error;
        }
      }),
    );
    await Promise.all(
      document.layers
        .filter((l) => l.kind === "text")
        .map((l) => window.document.fonts?.load(font(l))),
    );
    return new Map(pairs);
  }
  useEffect(() => {
    let live = true;
    setReady(false);
    void loadImages(draft.document)
      .then((loaded) => {
        if (!live || !canvas.current) return;
        renderComposition(
          canvas.current,
          draft.document,
          loaded,
          draft.selected,
        );
        setReady(true);
        setRenderError("");
      })
      .catch((e) => {
        if (live) setRenderError(String(e));
      });
    return () => {
      live = false;
    };
  }, [draft.document, draft.selected, previewRetry]);
  function add(kind: Kind, changes: Partial<Layer> = {}) {
    if (draft.document.layers.length >= 64) {
      setError("A design can contain up to 64 layers.");
      return;
    }
    const layer = { ...newLayer(kind), ...changes };
    commit({
      ...draft,
      document: { version: 1, layers: [...draft.document.layers, layer] },
      selected: layer.id,
    });
  }
  function addImage(source: Source) {
    const scale = Math.min(240 / source.width, 240 / source.height);
    add("image", {
      asset: source.asset,
      width: source.width,
      height: source.height,
      scaleX: scale,
      scaleY: scale,
    });
    setPendingImage(null);
  }
  async function importImage(path?: string) {
    setBusy(true);
    setError("");
    try {
      path ??= (await pick("image")) ?? undefined;
      if (!path) return;
      const source = await api<Source>({ operation: "source", path, frame: 0 });
      if (!alive.current) return;
      if (source.frames > 1) setPendingImage({ path, frame: 0, source });
      else addImage(source);
    } catch (e) {
      setError(String(e));
    } finally {
      if (alive.current) setBusy(false);
    }
  }
  async function frame(index: number) {
    if (!pendingImage) return;
    setBusy(true);
    try {
      const source = await api<Source>({
        operation: "source",
        path: pendingImage.path,
        frame: index,
        source_hash: pendingImage.source.source_hash,
      });
      if (alive.current)
        setPendingImage({ ...pendingImage, frame: index, source });
    } catch (e) {
      setError(String(e));
    } finally {
      if (alive.current) setBusy(false);
    }
  }
  async function save(use: boolean) {
    if (!ready || busy || drag.current) return;
    const encoder = new TextEncoder();
    const name = draft.name.trim();
    if (!name || encoder.encode(name).length > 120 || /[\p{Cc}]/u.test(name)) {
      setError("Design name must be 1–120 UTF-8 bytes and contain no control characters.");
      return;
    }
    for (const layer of draft.document.layers) {
      for (const [key, max] of [["name", 120], ["text", 2048], ["fontFamily", 256]] as const) {
        if (encoder.encode(layer[key]).length > max || layer[key].includes("\0")) {
          setError(`Layer ${key} must fit within ${max} UTF-8 bytes and contain no null characters.`);
          return;
        }
      }
    }
    if (encoder.encode(JSON.stringify(draft.document)).length > 128 * 1024) {
      setError("Icon design exceeds 128 KiB.");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const document = draft.document,
        output = window.document.createElement("canvas");
      renderComposition(output, document, await loadImages(document));
      const result = await api<Saved>({
        operation: "save",
        id: draft.id ?? null,
        creation_id: draft.creation_id,
        expected_revision: draft.id
          ? (revisions.current.get(draft.id) ?? draft.revision)
          : null,
        name,
        document,
        image: output.toDataURL("image/png"),
      });
      if (!alive.current) return;
      revisions.current.set(result.id, result.revision);
      replace({
        ...draft,
        id: result.id,
        revision: result.revision,
        dirty: false,
      });
      if (use && onChoose) {
        onChoose(result.image_path);
        setFormDraft(draftKey, undefined);
        onClose();
      } else {
        setNotice("Design saved.");
        await refresh();
      }
    } catch (e) {
      if (alive.current) setError(String(e));
    } finally {
      if (alive.current) setBusy(false);
    }
  }
  async function exportPng() {
    if (!ready || busy) return;
    setBusy(true);
    setError("");
    try {
      const path = await pick("export_icon");
      if (!path) return;
      const output = window.document.createElement("canvas");
      renderComposition(
        output,
        draft.document,
        await loadImages(draft.document),
      );
      await api({
        operation: "export",
        path,
        document: draft.document,
        image: output.toDataURL("image/png"),
      });
      if (alive.current) setNotice("PNG exported.");
    } catch (e) {
      if (alive.current) setError(String(e));
    } finally {
      if (alive.current) setBusy(false);
    }
  }
  async function load(id: string) {
    if (!id) return;
    setBusy(true);
    try {
      const value = await api<Saved>({ operation: "load", id });
      if (alive.current) {
        revisions.current.set(value.id, value.revision);
        setPast([]);
        setFuture([]);
        replace({
          ...value,
          selected: value.document.layers.at(-1)?.id ?? null,
          dirty: false,
        });
      }
    } catch (e) {
      setError(String(e));
    } finally {
      if (alive.current) setBusy(false);
    }
  }
  async function removeDesign() {
    setBusy(true);
    try {
      await api({
        operation: "remove",
        id: draft.id,
        expected_revision: revisions.current.get(draft.id!) ?? draft.revision,
      });
      if (alive.current) {
        revisions.current.delete(draft.id!);
        const creation_id = newId();
        const detach = (design: Design): Design =>
          design.id === draft.id
            ? { ...design, id: undefined, revision: undefined, creation_id, dirty: true }
            : design;
        setPast((history) => history.map(detach));
        setFuture((history) => history.map(detach));
        replace(detach(draft));
        setRemove(false);
        await refresh();
      }
    } catch (e) {
      setError(String(e));
    } finally {
      if (alive.current) setBusy(false);
    }
  }
  function undo(redo = false) {
    const source = redo ? future : past,
      value = source.at(-1);
    if (!value) return;
    if (redo) {
      setFuture(source.slice(0, -1));
      setPast((p) => [...p, draft]);
    } else {
      setPast(source.slice(0, -1));
      setFuture((f) => [...f, draft]);
    }
    replace({ ...value, dirty: true });
  }
  function duplicate() {
    if (selected)
      add(selected.kind, {
        ...selected,
        id: newId(),
        name: `${selected.name} copy`.slice(0, 120),
        x: clamp(selected.x + 8, -1152, 1440),
        y: clamp(selected.y + 8, -1152, 1440),
      });
  }
  function erase() {
    if (selected)
      commit({
        ...draft,
        document: {
          version: 1,
          layers: draft.document.layers.filter((l) => l.id !== selected.id),
        },
        selected: null,
      });
  }
  function reorder(direction: number) {
    if (!selected) return;
    const layers = [...draft.document.layers],
      index = layers.indexOf(selected),
      next = clamp(index + direction, 0, layers.length - 1);
    [layers[index], layers[next]] = [layers[next], layers[index]];
    commit({ ...draft, document: { version: 1, layers } });
  }
  function point(e: React.PointerEvent<HTMLCanvasElement>): [number, number] {
    const rect = e.currentTarget.getBoundingClientRect();
    return [
      ((e.clientX - rect.left) / rect.width) * SIZE,
      ((e.clientY - rect.top) / rect.height) * SIZE,
    ];
  }
  function pointerDown(e: React.PointerEvent<HTMLCanvasElement>) {
    if (busy || !ready || e.button !== 0 || drag.current) return;
    const [x, y] = point(e),
      c = e.currentTarget.getContext("2d")!;
    let layer = selected,
      mode: "move" | "resize" | "rotate" = "move";
    if (layer?.visible) {
      const [px, py] = localPoint(layer, x, y),
        [w, h] = dimensions(layer, c);
      if (
        Math.abs(px * layer.scaleX) < 10 &&
        Math.abs(py * layer.scaleY + (h * layer.scaleY) / 2 + 18) < 10
      )
        mode = "rotate";
      else if (
        Math.abs(Math.abs(px) - w / 2) * layer.scaleX < 10 &&
        Math.abs(Math.abs(py) - h / 2) * layer.scaleY < 10
      )
        mode = "resize";
      else layer = undefined;
    }
    if (!layer)
      layer = [...draft.document.layers].reverse().find((l) => hit(l, x, y, c));
    replace({ ...draft, selected: layer?.id ?? null });
    if (!layer) return;
    e.currentTarget.focus();
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = {
      pointer: e.pointerId,
      x,
      y,
      layer: { ...layer },
      before: draft,
      mode,
      moved: false,
    };
  }
  function pointerMove(e: React.PointerEvent<HTMLCanvasElement>) {
    const d = drag.current;
    if (!d || d.pointer !== e.pointerId) return;
    const [x, y] = point(e);
    if (!Number.isFinite(x) || !Number.isFinite(y) || (!d.moved && x === d.x && y === d.y)) return;
    d.moved = true;
    let patch: Partial<Layer>;
    if (d.mode === "move")
      patch = {
        x: clamp(d.layer.x + x - d.x, -1152, 1440),
        y: clamp(d.layer.y + y - d.y, -1152, 1440),
      };
    else if (d.mode === "rotate") {
      let angle =
        (Math.atan2(y - d.layer.y, x - d.layer.x) * 180) / Math.PI + 90;
      if (e.shiftKey) angle = Math.round(angle / 15) * 15;
      patch = { angle };
    } else {
      const [px, py] = localPoint({ ...d.layer, scaleX: 1, scaleY: 1 }, x, y),
        [w, h] = dimensions(d.layer, e.currentTarget.getContext("2d")!);
      let sx = clamp((2 * Math.abs(px)) / w, 0.05, 8),
        sy = clamp((2 * Math.abs(py)) / h, 0.05, 8);
      if (e.shiftKey) sx = sy = Math.min(sx, sy);
      patch = { scaleX: sx, scaleY: sy };
    }
    replace({
      ...current.current,
      dirty: true,
      document: {
        version: 1,
        layers: current.current.document.layers.map((l) =>
          l.id === d.layer.id ? { ...l, ...patch } : l,
        ),
      },
    }, false);
  }
  function pointerUp(pointer: number, cancel = false) {
    const d = drag.current;
    if (!d || d.pointer !== pointer) return;
    drag.current = null;
    if (cancel) replace(d.before);
    else if (d.moved) {
      setFormDraft(draftKey, current.current);
      setPast((p) => [...p.slice(-49), d.before]);
      setFuture([]);
    }
  }
  const numeric = (
    label: string,
    key: keyof Layer,
    min: number,
    max: number,
    step = 1,
  ) => (
    <Field label={label}>
      <input
        type="number"
        min={min}
        max={max}
        step={step}
        value={selected?.[key] as number}
        onChange={(e) => {
          if (e.target.value !== "" && Number.isFinite(e.target.valueAsNumber))
            patch({ [key]: clamp(e.target.valueAsNumber, min, max) });
        }}
      />
    </Field>
  );
  const keyboard = (e: React.KeyboardEvent) => {
    if (e.key === "Enter" && e.target instanceof HTMLInputElement) {
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (
      busy ||
      (e.target instanceof HTMLElement &&
        e.target.closest("input,textarea,select"))
    )
      return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      e.stopPropagation();
      undo(e.shiftKey);
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
      e.preventDefault();
      e.stopPropagation();
      undo(true);
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "d") {
      e.preventDefault();
      e.stopPropagation();
      duplicate();
    } else if (e.key === "Delete") {
      e.preventDefault();
      e.stopPropagation();
      erase();
    } else if (
      selected &&
      ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)
    ) {
      e.preventDefault();
      e.stopPropagation();
      const step = e.shiftKey ? 10 : 1;
      patch({
        x: clamp(
          selected.x +
            (e.key === "ArrowLeft" ? -step : e.key === "ArrowRight" ? step : 0),
          -1152,
          1440,
        ),
        y: clamp(
          selected.y +
            (e.key === "ArrowUp" ? -step : e.key === "ArrowDown" ? step : 0),
          -1152,
          1440,
        ),
      });
    }
  };
  return (
    <Modal
      title="Create icon"
      wide
      className="icon-composer"
      closeDisabled={busy}
      onClose={onClose}
    >
      {library && (
        <IconLibrary
          onChoose={(path) => {
            setLibrary(false);
            void importImage(path);
          }}
          onClose={() => setLibrary(false)}
        />
      )}
      <div onKeyDown={keyboard}>
        <p className="hint">
          Build with layers. Drag to move, use corner handles to resize, or the
          round handle to rotate. Shift keeps proportions or snaps rotation.
          Close keeps this draft for the session. Save design keeps it after
          restarting.
        </p>
        {error && (
          <p role="alert" className="error">
            {error}
          </p>
        )}
        {notice && <p role="status">{notice}</p>}
        {draft.dirty && (
          <p className="hint" role="status">
            Unsaved design changes
          </p>
        )}
        {renderError && (
          <p role="alert" className="error">
            {renderError}{" "}
            <button
              type="button"
              onClick={() => {
                images.current.clear();
                setPreviewRetry((n) => n + 1);
              }}
            >
              Retry preview
            </button>
          </p>
        )}
        <fieldset disabled={busy} className="composer-controls">
          <div className="row">
            <Field label="Saved design">
              <select
                value={draft.id ?? ""}
                onChange={(e) => void load(e.target.value)}
              >
                <option value="">Unsaved design</option>
                {catalog.map((d) => (
                  <option value={d.id} key={d.id}>
                    {d.name}
                  </option>
                ))}
              </select>
            </Field>
            <Field label="Design name">
              <input
                value={draft.name}
                maxLength={120}
                onChange={(e) => {
                  replace({ ...draft, name: e.target.value, dirty: true });
                  setNotice("");
                }}
              />
            </Field>
            <button type="button" onClick={() => commit(emptyDesign())}>
              New
            </button>
            <button
              type="button"
              onClick={() =>
                commit({
                  ...draft,
                  id: undefined,
                  revision: undefined,
                  creation_id: newId(),
                  name: `${draft.name} copy`.slice(0, 120),
                })
              }
            >
              Duplicate design
            </button>
            <button
              type="button"
              disabled={!draft.id}
              onClick={() => setRemove(true)}
            >
              Remove saved design…
            </button>
          </div>
          {remove && (
            <div className="warning">
              <p>
                Remove this saved design? Artwork already used by actions is
                kept.
              </p>
              <button type="button" onClick={() => void removeDesign()}>
                Remove design
              </button>
              <button type="button" onClick={() => setRemove(false)}>
                Keep design
              </button>
            </div>
          )}
          <div className="composer-tools" aria-label="Add layer">
            <button type="button" onClick={() => add("text")}>
              Text
            </button>
            <button type="button" onClick={() => void importImage()}>
              Image…
            </button>
            <button type="button" onClick={() => setLibrary(true)}>
              Library icon…
            </button>
            <button type="button" onClick={() => add("line")}>
              Line
            </button>
            <button type="button" onClick={() => add("rectangle")}>
              Rectangle
            </button>
            <button
              type="button"
              onClick={() =>
                add("rectangle", { name: "Rounded rectangle", radius: 44 })
              }
            >
              Rounded rectangle
            </button>
            <button
              type="button"
              onClick={() =>
                add("rectangle", {
                  name: "Outline rectangle",
                  radius: 44,
                  fill: "transparent",
                  strokeWidth: 4,
                })
              }
            >
              Outline rectangle
            </button>
            <button
              type="button"
              onClick={() =>
                add("rectangle", {
                  name: "Gradient",
                  gradient: {
                    angle: 90,
                    stops: [
                      { offset: 0, color: "#ffffffcc" },
                      { offset: 0.45, color: "#ffffff0d" },
                      { offset: 0.55, color: "#2828281a" },
                      { offset: 1, color: "#000000b3" },
                    ],
                  },
                })
              }
            >
              Gradient
            </button>
            <button
              type="button"
              onClick={() => add("ellipse", { name: "Circle" })}
            >
              Circle
            </button>
            <button
              type="button"
              onClick={() =>
                add("ellipse", {
                  height: 160,
                  fill: "transparent",
                  strokeWidth: 4,
                })
              }
            >
              Ellipse
            </button>
            <button type="button" onClick={() => add("triangle")}>
              Triangle
            </button>
            <button
              type="button"
              onClick={() =>
                add("triangle", {
                  name: "Outline triangle",
                  fill: "transparent",
                  strokeWidth: 4,
                })
              }
            >
              Outline triangle
            </button>
          </div>
          {pendingImage && (
            <div className="composer-frame">
              <img
                src={pendingImage.source.image}
                alt="Selected animation frame"
              />
              <Field label="Still frame">
                <input
                  type="number"
                  min={1}
                  max={pendingImage.source.frames}
                  value={pendingImage.frame + 1}
                  onChange={(e) => {
                    const n = e.target.valueAsNumber;
                    if (
                      Number.isInteger(n) &&
                      n >= 1 &&
                      n <= pendingImage.source.frames
                    )
                      void frame(n - 1);
                  }}
                />
              </Field>
              <button
                type="button"
                onClick={() => addImage(pendingImage.source)}
              >
                Use this frame
              </button>
              <button type="button" onClick={() => setPendingImage(null)}>
                Cancel image
              </button>
            </div>
          )}
          <div className="composer-workspace">
            <div>
              <canvas
                ref={canvas}
                tabIndex={0}
                aria-label="Icon composition canvas"
                onPointerDown={pointerDown}
                onPointerMove={pointerMove}
                onPointerUp={(event) => pointerUp(event.pointerId)}
                onPointerCancel={(event) => pointerUp(event.pointerId, true)}
                onLostPointerCapture={(event) => pointerUp(event.pointerId)}
              />
              <div className="row">
                <button
                  type="button"
                  disabled={!past.length}
                  onClick={() => undo()}
                >
                  Undo
                </button>
                <button
                  type="button"
                  disabled={!future.length}
                  onClick={() => undo(true)}
                >
                  Redo
                </button>
              </div>
            </div>
            <div className="composer-side">
              <div>
                <h3>Layers</h3>
                <ol className="composer-layers">
                  {[...draft.document.layers].reverse().map((l) => (
                    <li key={l.id}>
                      <button
                        type="button"
                        aria-pressed={l.id === draft.selected}
                        onClick={() => replace({ ...draft, selected: l.id })}
                      >
                        {l.name || l.kind}
                        {!l.visible ? " · hidden" : ""}
                      </button>
                    </li>
                  ))}
                </ol>
                <div className="row">
                  <button
                    type="button"
                    disabled={!selected}
                    onClick={duplicate}
                  >
                    Duplicate layer
                  </button>
                  <button
                    type="button"
                    disabled={!selected}
                    onClick={() => reorder(1)}
                  >
                    Forward
                  </button>
                  <button
                    type="button"
                    disabled={!selected}
                    onClick={() => reorder(-1)}
                  >
                    Backward
                  </button>
                  <button type="button" disabled={!selected} onClick={erase}>
                    Delete layer
                  </button>
                </div>
              </div>
              {selected && (
                <section
                  className="composer-inspector"
                  aria-label="Layer settings"
                >
                  <Field label="Layer name">
                    <input
                      value={selected.name}
                      maxLength={120}
                      onChange={(e) => patch({ name: e.target.value })}
                    />
                  </Field>
                  <Check
                    label="Visible"
                    checked={selected.visible}
                    onChange={(visible) => patch({ visible })}
                  />
                  {selected.kind === "text" && (
                    <>
                      <Field label="Text">
                        <textarea
                          value={selected.text}
                          maxLength={2048}
                          onChange={(e) => patch({ text: e.target.value })}
                        />
                      </Field>
                      <Field label="Font family">
                        <input
                          list="composer-fonts"
                          value={selected.fontFamily}
                          maxLength={256}
                          onChange={(e) =>
                            patch({ fontFamily: e.target.value })
                          }
                        />
                        <datalist id="composer-fonts">
                          {fonts.map((f) => (
                            <option key={f} value={f} />
                          ))}
                        </datalist>
                      </Field>
                      {numeric("Font size", "fontSize", 1, 192)}
                      <Check
                        label="Bold"
                        checked={selected.bold}
                        onChange={(bold) => patch({ bold })}
                      />
                      <Check
                        label="Italic"
                        checked={selected.italic}
                        onChange={(italic) => patch({ italic })}
                      />
                      <Check
                        label="Underline"
                        checked={selected.underline}
                        onChange={(underline) => patch({ underline })}
                      />
                    </>
                  )}
                  {selected.kind !== "image" && (
                    <>
                      <Check
                        label="Gradient fill"
                        checked={!!selected.gradient}
                        onChange={(enabled) =>
                          patch({
                            gradient: enabled
                              ? {
                                  angle: 90,
                                  stops: [
                                    { offset: 0, color: selected.fill },
                                    { offset: 1, color: "#000000" },
                                  ],
                                }
                              : null,
                          })
                        }
                      />
                      {!selected.gradient && (
                        <Field label="Fill">
                          <input
                            value={selected.fill}
                            onChange={(e) => patch({ fill: e.target.value })}
                          />
                          <input
                            type="color"
                            aria-label="Choose fill color"
                            value={
                              selected.fill.startsWith("#")
                                ? selected.fill.slice(0, 7)
                                : "#000000"
                            }
                            onChange={(e) => patch({ fill: e.target.value })}
                          />
                        </Field>
                      )}
                      <Field label="Stroke">
                        <input
                          value={selected.stroke}
                          onChange={(e) => patch({ stroke: e.target.value })}
                        />
                        <input
                          type="color"
                          aria-label="Choose stroke color"
                          value={
                            selected.stroke.startsWith("#")
                              ? selected.stroke.slice(0, 7)
                              : "#000000"
                          }
                          onChange={(e) => patch({ stroke: e.target.value })}
                        />
                      </Field>
                      {numeric("Stroke width", "strokeWidth", 0, 64)}
                      {selected.kind === "rectangle" &&
                        numeric("Corner radius", "radius", 0, 576)}
                    </>
                  )}
                  {numeric("X", "x", -1152, 1440)}
                  {numeric("Y", "y", -1152, 1440)}
                  {selected.kind !== "text" && (
                    <>
                      {numeric("Width", "width", 1, 1152)}
                      {numeric("Height", "height", 1, 1152)}
                    </>
                  )}
                  {numeric("Horizontal scale", "scaleX", 0.05, 8, 0.05)}
                  {numeric("Vertical scale", "scaleY", 0.05, 8, 0.05)}
                  {numeric("Rotation", "angle", -3600, 3600)}
                  {numeric("Opacity", "opacity", 0, 1, 0.05)}
                  <Check
                    label="Flip horizontally"
                    checked={selected.flipX}
                    onChange={(flipX) => patch({ flipX })}
                  />
                  <Check
                    label="Flip vertically"
                    checked={selected.flipY}
                    onChange={(flipY) => patch({ flipY })}
                  />
                  {selected.gradient && (
                    <div className="composer-gradient">
                      <Field label="Gradient angle">
                        <input
                          type="number"
                          value={selected.gradient.angle}
                          onChange={(e) => {
                            if (Number.isFinite(e.target.valueAsNumber))
                              patch({
                                gradient: {
                                  ...selected.gradient!,
                                  angle: clamp(
                                    e.target.valueAsNumber,
                                    -3600,
                                    3600,
                                  ),
                                },
                              });
                          }}
                        />
                      </Field>
                      {selected.gradient!.stops.map((stop, index) => (
                        <div className="row" key={index}>
                          <Field label={`Stop ${index + 1} position`}>
                            <input
                              type="number"
                              min={0}
                              max={1}
                              step={0.05}
                              value={stop.offset}
                              onChange={(e) => {
                                if (Number.isFinite(e.target.valueAsNumber))
                                  patch({
                                    gradient: {
                                      ...selected.gradient!,
                                      stops: selected.gradient!.stops.map(
                                        (s, i) =>
                                          i === index
                                            ? {
                                                ...s,
                                                offset: clamp(
                                                  e.target.valueAsNumber,
                                                  0,
                                                  1,
                                                ),
                                              }
                                            : s,
                                      ),
                                    },
                                  });
                              }}
                            />
                          </Field>
                          <Field label={`Stop ${index + 1} color`}>
                            <input
                              value={stop.color}
                              onChange={(e) =>
                                patch({
                                  gradient: {
                                    ...selected.gradient!,
                                    stops: selected.gradient!.stops.map(
                                      (s, i) =>
                                        i === index
                                          ? { ...s, color: e.target.value }
                                          : s,
                                    ),
                                  },
                                })
                              }
                            />
                          </Field>
                          <button
                            type="button"
                            disabled={selected.gradient!.stops.length <= 2}
                            onClick={() =>
                              patch({
                                gradient: {
                                  ...selected.gradient!,
                                  stops: selected.gradient!.stops.filter(
                                    (_, i) => i !== index,
                                  ),
                                },
                              })
                            }
                          >
                            Remove stop {index + 1}
                          </button>
                        </div>
                      ))}
                      <button
                        type="button"
                        disabled={selected.gradient!.stops.length >= 16}
                        onClick={() =>
                          patch({
                            gradient: {
                              ...selected.gradient!,
                              stops: [
                                ...selected.gradient!.stops,
                                { offset: 0.5, color: "#ffffff" },
                              ],
                            },
                          })
                        }
                      >
                        Add gradient stop
                      </button>
                    </div>
                  )}
                  <div className="row composer-align">
                    {["Left", "Center", "Right", "Top", "Middle", "Bottom"].map(
                      (label) => (
                        <button
                          type="button"
                          key={label}
                          onClick={() => {
                            const [w, h] = bounds(
                              selected,
                              canvas.current!.getContext("2d")!,
                            );
                            patch(
                              label === "Left"
                                ? { x: clamp(w / 2, -1152, 1440) }
                                : label === "Right"
                                  ? { x: clamp(SIZE - w / 2, -1152, 1440) }
                                  : label === "Center"
                                    ? { x: SIZE / 2 }
                                    : label === "Top"
                                      ? { y: clamp(h / 2, -1152, 1440) }
                                      : label === "Bottom"
                                        ? { y: clamp(SIZE - h / 2, -1152, 1440) }
                                        : { y: SIZE / 2 },
                            );
                          }}
                        >
                          {label}
                        </button>
                      ),
                    )}
                  </div>
                </section>
              )}
            </div>
          </div>

          <div className="modal-actions">
            <button
              type="button"
              disabled={!ready}
              onClick={() => void exportPng()}
            >
              Export PNG…
            </button>
            <button
              type="button"
              disabled={!ready}
              onClick={() => void save(false)}
            >
              Save design
            </button>
            {onChoose && (
              <button
                type="button"
                className="primary"
                disabled={!ready}
                onClick={() => void save(true)}
              >
                Use icon
              </button>
            )}
            {onChoose && (
              <button type="button" onClick={() => {
                setFormDraft(draftKey, undefined);
                onClose();
              }}>Discard draft</button>
            )}
            <button type="button" onClick={onClose}>
              Close
            </button>
          </div>
          {onChoose && (
            <p className="hint">
              Use icon adds artwork to the action draft. Save the action to
              apply it.
            </p>
          )}
        </fieldset>
      </div>
    </Modal>
  );
}

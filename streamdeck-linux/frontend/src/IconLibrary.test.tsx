// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { importFormDrafts } from "./transient";
import { IconLibrary } from "./IconLibrary";
const pack = { id: "test.icons", name: "Test pack", author: "Author", version: "1", revision: "revision-1", pinned: false, can_hide: true, hidden: false, warnings: [], icons: [
  { path: "one.svg", name: "First icon", tags: ["accessibility"] }, { path: "two.png", name: "Second icon", tags: ["other"] },
] };
beforeEach(() => {
  importFormDrafts({});
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute("open", ""); };
  HTMLDialogElement.prototype.close = function () { this.removeAttribute("open"); };
});
afterEach(() => { cleanup(); vi.useRealTimers(); vi.unstubAllGlobals(); delete window.deckforge; });
it("searches tags and resolves the selected pack asset without saving an action", async () => {
  const call = vi.fn(async (method: string, payload: any) => {
    if (method === "icon_packs" && payload.operation === "list") return { packs: [pack], errors: [] };
    if (payload.operation === "thumbnail") return "data:image/png;base64,cG5n";
    if (payload.operation === "asset") return "/managed/icons/one.svg";
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  const choose = vi.fn(), close = vi.fn(); render(<IconLibrary onChoose={choose} onClose={close} />);
  const user = userEvent.setup(); await screen.findByRole("button", { name: "First icon" });
  await user.type(screen.getByLabelText("Search icons"), "accessibility");
  expect(screen.queryByRole("button", { name: "Second icon" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "First icon" }));
  expect(call).toHaveBeenCalledWith("icon_packs", { operation: "asset", id: "test.icons", revision: "revision-1", path: "one.svg" });
  expect(choose).toHaveBeenCalledWith("/managed/icons/one.svg"); expect(close).toHaveBeenCalledOnce();
  expect(call.mock.calls.some(([method]) => method === "command")).toBe(false);
});
it("cancelled file selection does not install; a selected pack refreshes its catalog", async () => {
  let path: string | null = null, installed = false;
  const call = vi.fn(async (method: string, payload: any) => {
    if (method === "pick_file") return path;
    if (payload.operation === "list") return { packs: installed ? [pack] : [], errors: [] };
    if (payload.operation === "import") { installed = true; return { status: "installed", pack }; }
    if (payload.operation === "thumbnail") return "data:image/png;base64,cG5n";
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  const submit = vi.fn((event) => event.preventDefault());
  render(<form onSubmit={submit}><IconLibrary onChoose={vi.fn()} onClose={vi.fn()} /></form>); const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Import pack…" }));
  expect(call.mock.calls.some(([,p]) => p.operation === "import")).toBe(false);
  path = "/owned.streamDeckIconPack";
  await user.click(screen.getByRole("button", { name: "Import pack…" }));
  await waitFor(() => expect(screen.getByRole("status").textContent).toBe("Imported Test pack"));
  expect((screen.getByLabelText("Icon pack") as HTMLSelectElement).value).toBe(pack.id);
  await user.type(screen.getByLabelText("Search icons"), "accessibility{Enter}");
  await user.click(screen.getByRole("button", { name: "Cancel" }));
  expect(submit).not.toHaveBeenCalled();
});


it("reviews a duplicate import and keeps cancellation separate from replacement", async () => {
  const review = { id: pack.id, source: "/new.streamDeckIconPack", expected_revision: pack.revision,
    candidate_digest: "digest", current: { name: pack.name, version: "1", icons: 2 },
    replacement: { name: pack.name, version: "2", icons: 2 } };
  const call = vi.fn(async (method: string, p: any) => {
    if (method === "pick_file") return review.source;
    if (p.operation === "list") return { packs: [pack], errors: [] };
    if (p.operation === "import") return { status: "review", review };
    if (p.operation === "thumbnail") return "data:image/png;base64,cG5n";
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  render(<IconLibrary onClose={vi.fn()} />); const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Import pack…" }));
  await screen.findByText("Replace Test pack");
  expect(call.mock.calls.some(([,p]) => p.operation === "apply")).toBe(false);
  await user.click(screen.getByRole("button", { name: "Cancel change" }));
  expect(call.mock.calls.some(([,p]) => p.operation === "apply")).toBe(false);
  await user.click(screen.getByRole("button", { name: "Import pack…" }));
  await user.click(await screen.findByRole("button", { name: "Apply replacement" }));
  expect(call).toHaveBeenCalledWith("icon_packs", { operation: "apply", review });
});

it("resolves desktop reviews by identity and closes them without submitting the parent form", async () => {
  const pending = { id: "pending-1", applying: false, review: { id: pack.id, source: "/new", expected_revision: pack.revision,
    candidate_digest: "digest", current: { name: pack.name, version: "1", icons: 2 }, replacement: { name: pack.name, version: "2", icons: 2 } } };
  const call = vi.fn(async (_method: string, p: any) => {
    if (p.operation === "list") return { packs: [pack], errors: [] };
    if (p.operation === "resolve_open" && p.apply) throw Error("Source changed");
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  const close = vi.fn(), submit = vi.fn((e) => e.preventDefault());
  render(<form onSubmit={submit}><IconLibrary pending={pending} onClose={close} /></form>);
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Apply replacement" }));
  await screen.findByRole("alert"); expect(close).not.toHaveBeenCalled();
  expect(call).toHaveBeenCalledWith("icon_packs", { operation: "resolve_open", id: pending.id, apply: true });
  await user.click(screen.getByRole("button", { name: "Close Icon library" }));
  expect(call).toHaveBeenCalledWith("icon_packs", { operation: "resolve_open", id: pending.id, apply: false });
  expect(close).toHaveBeenCalledOnce(); expect(submit).not.toHaveBeenCalled();
});

it("hidden packs stay searchable and pinned packs cannot be removed", async () => {
  let current = { ...pack, pinned: true, hidden: true };
  const call = vi.fn(async (_method: string, p: any) => {
    if (p.operation === "list") return { packs: [current], errors: [], archives: [] };
    if (p.operation === "thumbnail") return "data:image/png;base64,cG5n";
    if (p.operation === "hide") { current = { ...current, hidden: p.hidden }; return null; }
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  render(<IconLibrary onChoose={vi.fn()} onClose={vi.fn()} />); const user = userEvent.setup();
  await screen.findByText(/Packs are hidden/);
  expect(screen.queryByRole("button", { name: "First icon" })).toBeNull();
  await user.type(screen.getByLabelText("Search icons"), "accessibility");
  expect(screen.getByRole("button", { name: "First icon" })).toBeTruthy();
  await user.selectOptions(screen.getByLabelText("Icon pack"), pack.id);
  expect((screen.getByRole("button", { name: "Remove pack…" }) as HTMLButtonElement).disabled).toBe(true);
  await user.click(screen.getByRole("button", { name: "Show pack" }));
  expect(call).toHaveBeenCalledWith("icon_packs", { operation: "hide", id: pack.id, revision: pack.revision, expected_hidden: true, hidden: false });
  await user.clear(screen.getByLabelText("Search icons"));
  expect(screen.getByRole("button", { name: "First icon" })).toBeTruthy();
});
it("reviews replacement and removal before applying and exposes archived restoration", async () => {
  let current: typeof pack | null = { ...pack }; let archives: any[] = [];
  const replacement = { id: pack.id, source: "/update.streamDeckIconPack", expected_revision: pack.revision, candidate_digest: "digest", current: { name: pack.name, version: "1", icons: 2 }, replacement: { name: pack.name, version: "2", icons: 2 } };
  const restore = { ...replacement, expected_revision: null, current: null };
  const call = vi.fn(async (method: string, p: any) => {
    if (method === "pick_file") return replacement.source;
    if (p.operation === "list") return { packs: current ? [current] : [], errors: [], archives };
    if (p.operation === "thumbnail") return "data:image/png;base64,cG5n";
    if (p.operation === "review") return replacement;
    if (p.operation === "review_restore") return restore;
    if (p.operation === "apply") { current = { ...pack, version: "2", revision: "revision-2" }; return current; }
    if (p.operation === "remove") { current = null; archives = [{ token: "removed", id: pack.id, name: pack.name, version: "2", icons: 2, kind: "remove", created: 0 }]; return null; }
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  const choose = vi.fn(); render(<IconLibrary onChoose={choose} onClose={vi.fn()} />); const user = userEvent.setup();
  await screen.findByRole("button", { name: "First icon" }); await user.selectOptions(screen.getByLabelText("Icon pack"), pack.id);
  await user.click(screen.getByRole("button", { name: "Update pack…" })); await screen.findByRole("button", { name: "Apply replacement" });
  expect(call.mock.calls.some(([,p]) => p.operation === "apply")).toBe(false);
  await user.click(screen.getByRole("button", { name: "Cancel change" }));
  await user.click(screen.getByRole("button", { name: "Update pack…" })); await user.click(await screen.findByRole("button", { name: "Apply replacement" }));
  expect(call).toHaveBeenCalledWith("icon_packs", { operation: "apply", review: replacement });
  await user.click(await screen.findByRole("button", { name: "Remove pack…" }));
  expect(call.mock.calls.some(([,p]) => p.operation === "remove")).toBe(false);
  await user.click(screen.getByRole("button", { name: "Remove pack" }));
  expect(call).toHaveBeenCalledWith("icon_packs", { operation: "remove", id: pack.id, revision: "revision-2" });
  await user.click(await screen.findByText("Archived versions (1)"));
  await user.click(screen.getByRole("button", { name: "Restore Test pack 2" }));
  await user.click(await screen.findByRole("button", { name: "Apply replacement" }));
  expect(call).toHaveBeenCalledWith("icon_packs", { operation: "apply", review: restore });
  expect(choose).not.toHaveBeenCalled();
});


it("refreshes external revisions without changing search or approving a stale review", async () => {
  let current = { ...pack }, listener: ((s: any) => void) | undefined;
  const review = { id: pack.id, source: "/replacement", expected_revision: pack.revision, candidate_digest: "digest", current: { name: pack.name, version: "1", icons: 2 }, replacement: { name: pack.name, version: "2", icons: 2 } };
  const call = vi.fn(async (method: string, p: any) => {
    if (method === "pick_file") return review.source;
    if (p.operation === "list") return { packs: [current], errors: [], archives: [] };
    if (p.operation === "thumbnail") return "data:image/png;base64,cG5n";
    if (p.operation === "review") return review;
  });
  window.deckforge = { request: call as any, onSnapshot: (cb) => { listener = cb; cb({ icon_library: { revision: 0, error: null } } as any); return () => { listener = undefined; }; } };
  render(<IconLibrary onChoose={vi.fn()} onClose={vi.fn()} />); const user = userEvent.setup();
  await screen.findByRole("button", { name: "First icon" }); await user.type(screen.getByLabelText("Search icons"), "accessibility");
  await user.selectOptions(screen.getByLabelText("Icon pack"), pack.id); await user.click(screen.getByRole("button", { name: "Update pack…" }));
  await screen.findByRole("button", { name: "Apply replacement" });
  current = { ...pack, revision: "externally-changed", version: "1.1" };
  await act(async () => listener?.({ icon_library: { revision: 1, error: null } }));
  await screen.findByText(/This pack changed while you reviewed it/);
  expect((screen.getByRole("button", { name: "Apply replacement" }) as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText(/1 \(2 icons\) → 2/)).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Cancel change" }));
  expect((screen.getByLabelText("Search icons") as HTMLInputElement).value).toBe("accessibility");
  expect((screen.getByLabelText("Icon pack") as HTMLSelectElement).value).toBe(pack.id);
  expect(call.mock.calls.some(([,p]) => p.operation === "apply")).toBe(false);
});

it("plays a finite keyboard preview and restores the still image on blur", async () => {
  vi.useFakeTimers();
  const still = "data:image/png;base64,c3RpbGw=", red = "data:image/png;base64,cmVk", blue = "data:image/png;base64,Ymx1ZQ==";
  const animated = { ...pack, icons: [{ path: "motion.gif", name: "Motion", tags: [] }] };
  const call = vi.fn(async (_method: string, p: any) => {
    if (p.operation === "list") return { packs: [animated], errors: [] };
    if (p.operation === "thumbnail") return still;
    if (p.operation === "animation_preview") return { cycles: 1, frames: [{ image: red, delay_ms: 40 }, { image: blue, delay_ms: 80 }] };
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  await act(async () => { render(<IconLibrary onClose={vi.fn()} />); });
  const tile = screen.getByRole("img", { name: "Motion" });
  expect(tile.querySelector("img")?.getAttribute("src")).toBe(still);
  await act(async () => { fireEvent.focus(tile); });
  expect(tile.querySelector("img")?.getAttribute("src")).toBe(red);
  await act(async () => { vi.advanceTimersByTime(40); });
  expect(tile.querySelector("img")?.getAttribute("src")).toBe(blue);
  await act(async () => { vi.advanceTimersByTime(1000); });
  expect(tile.querySelector("img")?.getAttribute("src")).toBe(blue);
  await act(async () => { fireEvent.blur(tile); });
  expect(tile.querySelector("img")?.getAttribute("src")).toBe(still);
  expect(call.mock.calls.some(([method]) => method === "command")).toBe(false);
});

it("ignores a late preview after hover moves away and honors reduced motion", async () => {
  let reduced = false, changed = () => {};
  vi.stubGlobal("matchMedia", () => ({ get matches() { return reduced; }, addEventListener: (_: string, listener: () => void) => { changed = listener; }, removeEventListener: vi.fn() }));
  let finish: (value: any) => void = () => {};
  const still = "data:image/png;base64,c3RpbGw=", animation = { cycles: null, frames: [{ image: "data:image/png;base64,cmVk", delay_ms: 40 }, { image: "data:image/png;base64,Ymx1ZQ==", delay_ms: 80 }] };
  const call = vi.fn(async (_method: string, p: any) => {
    if (p.operation === "list") return { packs: [{ ...pack, icons: [{ path: "motion.webp", name: "Motion", tags: [] }] }], errors: [] };
    if (p.operation === "thumbnail") return still;
    if (p.operation === "animation_preview") return new Promise((resolve) => { finish = resolve; });
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  await act(async () => { render(<IconLibrary onClose={vi.fn()} />); });
  const tile = screen.getByRole("img", { name: "Motion" });
  await act(async () => { fireEvent.mouseEnter(tile); });
  await act(async () => { fireEvent.mouseLeave(tile); finish(animation); });
  expect(tile.querySelector("img")?.getAttribute("src")).toBe(still);
  reduced = true; await act(async () => { changed(); fireEvent.mouseEnter(tile); });
  expect(call.mock.calls.filter(([,p]) => p.operation === "animation_preview")).toHaveLength(1);
  reduced = false; await act(async () => { changed(); });
  await act(async () => { finish(animation); });
  expect(tile.querySelector("img")?.getAttribute("src")).toBe(animation.frames[0].image);
  reduced = true; await act(async () => { changed(); });
  expect(tile.querySelector("img")?.getAttribute("src")).toBe(still);
});

it("lets keyboard focus preview a new result after filtering away the hovered icon", async () => {
  const still = "data:image/png;base64,c3RpbGw=", frame = "data:image/png;base64,cmVk";
  const call = vi.fn(async (_method: string, p: any) => {
    if (p.operation === "list") return { packs: [{ ...pack, icons: [{ path: "one.gif", name: "One", tags: [] }, { path: "two.gif", name: "Two", tags: [] }] }], errors: [] };
    if (p.operation === "thumbnail") return still;
    if (p.operation === "animation_preview") return { cycles: null, frames: [{ image: frame, delay_ms: 40 }] };
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  await act(async () => { render(<IconLibrary onClose={vi.fn()} />); });
  await act(async () => { fireEvent.mouseEnter(screen.getByRole("img", { name: "One" })); });
  await act(async () => { fireEvent.change(screen.getByLabelText("Search icons"), { target: { value: "Two" } }); });
  expect(screen.queryByRole("img", { name: "One" })).toBeNull();
  const two = screen.getByRole("img", { name: "Two" });
  await act(async () => { fireEvent.focus(two); });
  expect(two.querySelector("img")?.getAttribute("src")).toBe(frame);
  expect(call).toHaveBeenCalledWith("icon_packs", { operation: "animation_preview", id: pack.id, revision: pack.revision, path: "two.gif" });
});

it("changes only the preview backdrop and retains it when the library reopens", async () => {
  const call=vi.fn(async (method:string,p:any) => {
    if(method === "icon_packs" && p.operation === "list") return {packs:[pack],errors:[]};
    if(p.operation === "thumbnail") return "data:image/png;base64,cG5n";
    if(p.operation === "asset") return "/original/one.svg";
  });
  window.deckforge={request:call as any,onSnapshot:()=>()=>{}};
  const choose=vi.fn(),user=userEvent.setup();
  const first=render(<IconLibrary onClose={vi.fn()} />);
  await screen.findByRole("img",{name:"First icon"});
  expect(document.querySelector(".pack-icon-grid")?.getAttribute("data-preview-background")).toBe("neutral");
  await user.selectOptions(screen.getByLabelText("Preview background"),"light");
  expect(document.querySelector(".pack-icon-grid")?.getAttribute("data-preview-background")).toBe("light");
  first.unmount();render(<IconLibrary onChoose={choose} onClose={vi.fn()} />);
  await screen.findByRole("button",{name:"First icon"});
  expect((screen.getByLabelText("Preview background") as HTMLSelectElement).value).toBe("light");
  await user.selectOptions(screen.getByLabelText("Preview background"),"dark");
  await user.click(screen.getByRole("button",{name:"First icon"}));
  expect(choose).toHaveBeenCalledWith("/original/one.svg");
  expect(call.mock.calls.some(([method,p])=>method === "command" || ["apply","import"].includes(p?.operation))).toBe(false);
});

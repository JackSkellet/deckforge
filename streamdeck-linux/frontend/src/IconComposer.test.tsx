// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { IconComposer } from "./IconComposer";
import { getFormDraft, importFormDrafts } from "./transient";
vi.mock("./composition", async (original) => ({
  ...(await original<object>()),
  renderComposition: vi.fn(),
}));
beforeEach(() => {
  importFormDrafts({});
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute("open", "");
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute("open");
  };
  vi.spyOn(HTMLCanvasElement.prototype, "toDataURL").mockReturnValue(
    "data:image/png;base64,fixture",
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  delete window.deckforge;
});
function setup(save?: (p: any) => Promise<any>) {
  const call = vi.fn(async (method: string, p: any) => {
    if (method === "fonts") return ["Arial"];
    if (method === "pick_file") return "/fixture/icon.png";
    if (p?.operation === "list") return { designs: [], errors: [] };
    if (p?.operation === "save")
      return save
        ? save(p)
        : {
            id: "saved",
            revision: "revision",
            name: p.name,
            document: p.document,
            image_path: "/owned/icon.png",
          };
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  return call;
}
it("keeps editing and Enter local, and applies only after the design save succeeds", async () => {
  let finish: (value: any) => void = () => {};
  const call = setup(
      () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    ),
    choose = vi.fn(),
    close = vi.fn(),
    submit = vi.fn((e) => e.preventDefault());
  const user = userEvent.setup();
  render(
    <form onSubmit={submit}>
      <IconComposer
        draftKey="composer-test"
        onChoose={choose}
        onClose={close}
      />
    </form>,
  );
  await user.click(screen.getByRole("button", { name: "Rectangle" }));
  fireEvent.keyDown(screen.getByLabelText("Design name"), { key: "Enter" });
  expect(submit).not.toHaveBeenCalled();
  await waitFor(() =>
    expect(
      (screen.getByRole("button", { name: "Use icon" }) as HTMLButtonElement)
        .disabled,
    ).toBe(false),
  );
  await user.click(screen.getByRole("button", { name: "Use icon" }));
  expect(choose).not.toHaveBeenCalled();
  const payload = call.mock.calls.find(([, p]) => p?.operation === "save")![1];
  expect(payload.document.layers).toHaveLength(1);
  expect(payload.creation_id).toBeTruthy();
  await act(async () =>
    finish({ id: "saved", revision: "new", image_path: "/owned/icon.png" }),
  );
  expect(choose).toHaveBeenCalledExactlyOnceWith("/owned/icon.png");
  expect(close).toHaveBeenCalledOnce();
  expect(getFormDraft("composer-test")).toBeUndefined();
  expect(call.mock.calls.some(([method]) => method === "command")).toBe(false);
});
it("retains the creation identity if a window closes before a save reply", async () => {
  let finish: (value: any) => void = () => {};
  const call = setup(
    () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
  );
  const choose = vi.fn();
  const user = userEvent.setup();
  const view = render(
    <IconComposer
      draftKey="composer-test"
      onChoose={choose}
      onClose={vi.fn()}
    />,
  );
  await user.click(screen.getByRole("button", { name: "Rectangle" }));
  await waitFor(() =>
    expect(
      (screen.getByRole("button", { name: "Use icon" }) as HTMLButtonElement)
        .disabled,
    ).toBe(false),
  );
  await user.click(screen.getByRole("button", { name: "Use icon" }));
  const id = getFormDraft("composer-test").creation_id;
  view.unmount();
  await act(async () =>
    finish({ id, revision: "new", image_path: "/owned/icon.png" }),
  );
  expect(choose).not.toHaveBeenCalled();
  render(<IconComposer draftKey="composer-test" onClose={vi.fn()} />);
  await waitFor(() =>
    expect(
      (screen.getByRole("button", { name: "Save design" }) as HTMLButtonElement)
        .disabled,
    ).toBe(false),
  );
  await user.click(screen.getByRole("button", { name: "Save design" }));
  const calls = call.mock.calls.filter(([, p]) => p?.operation === "save");
  expect(calls[1][1].creation_id).toBe(id);
});
it("exports the current composition through the PNG chooser without applying it to an action", async () => {
  const call = setup(),
    choose = vi.fn();
  const user = userEvent.setup();
  render(
    <IconComposer
      draftKey="composer-test"
      onChoose={choose}
      onClose={vi.fn()}
    />,
  );
  await user.click(screen.getByRole("button", { name: "Triangle" }));
  await waitFor(() =>
    expect(
      (screen.getByRole("button", { name: "Export PNG…" }) as HTMLButtonElement)
        .disabled,
    ).toBe(false),
  );
  await user.click(screen.getByRole("button", { name: "Export PNG…" }));
  expect(call).toHaveBeenCalledWith("pick_file", { kind: "export_icon" });
  expect(call).toHaveBeenCalledWith(
    "icon_composer",
    expect.objectContaining({
      operation: "export",
      path: "/fixture/icon.png",
      document: expect.objectContaining({ layers: expect.any(Array) }),
    }),
  );
  expect(choose).not.toHaveBeenCalled();
});

it("validates the UTF-8 design name before saving and clears explicitly discarded drafts", async () => {
  const call = setup();
  const close = vi.fn();
  render(<IconComposer draftKey="icon-composer:test:slot:0" onChoose={vi.fn()} onClose={close} />);
  await waitFor(() => expect(screen.getByRole("button", { name: "Use icon" }).matches(":disabled")).toBe(false));
  fireEvent.change(screen.getByLabelText("Design name"), { target: { value: "é".repeat(61) } });
  fireEvent.click(screen.getByRole("button", { name: "Use icon" }));
  expect((await screen.findByRole("alert")).textContent).toContain("UTF-8 bytes");
  expect(call.mock.calls.some(([, p]) => p?.operation === "save")).toBe(false);
  fireEvent.click(screen.getByRole("button", { name: "Discard draft" }));
  expect(getFormDraft("icon-composer:test:slot:0")).toBeUndefined();
  expect(close).toHaveBeenCalledOnce();
});

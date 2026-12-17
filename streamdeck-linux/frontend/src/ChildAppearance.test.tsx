// @vitest-environment jsdom
import { useState } from "react";
import { setTextDraft, hasTextDrafts, importTextDrafts } from "./transient";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import {
  ChildAppearance,
  findChild,
  type ChildAppearanceEdit,
} from "./ChildAppearance";
import { editAppearance, reconcileDraft, WHEEL, type Slot } from "./model";
const slot = {
  context: "child",
  uuid: "sample",
  name: "Child",
  controller: "Keypad",
  index: 0,
  state: 0,
  state_count: 2,
  title: "Original",
  settings: { keep: 42 },
  raw: { Future: 7 },
  appearance: {
    title: "Original",
    title_parameters: { fontSize: 11 },
    title_custom: false,
    image_custom: false,
  },
  multi_children: [],
  stack_children: [],
  trigger_children: [],
} as unknown as Slot;
let request: ReturnType<typeof vi.fn>;
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute("open", "");
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute("open");
  };
  request = vi.fn(async (method: string) =>
    method === "fonts" ? ["DejaVu Sans"] : undefined,
  );
  window.deckforge = { request, onSnapshot: () => () => {} };
});
afterEach(() => {
  cleanup();
  importTextDrafts({});
  delete window.deckforge;
});
const edit = (dirty = false): ChildAppearanceEdit => ({
  id: "op",
  context: slot.context,
  root: "wheel",
  device: "test",
  draft: dirty
    ? editAppearance(
        reconcileDraft(undefined, slot),
        slot,
        0,
        { title: "Custom", title_parameters: { fontSize: 23 } },
        slot.appearance!,
      )
    : reconcileDraft(undefined, slot),
});
it("saves only the selected child appearance with state and device guards", async () => {
  const saved = vi.fn(async () => {}),
    close = vi.fn();
  render(
    <ChildAppearance
      edit={edit(true)}
      slot={slot}
      readOnly={false}
      userTitleEnabled
      onDraft={vi.fn()}
      onSaved={saved}
      onClose={close}
    />,
  );
  fireEvent.click(screen.getByText("Save appearance"));
  await waitFor(() => expect(saved).toHaveBeenCalled());
  expect(request).toHaveBeenCalledWith(
    "command",
    expect.objectContaining({
      command: "appearance",
      context: "child",
      device: "test",
      state: 0,
      expected_state: 0,
      title: "Custom",
      title_parameters: expect.objectContaining({ fontSize: 23 }),
    }),
  );
  expect(request.mock.calls.filter(([m]) => m === "command")).toHaveLength(1);
});
it("blocks changed states and missing children; failed saves retain the draft", async () => {
  const props = {
    edit: edit(true),
    readOnly: false,
    userTitleEnabled: true,
    onDraft: vi.fn(),
    onSaved: vi.fn(async () => {}),
    onClose: vi.fn(),
  };
  const view = render(
    <ChildAppearance {...props} slot={{ ...slot, state: 1 }} />,
  );
  expect(
    (screen.getByText("Save appearance") as HTMLButtonElement).disabled,
  ).toBe(true);
  view.rerender(<ChildAppearance {...props} />);
  expect(screen.getByRole("status").textContent).toContain("no longer visible");
  expect(screen.queryByText("Save appearance")).toBeNull();
  request.mockRejectedValue(new Error("State changed before commit"));
  view.rerender(<ChildAppearance {...props} slot={slot} />);
  fireEvent.click(screen.getByText("Save appearance"));
  await waitFor(() =>
    expect(screen.getByRole("alert").textContent).toContain(
      "State changed before commit",
    ),
  );
  expect(props.onSaved).not.toHaveBeenCalled();
  expect(props.onDraft).not.toHaveBeenCalled();
});
it("reverts locally, cancels without writes and finds nested runtime children", () => {
  const close = vi.fn();
  function Harness() {
    const [value, setValue] = useState(edit(true));
    return (
      <ChildAppearance
        edit={value}
        slot={slot}
        readOnly={false}
        userTitleEnabled
        onDraft={(fn) =>
          setValue((previous) => ({ ...previous, draft: fn(previous.draft) }))
        }
        onSaved={async () => {}}
        onClose={close}
      />
    );
  }
  render(<Harness />);
  fireEvent.click(screen.getByText("Revert"));
  expect((screen.getByLabelText("Title") as HTMLTextAreaElement).value).toBe(
    "Original",
  );
  expect(
    (screen.getByText("Save appearance") as HTMLButtonElement).disabled,
  ).toBe(true);
  setTextDraft("child/appearance/0:number:Font size", {
    text: "",
    source: "11",
  });
  fireEvent.click(screen.getByText("Cancel"));
  expect(close).toHaveBeenCalled();
  expect(hasTextDrafts("child/appearance")).toBe(false);
  expect(request).not.toHaveBeenCalledWith("command", expect.anything());
  expect(
    findChild(
      { ...slot, context: "wheel", uuid: WHEEL, multi_children: [[slot]] },
      "child",
    ),
  ).toBe(slot);
});

it("does not save an incomplete field retained on another appearance state", async () => {
  setTextDraft("child/appearance/1:number:Font size", {
    text: "",
    source: "11",
  });
  const saved = vi.fn(async () => {});
  render(
    <ChildAppearance
      edit={edit(true)}
      slot={slot}
      readOnly={false}
      userTitleEnabled
      onDraft={vi.fn()}
      onSaved={saved}
      onClose={vi.fn()}
    />,
  );
  fireEvent.click(screen.getByText("Save appearance"));
  expect(screen.getByRole("alert").textContent).toContain("Complete or revert");
  expect(saved).not.toHaveBeenCalled();
  expect(request).not.toHaveBeenCalledWith("command", expect.anything());
});

it("refreshes a partial child appearance save and retries only the failed state", async () => {
  const saved = vi.fn(async (_complete?: boolean) => {});
  let rejectSecond = true;
  request.mockImplementation(async (method, payload) => {
    if (method === "command" && payload.state === 1 && rejectSecond) {
      rejectSecond = false;
      throw Error("Second state failed");
    }
    if (method === "fonts") return ["DejaVu Sans"];
  });
  function Harness() {
    const [value, setValue] = useState(() => {
      const initial = edit(true);
      return { ...initial, draft: editAppearance(initial.draft, slot, 1, { title: "Second" }, slot.appearance!) };
    });
    return <ChildAppearance edit={value} slot={slot} readOnly={false} userTitleEnabled
      onDraft={(fn) => setValue((previous) => ({ ...previous, draft: fn(previous.draft) }))}
      onSaved={saved} onClose={vi.fn()} />;
  }
  render(<Harness />);
  fireEvent.click(screen.getByText("Save appearance"));
  await waitFor(() => expect(saved).toHaveBeenCalledWith(false));
  expect(screen.getByRole("alert").textContent).toContain("Second state failed");
  fireEvent.click(screen.getByText("Save appearance"));
  await waitFor(() => expect(saved).toHaveBeenCalledWith(true));
  expect(request.mock.calls.filter(([method]) => method === "command").map(([, payload]) => payload.state))
    .toEqual([0, 1, 1]);
});

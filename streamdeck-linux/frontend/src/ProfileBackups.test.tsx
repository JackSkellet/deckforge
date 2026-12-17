// @vitest-environment jsdom
import { beforeEach, afterEach, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ProfileBackups } from "./ProfileBackups";
import { getFormDraft, importFormDrafts } from "./transient";
const review = {
  review_id: "ticket",
  path: "/backups/library.streamDeckProfilesBackup",
  sha256: "reviewed",
  expected_library: "old-library",
  current_profiles: 3,
  profiles: [
    { id: "p", name: "Studio", model: "Mini", pages: 2, actions: 12, warning_count: 0 },
  ],
  devices: [{ device: "absent", name: null, model: "Mini", existing: false }],
  unavailable_action_uuids: ["missing.plugin.action"],
};
beforeEach(() => {
  importFormDrafts({});
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute("open", "");
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute("open");
  };
});
afterEach(() => {
  cleanup();
  delete window.deckforge;
});
it("saves an opt-in schedule and retention, then reviews a managed copy without restoring", async () => {
  let automatic = { preferences: { enabled: false, interval_hours: 24, retain: 7 }, last_success: 1000,
    error: null, retention_warning: null, directory: "/state/profile-backups", backups: [
      { path: review.path, created_at: 1000, reason: "startup", profiles: 1, bytes: 1024 },
    ] };
  const call = vi.fn(async (_method, payload) => {
    if (payload.operation === "automatic_configure") automatic = { ...automatic, preferences: payload.preferences };
    return payload.operation === "inspect" ? review : automatic;
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  const user = userEvent.setup();
  render(<ProfileBackups onClose={vi.fn()} onRestored={vi.fn()} />);
  expect((await screen.findByLabelText("Automatic backup retention") as HTMLSelectElement).value).toBe("7");
  await user.selectOptions(await screen.findByLabelText("Backup schedule"), "24");
  await user.selectOptions(screen.getByLabelText("Automatic backup retention"), "5");
  await user.click(screen.getByRole("button", { name: "Save backup settings" }));
  await waitFor(() => expect(call).toHaveBeenCalledWith("profile_backups", {
    operation: "automatic_configure", preferences: { enabled: true, interval_hours: 24, retain: 5 },
  }));
  await user.click(screen.getByRole("button", { name: "Review backup" }));
  await screen.findByText("Review replacement");
  expect(call.mock.calls.some(([, payload]) => payload.operation === "restore")).toBe(false);
  expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(false);
});
it("reviews without restoring, retains review across recreation, and requires a fresh confirmation", async () => {
  const call = vi.fn(async (method, payload) =>
    method === "pick_file"
      ? review.path
      : payload.operation === "inspect"
        ? review
        : { restored: true, recovery: "/recovery/archive", refresh_errors: [] },
  );
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  const restored = vi.fn(),
    user = userEvent.setup();
  const first = render(
    <ProfileBackups onClose={vi.fn()} onRestored={restored} />,
  );
  await user.click(
    screen.getByRole("button", { name: "Choose backup to restore…" }),
  );
  await screen.findByText(/Studio/);
  expect(
    (
      screen.getByRole("button", {
        name: "Restore profiles",
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
  expect(call.mock.calls.some(([, p]) => p?.operation === "restore")).toBe(
    false,
  );
  await user.click(screen.getByRole("checkbox"));
  first.unmount();
  render(<ProfileBackups onClose={vi.fn()} onRestored={restored} />);
  expect(getFormDraft("profile-backup-review").sha256).toBe("reviewed");
  expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(
    false,
  );
  await user.click(screen.getByRole("checkbox"));
  await user.click(screen.getByRole("button", { name: "Restore profiles" }));
  await screen.findByText(/Recovery backup: \/recovery\/archive/);
  expect(call).toHaveBeenCalledWith("profile_backups", {
    operation: "restore",
    review_id: "ticket",
    path: review.path,
    sha256: "reviewed",
    expected_library: "old-library",
    confirm: true,
  });
  expect(restored).toHaveBeenCalledOnce();
});
it("keeps failed restore review and resets consent when refreshing changed input", async () => {
  importFormDrafts({ "profile-backup-review": review });
  const call = vi.fn(async (_method, payload) => {
    if (payload.operation === "restore")
      throw Error("Backup changed; inspect it again");
    return { ...review, sha256: "new" };
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  const restored = vi.fn(),
    user = userEvent.setup();
  render(<ProfileBackups onClose={vi.fn()} onRestored={restored} />);
  await user.click(screen.getByRole("checkbox"));
  await user.click(screen.getByRole("button", { name: "Restore profiles" }));
  await screen.findByRole("alert");
  expect(restored).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Refresh review" }));
  await waitFor(() =>
    expect(getFormDraft("profile-backup-review").sha256).toBe("new"),
  );
  expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(
    false,
  );
  await user.click(screen.getByRole("button", { name: "Cancel restore" }));
  expect(screen.queryByRole("button", { name: "Restore profiles" })).toBeNull();
});

it("keeps consent across unchanged snapshots but resets it for a different review and cancels by identity", async () => {
  const call=vi.fn(async()=>null),close=vi.fn(),user=userEvent.setup();
  window.deckforge={request:call as any,onSnapshot:()=>()=>{}};
  const first={...review,profiles:review.profiles.map(p=>({...p,model:"plus"})),devices:review.devices.map(d=>({...d,name:null,model:"plus"}))};
  const view=render(<ProfileBackups review={first} onClose={close} onRestored={vi.fn()} />);
  await user.click(screen.getByRole("checkbox"));
  view.rerender(<ProfileBackups review={{...first}} onClose={close} onRestored={vi.fn()} />);
  expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(true);
  view.rerender(<ProfileBackups review={{...first,review_id:"fresh-ticket"}} onClose={close} onRestored={vi.fn()} />);
  expect((screen.getByRole("checkbox") as HTMLInputElement).checked).toBe(false);
  await user.click(screen.getByRole("button",{name:"Close Profile backups"}));
  await waitFor(()=>expect(close).toHaveBeenCalledOnce());
  expect(call).toHaveBeenCalledWith("profile_backups",{operation:"cancel",review_id:"fresh-ticket"});
});

it("closes and forgets a review the server already cancelled", async () => {
  const close = vi.fn();
  const call = vi.fn(async (_method, payload) => {
    if (payload.operation === "cancel") throw Error("Review no longer exists");
  });
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  render(<ProfileBackups review={review} onClose={close} onRestored={vi.fn()} />);
  await userEvent.click(screen.getByRole("button", { name: "Close Profile backups" }));
  await waitFor(() => expect(close).toHaveBeenCalledOnce());
  expect(screen.queryByText("Review replacement")).toBeNull();
  expect(getFormDraft("profile-backup-review")).toBeFalsy();
});

it("polls without overlap and keeps the modal open while an automatic backup is pending", async () => {
  vi.useFakeTimers();
  const status = { preferences: { enabled: false, interval_hours: 24, retain: 5 }, last_success: null,
    error: null, retention_warning: null, directory: "/backups", backups: [] };
  let resolveStatus!: (value: unknown) => void;
  let resolveRun!: (value: unknown) => void;
  const call = vi.fn(async (_method, payload) => new Promise((resolve) => {
    if (payload.operation === "automatic_status") resolveStatus = resolve;
    else resolveRun = resolve;
  }));
  window.deckforge = { request: call as any, onSnapshot: () => () => {} };
  const close = vi.fn();
  try {
    render(<ProfileBackups onClose={close} onRestored={vi.fn()} />);
    await act(async () => vi.advanceTimersByTimeAsync(6000));
    expect(call).toHaveBeenCalledTimes(1);
    await act(async () => resolveStatus(status));
    fireEvent.click(screen.getByRole("button", { name: "Back up saved profiles now" }));
    const dismiss = screen.getByRole("button", { name: "Close Profile backups" });
    expect(dismiss.matches(":disabled")).toBe(true);
    fireEvent.click(dismiss);
    expect(close).not.toHaveBeenCalled();
    await act(async () => resolveRun(status));
    expect(dismiss.matches(":disabled")).toBe(false);
  } finally {
    cleanup();
    vi.useRealTimers();
  }
});

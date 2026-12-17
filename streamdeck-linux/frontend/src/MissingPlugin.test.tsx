// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MissingPlugin } from "./MissingPlugin";
import type { Slot } from "./model";
const slot = {
  context: "placement",
  uuid: "vendor.action.with.several.parts",
  raw: { Plugin: { UUID: "exact.owner" } },
  name: "Missing", controller: "Keypad", index: 0, settings: {}, title: "", pinned: false,
  available: false, state: 0, has_inspector: false, multi_running: false,
  stack_children: [], trigger_children: [], multi_children: [],
} satisfies Slot;
afterEach(() => {
  cleanup();
  delete window.deckforge;
});
it("looks up the selected action and opens the exact returned product without installing", async () => {
  const url = "https://marketplace.elgato.com/product/exact-owner";
  const request = vi.fn(async () => ({
    name: "Exact owner",
    latest: "2",
    platforms: ["mac"],
    url,
    status: "unknown_version",
    error: null,
  }));
  window.deckforge = { request: request as any, onSnapshot: () => () => {} };
  const openPlugins = vi.fn();
  render(<MissingPlugin slot={slot} openPlugins={openPlugins} />);
  await userEvent.click(
    screen.getByRole("button", { name: "Find plugin on Marketplace" }),
  );
  expect(request).toHaveBeenCalledExactlyOnceWith("missing_plugin_lookup", {
    context: "placement",
    uuid: slot.uuid,
  });
  await userEvent.click(
    await screen.findByRole("button", { name: "Open plugin page" }),
  );
  expect(request).toHaveBeenLastCalledWith("open_url", { url });
  await userEvent.click(screen.getByRole("button", { name: "Open Plugins" }));
  expect(openPlugins).toHaveBeenCalledOnce();
  expect(screen.getByText(/Linux compatibility depends/)).toBeTruthy();
});
it("does not infer a plugin ID from an action UUID", () => {
  render(<MissingPlugin slot={{ ...slot, raw: {} }} openPlugins={() => {}} />);
  expect(
    screen.queryByRole("button", { name: "Find plugin on Marketplace" }),
  ).toBeNull();
  expect(screen.getByText(/no recorded plugin ID/)).toBeTruthy();
});
it("shows missing catalog listings and permits retry after a network failure", async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(Error("Offline"))
    .mockResolvedValueOnce({ status: "not_listed" });
  window.deckforge = { request, onSnapshot: () => () => {} };
  render(<MissingPlugin slot={slot} openPlugins={() => {}} />);
  await userEvent.click(
    screen.getByRole("button", { name: "Find plugin on Marketplace" }),
  );
  expect((await screen.findByRole("alert")).textContent).toBe("Offline");
  await userEvent.click(
    screen.getByRole("button", { name: "Find plugin on Marketplace" }),
  );
  expect(
    await screen.findByText(/No matching Marketplace listing/),
  ).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Open plugin page" })).toBeNull();
});
it("discards an old selection's pending lookup after unmount", async () => {
  let resolve!: (v: any) => void;
  const request = vi.fn(
    () =>
      new Promise((r) => {
        resolve = r;
      }),
  );
  window.deckforge = { request: request as any, onSnapshot: () => () => {} };
  const view = render(
    <MissingPlugin key="old" slot={slot} openPlugins={() => {}} />,
  );
  await userEvent.click(
    screen.getByRole("button", { name: "Find plugin on Marketplace" }),
  );
  view.rerender(
    <MissingPlugin
      key="new"
      slot={{ ...slot, context: "new", raw: {} }}
      openPlugins={() => {}}
    />,
  );
  resolve({ status: "not_listed" });
  await waitFor(() =>
    expect(screen.queryByText(/No matching Marketplace listing/)).toBeNull(),
  );
});

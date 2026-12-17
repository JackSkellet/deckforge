// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import App from "./App";
import { Plugins } from "./Panels";
import { installFixture } from "./fixture";
import { importFormDrafts, importTextDrafts } from "./transient";
import type { Snapshot } from "./model";

beforeEach(() => {
  importFormDrafts({});
  importTextDrafts({});
  installFixture();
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
const disclosure = (name: string) => screen.getByLabelText(name) as HTMLElement;
const isOpen = (name: string) =>
  (disclosure(name).parentElement as HTMLDetailsElement).open;

it("retains category choices and unsaved title across snapshots, filters and native view recreation", async () => {
  const user = userEvent.setup();
  let app = render(<App />);
  await user.clear(await screen.findByRole("textbox", { name: "Title" }));
  await user.type(
    screen.getByRole("textbox", { name: "Title" }),
    "Retained draft",
  );
  await user.click(disclosure("System actions"));
  expect(isOpen("System actions")).toBe(false);
  await user.click(screen.getByRole("button", { name: "Dials" }));
  await user.click(screen.getByRole("button", { name: "All" }));
  expect(isOpen("System actions")).toBe(false);
  await act(async () => {
    await window.deckforge!.request("command", { command: "mixer_refresh" });
  });
  expect(isOpen("System actions")).toBe(false);
  await user.click(screen.getByRole("button", { name: "Hide Deckforge" }));
  app.unmount();
  app = render(<App />);
  await screen.findByRole("textbox", { name: "Title" });
  expect(isOpen("System actions")).toBe(false);
  expect(
    (screen.getByRole("textbox", { name: "Title" }) as HTMLInputElement).value,
  ).toBe("Retained draft");
});

it("reveals matching search categories, allows search-time collapse, and restores the browsing preference", async () => {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("textbox", { name: "Title" });
  await user.click(disclosure("System actions"));
  const search = screen.getByRole("searchbox", { name: "Search actions" });
  await user.type(search, "system volume");
  expect(isOpen("System actions")).toBe(true);
  expect(
    screen.getByRole("button", { name: "Assign System volume" }),
  ).toBeTruthy();
  await user.click(disclosure("System actions"));
  expect(isOpen("System actions")).toBe(false);
  await user.clear(search);
  await user.type(search, "website");
  expect(isOpen("System actions")).toBe(true);
  await user.clear(search);
  await user.type(search, "system volume");
  expect(isOpen("System actions")).toBe(true);
  await user.click(disclosure("System actions"));
  await user.clear(search);
  await user.type(search, "system volume");
  expect(isOpen("System actions")).toBe(true);
  await user.click(disclosure("System actions"));
  await user.type(search, "  ");
  expect(isOpen("System actions")).toBe(false);
  await user.clear(search);
  await user.type(search, "   ");
  expect(isOpen("System actions")).toBe(false);
  await user.click(screen.getByRole("button", { name: "Collapse all" }));
  expect(screen.getByRole("button", { name: "Expand all" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Expand all" }));
  expect(isOpen("System actions")).toBe(true);
});

it("retains plugin installation drafts and section choices through snapshots and dialog recreation", async () => {
  const snapshot = await window.deckforge!.request<Snapshot>("snapshot");
  const run = vi.fn(async () => true),
    user = userEvent.setup();
  let view = render(
    <Plugins snapshot={snapshot} run={run} onError={vi.fn()} />,
  );
  expect(isOpen("Installed plugins")).toBe(true);
  expect(isOpen("Install plugins")).toBe(false);
  await user.click(disclosure("Install plugins"));
  await user.type(
    screen.getByRole("textbox", { name: "Plugin package or folder" }),
    "/tmp/draft.streamDeckPlugin",
  );
  await user.click(disclosure("Install plugins"));
  view.rerender(
    <Plugins
      snapshot={{ ...snapshot, system_status: "Updated" }}
      run={run}
      onError={vi.fn()}
    />,
  );
  expect(isOpen("Install plugins")).toBe(false);
  view.unmount();
  view = render(<Plugins snapshot={snapshot} run={run} onError={vi.fn()} />);
  expect(isOpen("Install plugins")).toBe(false);
  await user.click(disclosure("Install plugins"));
  expect(
    (
      screen.getByRole("textbox", {
        name: "Plugin package or folder",
      }) as HTMLInputElement
    ).value,
  ).toBe("/tmp/draft.streamDeckPlugin");
  expect(run).not.toHaveBeenCalled();
});

it("keeps an installation mounted and busy through collapse, without duplicate commands", async () => {
  const snapshot = await window.deckforge!.request<Snapshot>("snapshot");
  let finish!: (ok: boolean) => void;
  const run = vi.fn(
      () =>
        new Promise<boolean>((resolve) => {
          finish = resolve;
        }),
    ),
    user = userEvent.setup();
  render(<Plugins snapshot={snapshot} run={run} onError={vi.fn()} />);
  await user.click(disclosure("Install plugins"));
  await user.type(
    screen.getByRole("textbox", { name: "Plugin package or folder" }),
    "/tmp/pending.streamDeckPlugin",
  );
  await user.click(screen.getByRole("button", { name: "Install plugin" }));
  await user.click(disclosure("Install plugins"));
  await user.click(disclosure("Install plugins"));
  expect(
    (screen.getByRole("button", { name: "Installing…" }) as HTMLButtonElement)
      .disabled,
  ).toBe(true);
  expect(run).toHaveBeenCalledExactlyOnceWith({
    command: "install_plugin",
    path: "/tmp/pending.streamDeckPlugin",
  });
  await act(async () => finish(false));
  await waitFor(() =>
    expect(
      (
        screen.getByRole("button", {
          name: "Install plugin",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(false),
  );
  expect(
    (
      screen.getByRole("textbox", {
        name: "Plugin package or folder",
      }) as HTMLInputElement
    ).value,
  ).toBe("/tmp/pending.streamDeckPlugin");
});

it("directs an empty installed list to the existing installer without changing section or draft state", async () => {
  const snapshot = await window.deckforge!.request<Snapshot>("snapshot");
  const run = vi.fn(async () => true);
  render(
    <Plugins
      snapshot={{ ...snapshot, plugins: [] }}
      run={run}
      onError={vi.fn()}
    />,
  );
  expect(
    screen.getByText(
      /Open Install plugins below to choose a package or folder/,
    ),
  ).toBeTruthy();
  expect(isOpen("Install plugins")).toBe(false);
  expect(run).not.toHaveBeenCalled();
});

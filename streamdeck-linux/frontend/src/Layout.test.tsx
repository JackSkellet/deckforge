// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import App from "./App";
import { installFixture } from "./fixture";
import { importFormDrafts, importTextDrafts } from "./transient";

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

it("collapses the mounted sidebar without host mutations and restores the preference plus dirty draft after native recreation", async () => {
  const user = userEvent.setup();
  const request = vi.spyOn(window.deckforge!, "request");
  let view = render(<App />);
  const title = await screen.findByRole("textbox", { name: "Title" });
  await user.clear(title);
  await user.type(title, "Retain during layout changes");
  const options = screen.getByText("Profile options", { exact: true });
  await user.click(options);
  const details = options.closest("details")!;
  expect(details.open).toBe(true);
  await user.click(
    screen.getByRole("button", { name: "Hide profiles and tools" }),
  );
  const panel = document.getElementById("profile-library")!;
  expect(panel.hidden).toBe(true);
  expect(details.isConnected).toBe(true);
  expect(details.open).toBe(true);
  expect(
    screen
      .getByRole("button", { name: "Show profiles and tools" })
      .getAttribute("aria-expanded"),
  ).toBe("false");
  expect(request.mock.calls.some(([method]) => method === "command")).toBe(
    false,
  );
  await user.click(
    screen.getByRole("button", { name: "Show profiles and tools" }),
  );
  expect(panel.hidden).toBe(false);
  expect(details.open).toBe(true);
  await user.click(
    screen.getByRole("button", { name: "Hide profiles and tools" }),
  );
  await waitFor(async () =>
    expect(
      (await window.deckforge!.request<Record<string, unknown>>("ui_state_get"))
        ?.profilesCollapsed,
    ).toBe(true),
  );
  await user.click(screen.getByRole("button", { name: "Hide Deckforge" }));
  view.unmount();
  view = render(<App />);
  await screen.findByRole("textbox", { name: "Title" });
  expect(document.getElementById("profile-library")!.hidden).toBe(true);
  expect(
    (screen.getByRole("textbox", { name: "Title" }) as HTMLInputElement).value,
  ).toBe("Retain during layout changes");
  await user.click(
    screen.getByRole("button", { name: "Show profiles and tools" }),
  );
  expect(document.getElementById("profile-library")!.hidden).toBe(false);
});

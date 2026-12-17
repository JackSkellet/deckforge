// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { GlobalFontSettings, type FontPreferences } from "./GlobalFontSettings";
import {
  importFormDrafts,
  importTextDrafts,
  exportFormDrafts,
} from "./transient";
const value: FontPreferences = {
  keys: {
    fontFamily: "Arial",
    fontSize: 12,
    fontStyle: "Regular",
    fontUnderline: false,
    showTitle: true,
    titleAlignment: "bottom",
    titleColor: "#ffffff",
  },
  dials: { showTitle: true, titleColor: "#ffffff" },
};
beforeEach(() => {
  importFormDrafts({});
  importTextDrafts({});
  window.deckforge = {
    request: vi.fn().mockResolvedValue(["DejaVu Sans", "DejaVu Serif"]),
    onSnapshot: () => () => {},
  };
});
afterEach(() => {
  cleanup();
  delete window.deckforge;
});
it("keeps edits local until Apply and sends the captured default settings", async () => {
  const run = vi.fn(async () => true);
  render(<GlobalFontSettings value={value} run={run} onError={vi.fn()} />);
  fireEvent.change(screen.getByLabelText("Default font size"), {
    target: { value: "23" },
  });
  fireEvent.click(screen.getByLabelText("Show dial titles"));
  expect(run).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Apply font defaults"));
  await waitFor(() =>
    expect(run).toHaveBeenCalledWith({
      command: "font_preferences",
      expected: value,
      preferences: {
        keys: { ...value.keys, fontSize: 23 },
        dials: { ...value.dials, showTitle: false },
      },
    }),
  );
  await waitFor(() =>
    expect(
      (screen.getByText("Apply font defaults") as HTMLButtonElement).disabled,
    ).toBe(true),
  );
});
it("retains dirty drafts across recreation and keeps failed applies editable", async () => {
  const run = vi.fn(async () => false),
    error = vi.fn();
  const view = render(
    <GlobalFontSettings value={value} run={run} onError={error} />,
  );
  fireEvent.change(screen.getByLabelText("Default font size"), {
    target: { value: "30" },
  });
  await waitFor(() =>
    expect(exportFormDrafts()["global-font-settings"].dirty).toBe(true),
  );
  view.unmount();
  render(<GlobalFontSettings value={value} run={run} onError={error} />);
  expect(
    (screen.getByLabelText("Default font size") as HTMLInputElement).value,
  ).toBe("30");
  fireEvent.click(screen.getByText("Apply font defaults"));
  await waitFor(() => expect(run).toHaveBeenCalled());
  expect(exportFormDrafts()["global-font-settings"].dirty).toBe(true);
  fireEvent.click(screen.getByText("Revert font changes"));
  expect(
    (screen.getByLabelText("Default font size") as HTMLInputElement).value,
  ).toBe("12");
  expect(run).toHaveBeenCalledTimes(1);
});
it("reports changed preferences and clears incomplete number text on Revert", () => {
  const props = { run: vi.fn(async () => true), onError: vi.fn() };
  const view = render(<GlobalFontSettings {...props} value={value} />);
  fireEvent.change(screen.getByLabelText("Default font size"), {
    target: { value: "25" },
  });
  view.rerender(
    <GlobalFontSettings
      {...props}
      value={{ ...value, keys: { ...value.keys, fontSize: 16 } }}
    />,
  );
  expect(screen.getByRole("status").textContent).toContain("changed");
  fireEvent.change(screen.getByLabelText("Default font size"), {
    target: { value: "" },
  });
  fireEvent.click(screen.getByText("Apply font defaults"));
  expect(props.run).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Revert font changes"));
  expect(
    (screen.getByLabelText("Default font size") as HTMLInputElement).value,
  ).toBe("16");
});

it("shows an editable colour value and matching swatch", async () => {
  const run = vi.fn(async () => true);
  render(<GlobalFontSettings value={value} run={run} onError={vi.fn()} />);
  fireEvent.change(screen.getByLabelText("Default key title colour value"), {
    target: { value: "#abcdef" },
  });
  expect(
    (
      screen.getByLabelText(
        "Choose default key title colour",
      ) as HTMLInputElement
    ).value,
  ).toBe("#abcdef");
  fireEvent.click(screen.getByText("Apply font defaults"));
  await waitFor(() =>
    expect(run).toHaveBeenCalledWith(
      expect.objectContaining({
        preferences: expect.objectContaining({
          keys: expect.objectContaining({ titleColor: "#abcdef" }),
        }),
      }),
    ),
  );
});

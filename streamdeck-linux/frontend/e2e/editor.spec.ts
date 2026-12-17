import { expect, test, type Page } from "@playwright/test";
import type { DesktopBridge } from "../src/bridge";
class EditorPage {
  constructor(readonly page: Page) {}
  async open() {
    await this.page.goto("/?fixture=1");
    await expect(
      this.page.getByRole("heading", { name: "Daily workspace" }),
    ).toBeVisible();
  }
  get title() {
    return this.page.getByRole("textbox", { name: "Title" });
  }
  get increment() {
    return this.page.getByRole("spinbutton", { name: "Increment by" });
  }
  get save() {
    return this.page.getByRole("button", { name: "Save changes" });
  }
}
test("Counter settings and save remain visible at desktop size", async ({
  page,
}) => {
  const editor = new EditorPage(page);
  await editor.open();
  for (const locator of [editor.title, editor.increment, editor.save])
    await expect(locator).toBeInViewport();
  await editor.increment.fill("5");
  await editor.save.click();
  await expect(page.getByRole("status")).toHaveText("Action saved");
  await page.screenshot({ path: "test-results/editor-desktop.png" });
});
test("short desktop retains pinned save, keyboard assignment and modal focus", async ({
  page,
}) => {
  await page.setViewportSize({ width: 920, height: 720 });
  const editor = new EditorPage(page);
  await editor.open();
  await expect(editor.save).toBeInViewport();
  await page.keyboard.press("Control+f");
  await expect(
    page.getByRole("searchbox", { name: "Search actions" }),
  ).toBeFocused();
  await page.getByRole("searchbox").fill("system volume");
  await page.getByRole("button", { name: "Dial 2: Unassigned" }).click();
  await page.getByRole("button", { name: "Assign System volume" }).click();
  await expect(
    page.getByRole("heading", { name: "System volume" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Preferences", exact: true }).click();
  const modal = page.getByRole("dialog", { name: "Preferences" });
  await expect(modal).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(modal).not.toBeVisible();
  await expect(
    page.getByRole("button", { name: "Preferences", exact: true }),
  ).toBeFocused();
  await page.screenshot({ path: "test-results/editor-compact.png" });
});

// Native editor minimum size. Preserve editable space as model geometry changes.
for (const model of [
  "plus",
  "xl",
  "plus-xl",
  "neo",
  "pedal",
  "galleon",
  "studio",
  "mini",
  "classic",
]) {
  test(`${model} keeps canvas, device picker and editing usable at the native minimum`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 760, height: 620 });
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.goto(`/?fixture=1&model=${model}`);
    await expect(
      page.getByRole("heading", { name: "Daily workspace" }),
    ).toBeVisible();
    await expect(
      page.getByRole("combobox", { name: "Selected device" }),
    ).toBeInViewport();
    const canvas = page.getByRole("group", {
      name: "Device canvas",
      exact: true,
    });
    const controls = canvas.getByRole("button", { name: /^(Key|Pedal) \d+:/ });
    await expect(controls).not.toHaveCount(0);
    const bounds = await canvas.boundingBox();
    for (const control of await controls.all()) {
      await control.evaluate((element) =>
        element.scrollIntoView({ block: "center", inline: "center" }),
      );
      await expect(control).toBeInViewport();
      const box = await control.boundingBox();
      expect(box!.y + box!.height).toBeLessThanOrEqual(
        bounds!.y + bounds!.height + 1,
      );
    }
    const settings = page.getByRole("group", {
      name: "Action settings",
      exact: true,
    });
    await expect(settings).toBeVisible();
    expect((await settings.boundingBox())!.height).toBeGreaterThanOrEqual(60);
    const save = page.getByRole("button", { name: "Save changes" });
    await expect(save).toBeInViewport();
    await page
      .getByRole("textbox", { name: "Title", exact: true })
      .fill("Updated title");
    await expect(save).toBeEnabled();
    await save.click();
    await expect(page.getByRole("status")).toHaveText("Action saved");
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= window.innerWidth,
      ),
    ).toBe(true);
    expect(errors).toEqual([]);
  });
}

test("minimum window retains editing during errors and restores dialog focus", async ({
  page,
}) => {
  await page.setViewportSize({ width: 760, height: 620 });
  const editor = new EditorPage(page);
  await editor.open();
  await page.evaluate(() =>
    window.dispatchEvent(
      new CustomEvent("deckforge-file-drag", {
        detail: {
          phase: "drop",
          error: "The package could not be opened. Choose another file.",
        },
      }),
    ),
  );
  await expect(page.getByRole("alert")).toContainText(
    "The package could not be opened",
  );
  await expect(editor.save).toBeInViewport();
  const settings = page.getByRole("group", {
    name: "Action settings",
    exact: true,
  });
  expect((await settings.boundingBox())!.height).toBeGreaterThanOrEqual(60);
  await page.getByRole("button", { name: "Dismiss error" }).click();
  await expect(page.getByRole("alert")).toHaveCount(0);
  for (const name of ["Preferences", "Plugins 2", "Audio mixer"]) {
    const opener = page.getByRole("button", { name, exact: true });
    await opener.click();
    await expect(page.getByRole("dialog")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await expect(opener).toBeFocused();
  }
  await page
    .getByRole("searchbox", { name: "Search actions" })
    .fill("no such action");
  await expect(
    page.getByRole("heading", { name: "No matching actions" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Clear filters" }).click();
  await expect(
    page.getByRole("button", { name: "Assign Counter" }),
  ).toBeInViewport();
});

for (const crowded of ["overflow assignments", "concurrent banners"]) {
  test(`minimum window can save with ${crowded}`, async ({ page }) => {
    await page.setViewportSize({ width: 760, height: 620 });
    await page.goto(
      crowded === "overflow assignments"
        ? "/?fixture=1&model=mini&overflow=1"
        : "/?fixture=1",
    );
    await expect(
      page.getByRole("heading", { name: "Daily workspace" }),
    ).toBeVisible();
    if (crowded === "overflow assignments") {
      await page.getByText(/saved controls outside this device layout/).click();
    } else {
      // A normal mixer refresh makes App.run fetch the augmented host snapshot.
      await page.evaluate(() => {
        const bridge: DesktopBridge = window.deckforge!;
        const request = bridge.request.bind(bridge);
        bridge.request = async <T>(
          method: string,
          payload?: unknown,
        ): Promise<T> => {
          const result = await request<Record<string, unknown>>(
            method,
            payload,
          );
          return (
            method === "snapshot"
              ? {
                  ...result,
                  marketplace: {
                    busy: true,
                    message: "Downloading plugin package…",
                  },
                }
              : result
          ) as T;
        };
      });
      await page
        .getByRole("button", { name: "Audio mixer", exact: true })
        .click();
      await expect(page.getByRole("dialog")).toBeVisible();
      await page.keyboard.press("Escape");
      await expect(page.getByText("Downloading plugin package…")).toBeVisible();
    }
    await page.evaluate(() =>
      window.dispatchEvent(
        new CustomEvent("deckforge-file-drag", {
          detail: {
            phase: "drop",
            error:
              "The package could not be opened. " +
              "A long package path needs attention. ".repeat(18),
          },
        }),
      ),
    );
    await expect(page.getByRole("alert")).toContainText(
      "The package could not be opened",
    );
    const title = page.getByRole("textbox", { name: "Title", exact: true });
    await title.fill("Saved in a crowded window");
    const save = page.getByRole("button", { name: "Save changes" });
    await save.scrollIntoViewIfNeeded();
    await expect(save).toBeInViewport({ ratio: 1 });
    await expect(
      page.getByRole("button", { name: "Revert", exact: true }),
    ).toBeInViewport({ ratio: 1 });
    await save.click();
    await expect(
      page.getByRole("status").filter({ hasText: "Action saved" }),
    ).toBeVisible();
    expect(
      await page.evaluate(
        () =>
          document.documentElement.scrollWidth <= innerWidth &&
          document.documentElement.scrollHeight <= innerHeight,
      ),
    ).toBe(true);
  });
}

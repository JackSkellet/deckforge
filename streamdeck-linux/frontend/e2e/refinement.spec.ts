import { expect, test, type Page } from "@playwright/test";

class RefinedEditor {
  constructor(readonly page: Page) {}
  async open() {
    await this.page.goto("/?fixture=1");
    await expect(
      this.page.getByRole("heading", { name: "Daily workspace" }),
    ).toBeVisible();
  }
  category(name: string) {
    return this.page.getByLabel(`${name} actions`, { exact: true });
  }
  async plugins() {
    await this.page
      .getByRole("button", { name: "Plugins 2", exact: true })
      .click();
    return this.page.getByRole("dialog", { name: "Plugins", exact: true });
  }
}

test("categories toggle by keyboard, search reveals matches and browsing choices survive filters", async ({
  page,
}) => {
  const editor = new RefinedEditor(page);
  await editor.open();
  const system = editor.category("System");
  await system.focus();
  await page.keyboard.press("Space");
  await expect(
    page.getByRole("button", { name: "Assign Website", exact: true }),
  ).not.toBeVisible();
  const search = page.getByRole("searchbox", {
    name: "Search actions",
    exact: true,
  });
  await search.fill("system volume");
  await expect(
    page.getByRole("button", { name: "Assign System volume", exact: true }),
  ).toBeVisible();
  await system.focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("button", { name: "Assign System volume", exact: true }),
  ).not.toBeVisible();
  await search.fill("website");
  await expect(
    page.getByRole("button", { name: "Assign Website", exact: true }),
  ).toBeVisible();
  await system.click();
  await search.fill("  WEBSITE  ");
  await expect(
    page.getByRole("button", { name: "Assign Website", exact: true }),
  ).not.toBeVisible();
  await search.fill("system volume");
  await search.fill("website");
  await expect(
    page.getByRole("button", { name: "Assign Website", exact: true }),
  ).toBeVisible();
  await system.click();
  await search.clear();
  await search.fill("website");
  await expect(
    page.getByRole("button", { name: "Assign Website", exact: true }),
  ).toBeVisible();
  await search.clear();
  await expect(
    page.getByRole("button", { name: "Assign Website", exact: true }),
  ).not.toBeVisible();
  await page.getByRole("button", { name: "Dials", exact: true }).click();
  await page.getByRole("button", { name: "All", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Assign Website", exact: true }),
  ).not.toBeVisible();
  await page.getByRole("button", { name: "Collapse all", exact: true }).click();
  await page.getByRole("button", { name: "Expand all", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Assign Website", exact: true }),
  ).toBeVisible();
});

test("plugin sections retain draft inputs and choices across dialog closing", async ({
  page,
}) => {
  await page.setViewportSize({ width: 760, height: 620 });
  const editor = new RefinedEditor(page);
  await editor.open();
  let dialog = await editor.plugins();
  await expect(
    dialog.getByRole("button", { name: "Disable Counter", exact: true }),
  ).toBeVisible();
  const install = dialog.getByLabel("Install plugins", { exact: true });
  await install.focus();
  await page.keyboard.press("Space");
  const path = dialog.getByRole("textbox", {
    name: "Plugin package or folder",
    exact: true,
  });
  await path.fill("/tmp/retained.streamDeckPlugin");
  await install.focus();
  await page.keyboard.press("Enter");
  await expect(path).not.toBeVisible();
  await page.keyboard.press("Escape");
  dialog = await editor.plugins();
  await expect(
    dialog.getByRole("textbox", { name: "Plugin package or folder" }),
  ).not.toBeVisible();
  await dialog.getByLabel("Install plugins", { exact: true }).click();
  await expect(
    dialog.getByRole("textbox", { name: "Plugin package or folder" }),
  ).toHaveValue("/tmp/retained.streamDeckPlugin");
  await dialog.getByLabel("Installed plugins", { exact: true }).click();
  await expect(
    dialog.getByRole("button", { name: "Disable Counter", exact: true }),
  ).not.toBeVisible();
});

test("completed motion preserves fixed edit-menu placement and keyboard copy", async ({
  page,
}) => {
  await page.setViewportSize({ width: 760, height: 620 });
  const editor = new RefinedEditor(page);
  await editor.open();
  await page
    .getByRole("button", { name: "Key 2: Website", exact: true })
    .click();
  await page.evaluate(async () => {
    await Promise.all(
      document
        .getAnimations()
        .map((animation) => animation.finished.catch(() => {})),
    );
  });
  await page.keyboard.press("Shift+F10");
  const copy = page.getByRole("button", { name: /^Copy Ctrl C$/ });
  await expect(copy).toBeInViewport({ ratio: 1 });
  await copy.click();
  await expect(page.getByRole("status")).toContainText("Copied Website");
  await page
    .getByRole("button", { name: "Key 1: Counter", exact: true })
    .click({ button: "right" });
  await expect(copy).toBeInViewport({ ratio: 1 });
  await copy.click();
  await expect(page.getByRole("status")).toContainText("Copied Counter");
  await page
    .getByRole("button", { name: "Key 2: Website", exact: true })
    .click();
  await expect(copy).not.toBeVisible();
});

test("reduced motion disables new animations and keeps disclosure focus visible", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const editor = new RefinedEditor(page);
  await editor.open();
  const system = editor.category("System");
  await system.focus();
  await page.keyboard.press("Space");
  await page.keyboard.press("Space");
  await expect(system).toBeFocused();
  const styles = await system.evaluate((element) => ({
    duration: getComputedStyle(element).transitionDuration,
    outline: getComputedStyle(element).outlineStyle,
  }));
  expect(styles.duration).toBe("0s");
  expect(styles.outline).not.toBe("none");
  await editor.plugins();
  expect(
    await page
      .getByRole("dialog")
      .evaluate((element) => getComputedStyle(element).animationName),
  ).toBe("none");
  await page.keyboard.press("Escape");
  await expect(
    page.getByRole("button", { name: "Plugins 2", exact: true }),
  ).toBeFocused();
});

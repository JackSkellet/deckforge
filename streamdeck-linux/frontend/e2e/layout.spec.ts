import { expect, test, type Page } from "@playwright/test";
class LayoutEditor {
  constructor(readonly page: Page) {}
  async open(model = "plus") {
    await this.page.goto(`/?fixture=1&model=${model}`);
    await expect(
      this.page.getByRole("heading", { name: "Daily workspace" }),
    ).toBeVisible();
  }
  async settle() {
    await this.page.evaluate(async () => {
      await Promise.all(
        document.getAnimations().map((a) => a.finished.catch(() => {})),
      );
    });
  }
  get inspector() {
    return this.page.getByRole("region", {
      name: "Selected control",
      exact: true,
    });
  }
  get canvas() {
    return this.page.getByRole("group", { name: "Device canvas", exact: true });
  }
  async collapse() {
    await this.page
      .getByRole("button", { name: "Hide profiles and tools", exact: true })
      .click();
    await this.settle();
  }
}

test("desktop allocates recovered space to a larger device and fits collapsed inspector content", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1460, height: 1080 });
  const editor = new LayoutEditor(page);
  await editor.open();
  await page
    .getByRole("button", { name: "Key 8: Deafen", exact: true })
    .click();
  await editor.settle();
  const metrics = await page
    .getByRole("heading", { name: "Daily workspace", exact: true })
    .evaluate((e) => ({
      heading: e.closest(".editor-heading")!.getBoundingClientRect().height,
      inspectorHeading: document
        .querySelector(".inspector-heading")!
        .getBoundingClientRect().height,
      deck: document.querySelector(".model-canvas")!.getBoundingClientRect()
        .width,
      key: document.querySelector(".deck-key")!.getBoundingClientRect().height,
      inspector: document.querySelector(".inspector")!.getBoundingClientRect()
        .height,
    }));
  expect(metrics.heading).toBeLessThanOrEqual(44);
  expect(metrics.inspectorHeading).toBeLessThanOrEqual(42);
  expect(metrics.deck).toBeGreaterThanOrEqual(540);
  expect(metrics.key).toBeGreaterThanOrEqual(110);
  expect(metrics.inspector).toBeLessThanOrEqual(290);
  const closed = (await editor.inspector.boundingBox())!.height;
  await editor.inspector.getByText(/^Appearance(?: · edited)?$/).click();
  await expect
    .poll(async () => (await editor.inspector.boundingBox())!.height)
    .toBeGreaterThan(closed + 80);
  const expanded = (await editor.inspector.boundingBox())!.height;
  const colour = editor.inspector.getByRole("textbox", {
    name: "Title colour value",
    exact: true,
  });
  await colour.scrollIntoViewIfNeeded();
  await colour.fill("#aabbcc");
  await editor.inspector.getByText(/^Appearance(?: · edited)?$/).click();
  // The fixture adds a real unsupported-preview notice after an appearance edit.
  // Closing must shrink while retaining that notice; reverting restores clean size.
  await expect
    .poll(async () => (await editor.inspector.boundingBox())!.height)
    .toBeLessThan(expanded - 80);
  await page.getByRole("button", { name: "Revert", exact: true }).click();
  await expect
    .poll(async () => (await editor.inspector.boundingBox())!.height)
    .toBeLessThanOrEqual(closed + 2);
  await expect(
    page.getByRole("button", { name: "Save changes" }),
  ).toBeInViewport({ ratio: 1 });
  const width = (await page.getByRole("main").boundingBox())!.width;
  await editor.collapse();
  expect((await page.getByRole("main").boundingBox())!.width).toBeGreaterThan(
    width + 180,
  );
  await expect(
    page.getByRole("button", { name: "New profile", exact: true }),
  ).not.toBeVisible();
  await expect(
    page.getByRole("button", { name: "Show profiles and tools", exact: true }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await editor.settle();
  await expect(
    page.getByRole("button", { name: "New profile", exact: true }),
  ).toBeVisible();
});

for (const model of [
  "plus",
  "mini",
  "classic",
  "xl",
  "plus-xl",
  "neo",
  "pedal",
  "studio",
  "galleon",
]) {
  test(`${model} retains editable expanded appearance and controls after collapsing sidebar at minimum`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 760, height: 620 });
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    const editor = new LayoutEditor(page);
    await editor.open(model);
    await editor.collapse();
    const controls = editor.canvas.getByRole("button", {
      name: /^(Key|Pedal) \d+:/,
    });
    for (const button of await controls.all()) {
      await button.evaluate((e) =>
        e.scrollIntoView({ block: "center", inline: "center" }),
      );
      await expect(button).toBeInViewport();
    }
    const title = page.getByRole("textbox", { name: "Title", exact: true });
    await title.fill("Sidebar sizing draft");
    await editor.inspector.getByText(/^Appearance(?: · edited)?$/).click();
    const size = page.getByRole("spinbutton", {
      name: "Font size",
      exact: true,
    });
    await size.fill("24");
    await page
      .getByRole("button", { name: "Show profiles and tools", exact: true })
      .click();
    await editor.settle();
    await expect(title).toHaveValue("Sidebar sizing draft");
    await expect(size).toHaveValue("24");
    await size.scrollIntoViewIfNeeded();
    await expect(size).toBeInViewport();
    const save = page.getByRole("button", { name: "Save changes" });
    await save.scrollIntoViewIfNeeded();
    await expect(save).toBeInViewport({ ratio: 1 });
    await save.click();
    await expect(page.getByRole("status")).toHaveText("Action saved");
    expect(
      await page.evaluate(
        () =>
          document.documentElement.scrollWidth <= innerWidth &&
          document.documentElement.scrollHeight <= innerHeight,
      ),
    ).toBe(true);
    expect(errors).toEqual([]);
  });
}

test("hidden profile controls leave keyboard order and retain modal focus return when shown", async ({
  page,
}) => {
  const editor = new LayoutEditor(page);
  await editor.open();
  await editor.collapse();
  for (let i = 0; i < 12; i++) {
    await page.keyboard.press("Tab");
    expect(
      await page.evaluate(
        () => !!document.activeElement?.closest("#profile-library"),
      ),
    ).toBe(false);
  }
  await page
    .getByRole("button", { name: "Show profiles and tools", exact: true })
    .click();
  await editor.settle();
  const opener = page.getByRole("button", {
    name: "Manage icon packs…",
    exact: true,
  });
  await opener.click();
  await expect(
    page.getByRole("dialog", { name: "Icon library" }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(opener).toBeFocused();
});

for (const [width, height] of [
  [1460, 1080],
  [1180, 850],
  [1180, 701],
]) {
  test(`Galleon encoder previews stay fully visible at rest at ${width}x${height}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height });
    const editor = new LayoutEditor(page);
    await editor.open("galleon");
    await page
      .getByRole("button", { name: "Key 8: Deafen", exact: true })
      .click();
    await editor.settle();
    await editor.canvas.evaluate((element) => {
      element.scrollTop = 0;
    });
    const stage = (await editor.canvas.boundingBox())!;
    const displays = editor.canvas.getByRole("button", {
      name: /^Dial action \d+:/,
    });
    await expect(displays).toHaveCount(4);
    for (const display of await displays.all()) {
      const bounds = (await display.boundingBox())!;
      expect(bounds.y).toBeGreaterThanOrEqual(stage.y);
      expect(bounds.y + bounds.height).toBeLessThanOrEqual(
        stage.y + stage.height,
      );
      expect(
        await display.evaluate((element) => {
          const b = element.getBoundingClientRect();
          return element.contains(
            document.elementFromPoint(b.x + b.width / 2, b.y + 2),
          );
        }),
      ).toBe(true);
    }
  });
}

test("Plus minimum preview remains larger and readable while editing stays reachable", async ({
  page,
}) => {
  await page.setViewportSize({ width: 760, height: 620 });
  const editor = new LayoutEditor(page);
  await editor.open();
  await page
    .getByRole("button", { name: "Key 8: Deafen", exact: true })
    .click();
  await editor.settle();
  const metrics = await editor.canvas.evaluate((element) => ({
    deck: element.querySelector(".model-canvas")!.getBoundingClientRect().width,
    key: element.querySelector(".deck-key")!.getBoundingClientRect().height,
  }));
  expect(metrics.deck).toBeGreaterThanOrEqual(250);
  expect(metrics.key).toBeGreaterThanOrEqual(47);
  const bounds = (await editor.canvas.boundingBox())!;
  for (const control of await editor.canvas
    .getByRole("button", { name: /^(Key|Dial) \d+:/ })
    .all()) {
    const b = (await control.boundingBox())!;
    expect(b.y).toBeGreaterThanOrEqual(bounds.y);
    expect(b.y + b.height).toBeLessThanOrEqual(bounds.y + bounds.height);
  }
  await expect(
    page.getByRole("button", { name: "Save changes" }),
  ).toBeInViewport({ ratio: 1 });
  expect(
    await page.evaluate(
      () =>
        document.documentElement.scrollWidth <= innerWidth &&
        document.documentElement.scrollHeight <= innerHeight,
    ),
  ).toBe(true);
});

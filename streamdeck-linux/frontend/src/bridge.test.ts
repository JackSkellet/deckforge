// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { request, scopedCommand } from "./bridge";
it("binds positional, profile and context mutations to the supplied capture, without global mutable state", () => {
  for (const payload of [
    { command: "assign", controller: "Keypad", index: 0, uuid: "counter" },
    { command: "profile_create", name: "New" },
    { command: "settings", context: "owned", settings: { count: 2 } },
    { command: "device_controls", settings: { brightness: 40 } },
    {
      command: "slot_paste",
      controller: "Keypad",
      index: 0,
      expected_target: null,
    },
  ])
    expect(scopedCommand(payload, "device-A")).toEqual({
      ...payload,
      device: "device-A",
    });
  const payload = {
    command: "screensaver",
    device: "device-A",
    after_minutes: 15,
  };
  expect(scopedCommand(payload, "device-A")).toEqual(payload);
  expect(() => scopedCommand(payload, "device-B")).toThrow("different device");
});
it("keeps device selection, plugins and mixer commands global and preserves older unbound callers", () => {
  for (const payload of [
    { command: "device_select", device: "device-B" },
    { command: "install_plugin", path: "/package" },
    { command: "restart_plugin", id: "plugin" },
    { command: "reference_app", path: "/reference" },
    { command: "mixer_refresh" },
    { command: "soundboard_refresh" },
    { command: "soundboard_stop" },
    { command: "clipboard_restore" },
    { command: "multi_action_feedback" },
    { command: "mixer_config", settings: { enabled: false } },
  ])
    expect(scopedCommand(payload, "device-A")).toBe(payload);
  const legacy = { command: "settings", context: "one", settings: {} };
  expect(scopedCommand(legacy)).toBe(legacy);
});

it("drops an abandoned queued thumbnail and preserves shared readers", async () => {
  const finish: ((value: string) => void)[] = [];
  const native = vi.fn(() => new Promise<string>((resolve) => finish.push(resolve)));
  window.deckforge = { request: native as unknown as NonNullable<typeof window.deckforge>["request"], onSnapshot: () => () => {} };
  try {
    const active = Array.from({ length: 4 }, (_, i) => request("action_icon", { uuid: String(i) }));
    const abandoned = new AbortController();
    const shared = new AbortController();
    const old = request("action_icon", { uuid: "gone" }, abandoned.signal);
    const discardedReader = request("action_icon", { uuid: "shared" }, shared.signal);
    const remaining = request("action_icon", { uuid: "shared" });
    const discarded = expect(old).rejects.toMatchObject({ name: "AbortError" });
    const unsubscribed = expect(discardedReader).rejects.toMatchObject({ name: "AbortError" });
    abandoned.abort();
    shared.abort();
    await Promise.all([discarded, unsubscribed]);
    expect(native).toHaveBeenCalledTimes(4);
    finish.slice().forEach((resolve) => resolve("first"));
    await Promise.all(active);
    expect(native).toHaveBeenCalledTimes(5);
    expect(native).toHaveBeenLastCalledWith("action_icon", { uuid: "shared" });
    finish[4]("shared icon");
    await expect(remaining).resolves.toBe("shared icon");
  } finally {
    delete window.deckforge;
  }
});

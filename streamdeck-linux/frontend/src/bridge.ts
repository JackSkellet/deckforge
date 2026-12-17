import type { Snapshot, RecordValue } from "./model";
export interface DesktopBridge {
  request<T = any>(method: string, payload?: unknown): Promise<T>;
  onSnapshot(callback: (snapshot: Snapshot) => void): () => void;
}
declare global {
  interface Window {
    deckforge?: DesktopBridge;
  }
}

// The native worker queue is bounded. Loading every library icon at once can
// crowd out startup/draft requests; keep only four icon reads in flight.
const iconQueues = new WeakMap<DesktopBridge, ReturnType<typeof iconQueue>>();
function iconQueue(bridge: DesktopBridge) {
  let active = 0;
  type Subscriber = { resolve: (value: unknown) => void; reject: (error: unknown) => void };
  type Job = { key: string; method: string; payload: unknown; listeners: Set<Subscriber>; shared?: Promise<unknown> };
  const waiting = new Set<Job>();
  const pending = new Map<string, Job>();
  function drain() {
    for (const job of waiting) {
      if (active === 4) break;
      waiting.delete(job);
      active++;
      void (async () => {
        try {
          const value = await bridge.request(job.method, job.payload);
          for (const listener of job.listeners) listener.resolve(value);
        } catch (error) {
          for (const listener of job.listeners) listener.reject(error);
        } finally {
          pending.delete(job.key);
          active--;
          drain();
        }
      })();
    }
  }
  return (method: string, payload: unknown, signal?: AbortSignal): Promise<unknown> => {
    if (signal?.aborted) return Promise.reject(signal.reason);
    const key = JSON.stringify([method, payload ?? {}]);
    let job = pending.get(key);
    if (!job) {
      job = { key, method, payload, listeners: new Set() };
      pending.set(key, job);
      waiting.add(job);
    }
    const queued = job;
    if (!signal && queued.shared) return queued.shared;
    const result = new Promise((resolve, reject) => {
      const cleanup = () => signal?.removeEventListener("abort", abort);
      const listener: Subscriber = {
        resolve: (value) => { cleanup(); resolve(value); },
        reject: (error) => { cleanup(); reject(error); },
      };
      function abort() {
        queued.listeners.delete(listener);
        if (!queued.listeners.size && waiting.delete(queued)) pending.delete(key);
        listener.reject(signal?.reason);
      }
      queued.listeners.add(listener);
      signal?.addEventListener("abort", abort, { once: true });
    });
    if (!signal) queued.shared = result;
    drain();
    return result;
  };
}

export function request<T = any>(
  method: string,
  payload?: unknown,
  signal?: AbortSignal,
): Promise<T> {
  if (!window.deckforge)
    return Promise.reject(
      new Error(
        "Open Deckforge from the installed desktop application. The native connection is unavailable.",
      ),
    );
  if (
    method === "action_icon" ||
    method === "application_icon" ||
    (method === "icon_packs" &&
      (payload as RecordValue)?.operation === "thumbnail") ||
    (method === "icon_composer" &&
      (payload as RecordValue)?.operation === "asset")
  ) {
    let queue = iconQueues.get(window.deckforge);
    if (!queue) {
      queue = iconQueue(window.deckforge);
      iconQueues.set(window.deckforge, queue);
    }
    return queue(method, payload, signal) as Promise<T>;
  }
  return window.deckforge.request<T>(method, payload);
}
export const command = (payload: RecordValue, capturedDevice?: string) =>
  request("command", scopedCommand(payload, capturedDevice));
export const pick = (kind: string) =>
  request<string | null>("pick_file", { kind });

const globalCommands = new Set([
  "font_preferences",
  "text_typing_setup",
  "text_typing_disable",
  "device_select",
  "smart_preview",
  "device_add",
  "install_plugin",
  "restart_plugin",
  "plugin_applications",
  "plugin_setup",
  "plugin_language",
  "plugin_enabled",
  "uninstall_plugin",
  "plugin_update_apply",
  "plugin_update_cancel",
  "reference_app",
  "mixer_refresh",
  "mixer_config",
  "mixer_control",
  "system_wake",
  "multi_action_feedback",
  "clipboard_restore",
  "soundboard_refresh",
  "soundboard_stop",
]);
/** The caller passes the device captured by its UI event. Never read a mutable current-device global here. */
export function scopedCommand(
  payload: RecordValue,
  capturedDevice?: string,
): RecordValue {
  if (globalCommands.has(payload.command) || !capturedDevice) return payload;
  if (payload.device !== undefined && payload.device !== capturedDevice)
    throw new Error(
      "This command belongs to a different device. Return to its editor and retry.",
    );
  return { ...payload, device: capturedDevice };
}

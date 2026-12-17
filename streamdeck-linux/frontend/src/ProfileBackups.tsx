import { useEffect, useRef, useState } from "react";
import { pick, request } from "./bridge";
import { Modal } from "./Panels";
import { getFormDraft, setFormDraft } from "./transient";

export type BackupReview = {
  review_id?: string;
  path: string;
  sha256: string;
  expected_library: string;
  current_profiles: number;
  profiles: {
    id: string;
    name: string;
    model: string;
    pages: number;
    actions: number;
    warning_count: number;
  }[];
  unavailable_action_uuids: string[];
  devices: {
    device: string;
    name: string | null;
    model: string;
    existing: boolean;
  }[];
};
type AutomaticStatus = {
  preferences: { enabled: boolean; interval_hours: number; retain: number };
  last_success: number | null;
  error: string | null;
  retention_warning: string | null;
  directory: string;
  backups: { path: string; created_at: number; reason: string; profiles: number; bytes: number }[];
};
function AutomaticBackups({ onReview, busy, setBusy }: {
  onReview: (path: string) => void;
  busy: boolean;
  setBusy: (value: boolean) => void;
}) {
  const [status, setStatus] = useState<AutomaticStatus | null>(null);
  const [preferences, setPreferences] = useState<AutomaticStatus["preferences"] | null>(null);
  const [error, setError] = useState("");
  const serial = useRef(0);
  const polling = useRef(false);
  useEffect(() => {
    let active = true;
    let timer: number;
    const refresh = async () => {
      if (!busy && !polling.current) {
        polling.current = true;
        const id = ++serial.current;
        try {
          const value = await request<AutomaticStatus>("profile_backups", { operation: "automatic_status" });
          if (active && id === serial.current && value?.preferences) {
            setStatus(value);
            setPreferences(current => current ?? value.preferences);
          }
        } catch (e) {
          if (active && id === serial.current) setError(String(e));
        } finally {
          polling.current = false;
        }
      }
      if (active) timer = window.setTimeout(() => void refresh(), 2000);
    };
    if (!busy) void refresh();
    return () => { active = false; window.clearTimeout(timer); };
  }, [busy]);
  async function act(operation: "automatic_configure" | "automatic_run") {
    if (busy) return;
    const id = ++serial.current;
    setBusy(true);
    setError("");
    try {
      const value = await request<AutomaticStatus>("profile_backups", { operation, preferences });
      if (id !== serial.current) return;
      setStatus(value);
      if (operation === "automatic_configure") setPreferences(value.preferences);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  if (!status || !preferences) return error ? <p role="alert">{error}</p> : null;
  return <section aria-label="Automatic backups">
    <h3>Automatic backups</h3>
    <p className="hint">Update and new-build startup copies protect saved profiles. Scheduled copies run while Deckforge is open. Unsaved edits are not included.</p>
    <div className="backup-actions">
      <label>Schedule<select aria-label="Backup schedule" disabled={busy} value={preferences.enabled ? preferences.interval_hours : 0}
        onChange={e => setPreferences({ ...preferences, enabled: e.target.value !== "0", interval_hours: Number(e.target.value) || preferences.interval_hours })}>
        <option value="0">Off</option><option value="1">Hourly</option><option value="6">Every 6 hours</option><option value="24">Daily</option><option value="168">Weekly</option>
      </select></label>
      <label>Keep copies<select aria-label="Automatic backup retention" disabled={busy} value={preferences.retain}
        onChange={e => setPreferences({ ...preferences, retain: Number(e.target.value) })}>
        {preferences.retain > 0 && ![5, 10, 20, 50, 100].includes(preferences.retain) && <option value={preferences.retain}>Latest {preferences.retain}</option>}
        <option value="0">All copies</option>{[5, 10, 20, 50, 100].map(count => <option key={count} value={count}>Latest {count}</option>)}
      </select></label>
      <button disabled={busy} onClick={() => void act("automatic_configure")}>Save backup settings</button>
      <button disabled={busy} onClick={() => void act("automatic_run")}>Back up saved profiles now</button>
    </div>
    <p className="hint">Retention runs only after a successful backup. Recovery copies and exported backups outside this folder are kept.</p>
    {status.last_success != null && <p>Last backup: {new Date(status.last_success * 1000).toLocaleString()}</p>}
    {(error || status.error || status.retention_warning) && <p role="alert">{error || status.error || status.retention_warning}</p>}
    <p className="hint" style={{ overflowWrap: "anywhere" }}>{status.directory}</p>
    <ul>{status.backups.slice(0, 20).map(backup => <li key={backup.path}>
      {new Date(backup.created_at * 1000).toLocaleString()} · {backup.reason} · {backup.profiles} profiles{" "}
      <button disabled={busy} onClick={() => onReview(backup.path)}>Review backup</button>
    </li>)}</ul>
    {status.backups.length > 20 && <p className="hint">Showing the latest 20 of {status.backups.length} copies.</p>}
  </section>;
}
export function ProfileBackups({
  onClose,
  onRestored,
  review: incoming,
}: {
  review?: BackupReview | null;
  onClose: () => void;
  onRestored: () => void | Promise<void>;
}) {
  const [review, setReview] = useState<BackupReview | null>(
    () => incoming ?? getFormDraft("profile-backup-review") ?? null,
  );
  const [busy, setBusy] = useState(false);
  const [confirmed, setConfirmed] = useState(false);
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const [done, setDone] = useState(false);
  useEffect(() => {
    setFormDraft("profile-backup-review", review);
  }, [review]);
  useEffect(() => {
    if (incoming) { setReview(incoming); setConfirmed(false); setDone(false); setError(""); setMessage(""); }
  }, [incoming?.review_id]);
  async function cancel(close = false) {
    await run(async () => {
      try {
        if (review?.review_id) await request("profile_backups", { operation: "cancel", review_id: review.review_id });
      } finally {
        setReview(null);
        setFormDraft("profile-backup-review", undefined);
        setConfirmed(false);
        if (close) onClose();
      }
    });
  }
  async function run(work: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError("");
    setMessage("");
    try {
      await work();
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Modal
      title="Profile backups"
      className="backup-dialog"
      wide
      closeDisabled={busy}
      onClose={() => void cancel(true)}
    >
      <p>
        Back up all profiles for every device, including artwork and embedded
        media. Plugin installations and account sessions are kept separately.
      </p>
      <p className="hint">
        Unsaved editor changes are not included. Save your action edits before
        creating a backup.
      </p>
      <div className="backup-actions">
        <button
          type="button"
          disabled={busy}
          onClick={() =>
            void run(async () => {
              const path = await pick("export_backup");
              if (!path) return;
              const result = await request<{
                path: string;
                profiles: number;
                previous_file?: string;
              }>("profile_backups", { operation: "export", path });
              setMessage(
                `Saved ${result.profiles} profiles to ${result.path}${result.previous_file ? `. Previous file retained at ${result.previous_file}` : ""}`,
              );
            })
          }
        >
          Create backup…
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() =>
            void run(async () => {
              const path = await pick("profile_backup");
              if (!path) return;
              const result = await request<BackupReview>("profile_backups", {
                operation: "inspect",
                path,
                review_id: review?.review_id,
              });
              setConfirmed(false);
              setDone(false);
              setReview(result);
            })
          }
        >
          Choose backup to restore…
        </button>
      </div>
      {(!review || done) && <AutomaticBackups busy={busy} setBusy={setBusy} onReview={path => void run(async () => {
        const result = await request<BackupReview>("profile_backups", { operation: "inspect", path, review_id: review?.review_id });
        setConfirmed(false); setDone(false); setReview(result);
      })} />}
      {review && !done && (
        <section aria-label="Restore review">
          <h3>Review replacement</h3>
          <p className="hint" style={{ overflowWrap: "anywhere" }}>
            {review.path}
          </p>
          <p>
            This replaces all {review.current_profiles} current profiles with{" "}
            {review.profiles.length} profiles from the backup. Unsaved action
            drafts and edit history will be cleared. Deckforge creates a
            recovery backup first.
          </p>
          <p className="hint">
            Associated devices missing from the backup receive an empty default
            profile.
          </p>
          <ul>
            {review.profiles.map((p) => (
              <li key={p.id}>
                {p.name} · {p.pages} pages · {p.actions} actions
                {p.warning_count
                  ? ` · ${p.warning_count} compatibility warnings`
                  : ""}
              </li>
            ))}
          </ul>
          {review.devices.some((d) => !d.existing) && (
            <p className="warning">
              Devices absent from this installation are retained offline. Select
              one after restore to copy its profiles to your connected device.
            </p>
          )}
          {review.unavailable_action_uuids.length > 0 && (
            <details>
              <summary>
                {review.unavailable_action_uuids.length} unavailable action
                types
              </summary>
              <p>
                Their settings are retained. Install the matching plugins to use
                them.
              </p>
              <ul>
                {review.unavailable_action_uuids.map((id) => (
                  <li key={id}>{id}</li>
                ))}
              </ul>
            </details>
          )}
          <label>
            <input
              type="checkbox"
              checked={confirmed}
              disabled={busy}
              onChange={(e) => setConfirmed(e.target.checked)}
            />{" "}
            Replace every device's profile library
          </label>
          <div className="backup-actions">
            <button
              type="button"
              disabled={busy || !confirmed}
              onClick={() =>
                void run(async () => {
                  const result = await request<{
                    restored: boolean;
                    recovery: string;
                    refresh_errors: string[];
                  }>("profile_backups", {
                    operation: "restore",
                    review_id: review.review_id,
                    path: review.path,
                    sha256: review.sha256,
                    expected_library: review.expected_library,
                    confirm: true,
                  });
                  setReview(null);
                  setDone(true);
                  setConfirmed(false);
                  await onRestored();
                  setMessage(
                    `Profiles restored. Recovery backup: ${result.recovery}${result.refresh_errors.length ? `. Saved, but some devices need a refresh: ${result.refresh_errors.join("; ")}` : ""}`,
                  );
                })
              }
            >
              {busy ? "Working…" : "Restore profiles"}
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => void cancel()}
            >
              Cancel restore
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                void run(async () => {
                  const current = await request<BackupReview>("profile_backups", {
                    operation: "inspect",
                    path: review.path,
                    review_id: review.review_id,
                  });
                  setReview(current);
                  setConfirmed(false);
                })
              }
            >
              Refresh review
            </button>
          </div>
        </section>
      )}
      {busy && <p role="status">Working on the backup…</p>}
      {message && (
        <p role="status" style={{ overflowWrap: "anywhere" }}>
          {message}
        </p>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </Modal>
  );
}

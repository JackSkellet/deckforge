import { useEffect, useState } from "react";
import { request } from "./bridge";
import type { MarketplaceState } from "./model";

export function Marketplace({ state }: { state: MarketplaceState }) {
  const [error, setError] = useState("");
  const [sending, setSending] = useState(false);
  async function act(action: string) {
    setSending(true);
    setError("");
    try {
      await request("marketplace", { action });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSending(false);
    }
  }
  useEffect(() => {
    if (
      state.authenticated === null &&
      !state.busy &&
      !state.review &&
      !state.pending
    )
      void act("check");
  }, []);
  const busy = state.busy || sending;
  const review = state.review;
  const updates = state.updates;
  async function openProduct(url: string) {
    setError("");
    try {
      await request("open_url", { url });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }
  return (
    <section className="preference-section" aria-label="Elgato Marketplace">
      <h3>Elgato Marketplace</h3>
      <p>
        {state.authenticated === true
          ? `Signed in · ${state.account || "Elgato account"}`
          : state.authenticated === false
            ? "Not signed in"
            : "Session not checked yet"}
      </p>
      <p className="hint">
        Sign in on Elgato's page. Deckforge remembers this session for browser
        installs and checks it before downloading. If it expires, sign in again.
      </p>
      <div className="row">
        <button
          className="primary"
          disabled={busy || !!review}
          onClick={() => void act("login")}
        >
          {state.authenticated
            ? "Open Marketplace sign-in"
            : "Sign in to Marketplace"}
        </button>
        <button disabled={busy || !!review} onClick={() => void act("check")}>
          Check session
        </button>
        <button disabled={busy || !!review} onClick={() => void act("logout")}>
          Sign out on this device
        </button>
      </div>
      <section aria-label="Plugin updates">
        <h4>Plugin updates</h4>
        <p className="hint">
          Check the public catalog using installed plugin IDs. No sign-in is
          needed. Catalog versions can differ from Linux adaptations; packages
          still need compatibility checks and review before replacement.
        </p>
        <button
          disabled={sending || updates?.busy}
          onClick={() => void act("check_updates")}
        >
          {updates?.busy ? "Checking plugin updates…" : "Check plugin updates"}
        </button>
        {updates?.error && (
          <p className="error" role="alert">
            {updates.error}
          </p>
        )}
        {updates?.checked_at && (
          <p className="hint" role="status">
            Versions at last check:{" "}
            {new Date(updates.checked_at * 1000).toLocaleString()}
          </p>
        )}
        {updates?.checked_at && updates.plugins.length === 0 && (
          <p>No installed plugins to check.</p>
        )}
        {updates && updates.plugins.length > 0 && (
          <ul className="marketplace-updates">
            {updates.plugins.map((plugin, index) => (
              <li key={`${plugin.id}:${index}`}>
                <strong>{plugin.name}</strong> · Installed {plugin.version}
                {plugin.latest && ` · Catalog ${plugin.latest}`}
                <p>
                  {(
                    {
                      update_available: "Newer catalog version available",
                      current: "Same catalog version",
                      ahead: "Installed version is newer than the catalog",
                      unknown_version: "Versions cannot be compared",
                      not_listed: "No matching Marketplace listing",
                      error: "Could not check this plugin",
                    } as Record<string, string>
                  )[plugin.status] || "Unknown result"}
                </p>
                {plugin.error && <p className="error">{plugin.error}</p>}
                {plugin.platforms.length > 0 && (
                  <p className="hint">
                    Catalog platforms: {plugin.platforms.join(", ")}
                    {plugin.minimum_app_version &&
                      ` · Stream Deck ${plugin.minimum_app_version}+`}
                  </p>
                )}
                {plugin.url && (
                  <button onClick={() => void openProduct(plugin.url!)}>
                    View {plugin.name} on Marketplace
                  </button>
                )}
              </li>
            ))}
          </ul>
        )}
      </section>
      {state.message && <p role="status">{state.message}</p>}
      {(error || state.error) && (
        <p className="error" role="alert">
          {error || state.error}
        </p>
      )}
      {state.pending && !review && !busy && (
        <button onClick={() => void act("retry")}>
          Retry {state.pending_kind === "icon_pack" ? "icon pack" : "plugin"}{" "}
          install
        </button>
      )}
      {review && (
        <section aria-label={`Review ${review.name} update`}>
          <h4>Update {review.name}</h4>
          <p>
            {review.current_version || "Unknown version"} →{" "}
            {review.new_version || "Unknown version"}
          </p>
          {review.comparison === "downgrade" && (
            <p className="warning">
              This replaces the installed plugin with an older version.
            </p>
          )}
          {review.comparison === "same" && (
            <p className="warning">
              This replaces the installed package with the same version.
            </p>
          )}
          <p className="hint">
            Assignments and settings are retained. The previous version is
            available in Plugins after updating.
          </p>
          {!review.was_enabled && (
            <p className="hint">This plugin will remain disabled.</p>
          )}
          {review.removed_actions.length > 0 && (
            <>
              <p>These actions will become unavailable:</p>
              <ul>
                {review.removed_actions.map((id) => (
                  <li key={id}>{id}</li>
                ))}
              </ul>
            </>
          )}
          <div className="row">
            <button
              className="primary"
              disabled={busy}
              onClick={() => void act("apply")}
            >
              Install update
            </button>
            <button disabled={busy} onClick={() => void act("cancel")}>
              Cancel update
            </button>
          </div>
        </section>
      )}
    </section>
  );
}

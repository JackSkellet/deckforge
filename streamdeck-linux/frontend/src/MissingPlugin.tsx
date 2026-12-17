import { useEffect, useRef, useState } from "react";
import { request } from "./bridge";
import type { MarketplaceUpdates, Slot } from "./model";

type Match = MarketplaceUpdates["plugins"][number];
export function MissingPlugin({
  slot,
  openPlugins,
}: {
  slot: Slot;
  openPlugins: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [match, setMatch] = useState<Match | null>(null);
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  const id =
    typeof slot.raw.Plugin?.UUID === "string" ? slot.raw.Plugin.UUID : "";
  async function find() {
    setBusy(true);
    setError("");
    setMatch(null);
    try {
      const result = await request<Match>("missing_plugin_lookup", {
        context: slot.context,
        uuid: slot.uuid,
      });
      if (mounted.current) setMatch(result);
    } catch (e) {
      if (mounted.current) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (mounted.current) setBusy(false);
    }
  }
  async function open() {
    if (!match?.url) return;
    try {
      await request("open_url", { url: match.url });
    } catch (e) {
      if (mounted.current) setError(e instanceof Error ? e.message : String(e));
    }
  }
  return (
    <section className="warning" aria-label="Missing plugin">
      <p>
        This action is unavailable. Your assignment and settings are preserved.
      </p>
      {id ? (
        <p className="hint">Recorded plugin: {id}</p>
      ) : (
        <p className="hint">
          This action has no recorded plugin ID. Install its plugin from a
          package in Plugins.
        </p>
      )}
      <div className="row">
        {id && (
          <button type="button" disabled={busy} onClick={() => void find()}>
            {busy ? "Finding plugin…" : "Find plugin on Marketplace"}
          </button>
        )}
        <button type="button" onClick={openPlugins}>
          Open Plugins
        </button>
      </div>
      {match && (
        <div role="status">
          {match.status === "not_listed" ? (
            <p>
              No matching Marketplace listing. You can install a local package
              in Plugins.
            </p>
          ) : match.error ? (
            <p className="error">{match.error}</p>
          ) : (
            <>
              <p>
                {match.name} · Catalog version {match.latest}
              </p>
              <p className="hint">
                Catalog platforms:{" "}
                {match.platforms.join(", ") || "Not specified"}. Linux
                compatibility depends on the plugin.
              </p>
              <button type="button" onClick={() => void open()}>
                Open plugin page
              </button>
              <p className="hint">
                Use the product page’s Open in Stream Deck option to install an
                owned plugin. Existing assignments reconnect when the plugin
                provides this action.
              </p>
            </>
          )}
        </div>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}

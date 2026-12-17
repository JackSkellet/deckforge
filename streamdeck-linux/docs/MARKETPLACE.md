# Marketplace sign-in and browser installs

Open **Preferences → Marketplace → Sign in to Marketplace**. Sign in on Elgato's
own page in the separate native window. Deckforge retains that browser session
under the application state's `marketplace/browser` directory. It is separate
from plugin HTML and the user's regular browser. No password field or OAuth
client credential is implemented by Deckforge.

Click **Open in Stream Deck** on a product already available to that account.
The registered `streamdeck://plugins/install/<variant UUID>` and
`streamdeck://icons/install/<variant UUID>` links activate Deckforge and start a
background download. If the session is missing or expired,
the sign-in window opens and the pending request continues after sign-in.
The account must have access to the product; Deckforge does not place orders or
acquire paid products. Use the same account in both browsers.

**Check session** verifies the saved session with Elgato. A saved cookie is not
proof that an account is still authenticated. Elgato controls session expiration
and renewal. **Sign out on this device** deletes Deckforge's isolated session;
it does not sign the user out of their regular browser.

The editor shows progress and actionable errors. A failed request retains the
variant and product kind in memory for **Retry plugin install** or **Retry icon
pack install**. Repeated clicks on that same variant and kind while it is in
progress are coalesced. Other requests wait until the
current request finishes. Pending installs are not saved across app restarts.

Downloaded packages go through the existing archive, manifest and integrity
checks. Protected packages still require the supported local verification
reference described in [Protected packages](PROTECTED_PACKAGES.md). Installation
does not make Windows/macOS-only plugin executables run on Linux.

For a new plugin, validated files are published without overwriting an existing
folder and registered through the existing host lifecycle. An already-installed
version is reported without replacement. A different version uses the existing
managed update preparation and rollback mechanism, with review in Preferences
before replacement. External plugin folders remain user-managed.

Icon products use the inert icon-pack installer rather than the plugin loader.
A new pack becomes available in the Icon library. An existing identity opens the
same version/count replacement review as opening a local icon-pack file. The
download stays in private temporary storage until Apply, Cancel or application
shutdown. A failed Apply retains it for the pending review. Applying keeps the
previous pack in Archived versions; cancelling leaves the installed pack intact.
Another Marketplace installation cannot start while an icon replacement awaits
review. Sign-in/session checking and the download host restrictions are unchanged.

## Session and transfer boundaries

- The account browser has no Deckforge editor or plugin command bridge. Replies require the Marketplace top-level origin and a per-process capability
  supplied only to the top-frame session probe. This prevents an iframe from
  forging a response when WebKit reports the parent page URI. Identity
  provider pages cannot invoke the account-result bridge. HTTPS redirects remain
  available for normal sign-in; external protocols, browser downloads, new
  windows and camera/microphone permissions are blocked in that helper.
- The browser profile is private, mode 0700, and helper-created files use umask
  0077. A file lock prevents concurrent access to the profile. Session cookies
  stay in WebKit; they are never copied into profiles, snapshots or activity logs.
- Only the short-lived signed download link passes through an owned helper pipe.
  Download errors omit URLs. HTTPS download and redirect hosts are restricted to
  the observed Elgato Marketplace/CDN hosts. Transfers have time and size limits,
  and incomplete files are discarded. No account cookies are attached to the
  package transfer. Requests identify the app as `Deckforge/<version>`; the CDN
  rejects requests with no User-Agent even when the signed URL is valid.
- Browser and network work run outside the host lock. Archive staging is also
  outside it. Final registration uses the existing host installation policy.
  Shutting down Deckforge cancels the helper or pending transfer.

## Observed website contract

Verified from Elgato's own website on 13 October 2026:

- `GET https://marketplace.elgato.com/api/auth/session` returns `user: null` for
  a fresh session. Authenticated status is checked through the same endpoint.
- `/auth/login?callbackUrl=%2Faccount%2Fproducts` starts Elgato's own account
  sign-in flow and returns to its site. The website owns session renewal.
- `GET /api/proxy/purchase-link/<variant UUID>` uses the browser's session and
  returns download information including `direct_link`. The site's own download
  button uses this endpoint. Anonymous access returns 401.
- The captured variant `30bbf05a-ee28-45cd-b3a6-b072d3d56351` resolves to
  Twitch Creator Tools through Elgato's public
  `https://mp-gateway.elgato.com/allitems?ids=<variant UUID>` endpoint.

Sources are the public Marketplace bundles
[`9469-9939df46b122b422.js`](https://marketplace.elgato.com/_next/static/chunks/9469-9939df46b122b422.js)
and [`5315-1804d1b80d8901d7.js`](https://marketplace.elgato.com/_next/static/chunks/5315-1804d1b80d8901d7.js).
These are website interfaces, not a promised stable third-party API. Site changes
can require an adapter update. Unknown responses and download hosts fail visibly.

## Validation

Rust tests cover install-route parsing, duplicate requests, private profile
locking, safe logout, bounded transfers, action collisions, new installs,
same-version installs, and reviewed updates preserving disabled state.
Frontend tests exercise the actual session-probe script with session expiry,
denied access, origin isolation and download responses, plus account controls,
retry and update review.

`tests/marketplace_native_interop.py --report <path> --capture <path>` runs the
native Preferences UI and real anonymous session check in a temporary simulated
state. On 13 October 2026, the user signed in and a subsequent native session check
confirmed authentication. After a Deckforge restart, the captured Twitch Creator
Tools link downloaded version 0.5.0.50, passed package verification, installed as
`com.jackstmc.twitch-chat`, and registered its plugin WebSocket. No second sign-in
was needed. This proves that account/session and package path on this host; it
does not prove every Marketplace product or Twitch action works.

The first live download exposed a CDN requirement omitted from the initial
implementation: a valid signed URL returned 403 without a User-Agent and 200
with `Deckforge/0.1.0`. The downloader now sets that header. A transport regression
test fails without it and passes with it.

## Icon handoff evidence, 15 October 2026

Elgato's [icon-pack guide](https://help.elgato.com/hc/en-us/articles/4402426848013-Elgato-Stream-Deck-Using-Icon-packs)
describes opening owned icon products in Stream Deck. Current public website
chunks use the same purchase-link endpoint and consume server-returned
`deep_link`/`direct_link` fields. Static REA inspection of the supplied 7.6 Windows
application establishes `streamdeck://icons/install` in its route registration
table, separately bound from plugin installation. This is static contract
evidence, not a live account download. See
`../evidence/marketplace-icons/findings.md` and its retained REA bundle.

Focused Rust tests verify canonical icon routes, callback isolation, product-kind
coalescing, new icon installation, retained downloads through review, rejection
of plugin archives on the icon route, changed-source rejection, archive retention
and cleanup after Apply/Cancel/shutdown. Existing plugin install/update,
transfer limits, CDN restrictions and browser origin/capability tests pass.
Frontend tests exercise the unchanged account endpoint with synthetic icon
responses and the icon-specific Retry control. Native icon review/window-reopen
checks cover the shared review UI. No live account cookies, orders or entitlements
were changed. Live account-backed icon download acceptance remains unverified.

## Checking installed plugin versions, 16 October 2026

**Preferences → Marketplace → Check plugin updates** queries the public catalog
with installed plugin IDs. No sign-in or account cookie is needed. The result
shows each installed version at the time of the check, the catalog version,
platforms, minimum Stream Deck version and a product-page button. It distinguishes
newer, matching and older catalog versions, uncomparable version strings, missing
listings and lookup failures. Results are in memory and carry a check time; check
again after changing plugins. There is no scheduled background check.

Catalog availability does not prove Linux compatibility. In particular, an
independently adapted plugin can share the upstream UUID while using a different
version scheme. The check never downloads, stages or replaces packages. The
product page's existing install handoff still uses entitlement verification,
Linux entry validation, managed replacement review and rollback. There is no
one-click bulk update or automatic replacement of Linux adaptations.

Current anonymous contract:

- `POST https://mp-gateway.elgato.com/streamdeckid/mapping` with
  `{"streamdeckids":[{"extension":"Plugins","streamdeckid":"com.elgato.obsstudio"}]}`.
  The capitalized extension matters. `collection` entries bind the exact plugin
  ID to `product_id` and `variant_id` UUIDs.
- `GET https://mp-gateway.elgato.com/products/<product UUID>` provides product
  identity, slug and variants. The matched variant's `latest_version_number`
  must identify a `published` version; rejected releases cannot become updates.
- Responses have a 2 MiB limit, requests a 12-second limit and the full check a
  90-second deadline. No redirects are followed. Up to 256 installed plugins are
  checked; repeated product IDs share one detail request. The worker does not
  hold the host lock while contacting the service.

The mapping request/response contract is confirmed by static analysis of the
supplied Elgato 7.6 executable (SHA256
`2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3`).
Native service authentication ownership was not established. Separate anonymous
live requests prove current public accessibility. The public site's product
variant code independently filters releases to `status === "published"`.
Evidence: `target/marketplace-updates/native-reference/findings.md`, retained REA
bundle/snapshot, `mapping-post.json` and the six product-detail responses. These
are observed interfaces, not a vendor stability guarantee.

Focused tests cover exact-ID matching, unknown plugins, duplicate instances,
ambiguous mappings, product/variant identity, unpublished releases, unsafe slugs,
network/schema errors and numeric version normalization. Host tests prove an
empty-inventory check preserves authentication and pending installs. Frontend
tests exercise checking, busy/errors, results, and the product-link bridge without
adding an install shortcut. The explicit live Rust acceptance checks OBS and
Password Generator against the current service. The native acceptance fixture
uses generated idle plugins in private HOME/XDG/Xvfb with absent D-Bus and real
anonymous catalog requests; no user plugin files or account state are used.

## Recovering an unavailable action

Select an unavailable imported action and choose **Find plugin on Marketplace**.
Deckforge uses the action's recorded `Plugin.UUID`, resolves the exact catalog
product and shows its version/platforms with **Open plugin page**. Use the site's
existing Open in Stream Deck handoff for an owned product, or install a local
package from **Open Plugins**. The retained action reconnects when the installed
plugin declares its action UUID; settings and the action's placement are retained.

Lookup is read-only and runs outside both the host lock and the editor request
worker. A stale selection or changed recorded owner invalidates the result. An
already-installed action, or a recorded plugin installed without that action,
redirects the user to plugin status/version checks. Missing identity, missing
listing and network errors are distinct. An action UUID is never shortened to
guess its owning plugin. Older actions without recorded identity still require
manual package selection. No bulk or automatic missing-plugin installation occurs.

New canvas assignments retain their installed plugin's identity. Profile/action
exports preserve existing `Plugin` metadata verbatim and fill absent metadata
only from a supplied installed manifest that explicitly declares the action.
Resource-wrapped exports include ordinary action dependencies as well as actions
with file resources in `RequiredPlugins`. This fixes missing ownership information
for profiles whose actions have no resources; it does not translate platform
executables or guarantee Windows import acceptance.

`tests/native_missing_plugin_interop.py` checks the actual native control against
the anonymous catalog using an imported fixture. It then installs a generated
local Node backend, verifies the original action context and settings in
`willAppear`, sends a key press, and restarts to verify persisted changes and title.
No vendor package is downloaded. Private HOME/XDG/Xvfb and absent D-Bus isolate
user state; this fixture intentionally has public network access for catalog
lookup. Evidence is retained under `target/missing-plugin-recovery/native/`.

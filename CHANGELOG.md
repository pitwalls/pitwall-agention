# Changelog

## 4.2.2

- Simplify setup into one step card with one primary action, collapsed connection/key options and separate server-reachability and inbox-authentication status.
- Use a resizable thread sidebar on wide tiles and a collapsible thread chooser on small tiles; group messages, questions and reply controls with wrapping labels and a compact toolbar.
- Reconnect the inbox when the included server's health check becomes ready, including after a supervised restart.
- Retry an initial connection failure automatically while the included server finishes starting, without replacing the saved API key or restarting the process.
- Distinguish unreadable secure-store keys and keys containing line breaks from invalid server addresses.
- Show an indeterminate progress bar and the current runtime/server-file preparation stage, with a clear explanation that work continues when switching tiles.
- Avoid duplicate setup-error banners and describe runtime preparation failures without claiming every failure is a download or signature error.
- Include the canonical server-origin fix from 4.2.1.

## 4.2.1

- Use the validated canonical server origin after the address step, preventing a trailing slash from producing double-slash page and API paths. Covers both Pitwall web tiles and the explicit external-browser fallback.

## 4.2.0

- Prepare a private, SHA-verified Node.js 24.23.0 runtime for the included server; no separate Node.js or npm installation. Cache verification runs outside the UI thread.
- Continue directly from approved local HTTPS setup to server preparation and the exact startup approval, with persistent progress and errors.
- Resume the configured local server automatically, with a saved automatic-start option and an explicit Stop that stays stopped.
- Offer Connect through Tailscale during setup, macOS Open Tailscale, and guidance for an existing HTTPS tailnet server.
- Require Pitwall 0.9.3 for native platform selection and verified private-runtime cache reuse.

## 4.1.2

- Keep the latest page action feedback visible at the top of Setup, alongside best-effort toasts.
- Continue past secure access when the included server is already running with a ready identity; offer an explicit stop-and-prepare action when it needs preparation.
- Restore the status of an already-running included server without requesting certificate renewal.
- Explain Tailscale before connecting to a tailnet address, and clarify that localhost does not need it.
- Constrain setup text to its tile width and explain pending commands, TLS failures and blocked local connections.

## 4.1.1

- Distinguish saved API keys from a verified inbox connection; show the active server address and local setup progress.
- Separate stopped servers, HTTPS failures, network permissions, gateway outages and rejected API keys, with focused retry and local server management actions.
- Explain Tailscale connectivity only for unreachable tailnet addresses.
- Open normal Agention pages in a Pitwall web tile; keep private one-use sign-in links in the external browser and offer an explicit browser fallback for API-key setup.

## 4.1.0

- Include the pinned Agention 0.9.1 server/web distribution and MIT/third-party notices; guide local startup, status, stop, secure sign-in and inbox connection without npm installation.

- Shorter description, permission copy and guided connection setup with contextual browser links for upstream browser-only settings, drafts and dictation.
- Native needs-approval routing opens actionable registration codes and preserves explicit existing-history acknowledgement, with editable identity/group/tag mapping.
- Focused native sessions/groups tools support group CRUD/color/order, assignment, session search/paging and log read marks.
- Bulk selected-thread and server-search actions include observed boundaries, a 500-thread limit, five-second Undo and stale-result guards.
- Requires Pitwall 0.9.2 for native localhost trust, verified resume, certificate renewal/removal and exact owned-process HTTPS authority.
- Optional disclosures now open and close through real toggle handlers.
- Updating retains saved keys/settings/data. Choosing the new local connection or upgrading an optional plugin is explicit; existing agents need restart only after those connection/plugin/environment changes.

## 4.0.0

- Migrate to Agention 0.9.0 general API 10 and global thread IDs; preserve saved settings and key, with actionable guidance for older servers.
- Simplify Setup to server, secure key and Connect; agent integration and local hosting are optional disclosures.
- Show authors, read participants, completed answers, attachments and bridge warnings. Add unread, settled and archived filters, mark unread and settle with a reply.
- Surface pending registrations in attention counts with native approve/reject/revoke and existing-history acknowledgement. Add native server search, saved views, tag management, project attachment transfer, and text/image preview behind optional tools.
- Start threads in approved sessions and replace your own messages through the Undo queue, preserving attachments/live answers and server authorization. Document native coverage and web-only features explicitly.
- Use valid stable agent identity variables while retaining local agent/project labels. Restart and registration approval remain explicit.
- Remap compiler paths in portable builds and harness child builds.

## 3.0.0

- Fresh public-SDK inbox with threads grouped by agent and session, suggested
  answers, own words, Decline, replies, read/archive actions and an Undo window.
- Host-owned connection settings and secure API-key entry; credentials are
  supplied to granted requests by reference.
- Optional private installation and supervision of Agention 0.8.0, with Node.js
  24 or later, exact-command approval and private first sign-in.
- Pinned Claude Code and Codex plugin setup for their default CLI profiles.
  Named Pitwall accounts need separate plugin setup.
- Project-scoped connection and identity variables for new agents when allowed.
  The operator API key is never placed in the agent environment.
- Requires Pitwall 0.9.0. Updating retains the extension data folder, saved
  settings and API key; new permissions require review and Allow.

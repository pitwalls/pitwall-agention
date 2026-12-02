# Agention compatibility — 4.1.0

This page describes **4.1.0**. Rows marked **Added in 4.1** are not part of
[published 4.0](https://github.com/pitwalls/pitwall-agention/blob/v4.0.0/docs/upstream-compatibility.md).
The 4.0 package and its signed bytes remain unchanged.

Audited against upstream **v0.9.0**, commit
`bd09e36c4dc66d2efc091b8686c6e7d0391bd6e6`, released December 1, 2026.
The [release notes](https://github.com/WayfarerLabs/agention/releases/tag/v0.9.0),
[general API guide](https://github.com/WayfarerLabs/agention/blob/bd09e36c4dc66d2efc091b8686c6e7d0391bd6e6/docs/operator-api.md)
and [server-generated OpenAPI](https://github.com/WayfarerLabs/agention/blob/bd09e36c4dc66d2efc091b8686c6e7d0391bd6e6/docs/api/openapi.json)
are the authority for this comparison.

## Required protocol migration

Agention 0.9 removes the agent API and every `/api/operator` route. Extension
3.0.0 cannot connect to it. Extensions 4.0.0 and 4.1.0 use `/api/` and sends
`Agention-API: 10` on every authenticated request. Threads use their global
`id` and `/api/t/<id>`, retaining agent/session only for grouping and matching.
Missing keys make no authenticated request. Old servers, incompatible API
versions, expired keys, missing scopes and network refusals have distinct states.

Extension 4.1 requires Pitwall 0.9.2 or later for native local HTTPS provisioning.
The included server and optional plugin installation pin upstream 0.9.1.
The 0.9.1 patch, commit `ac6e07cec7bab8dab8f71dcb5daa17c4fbab8f3d`,
was re-audited December 2. It retains API 10, bridge/CLI/origin/auth contracts
and fixes removed voice-key erasure plus web unread/picker/snapshot bugs.
The bundled distribution includes those fixes; existing API 10 servers remain compatible.
Existing sessions need restart only after changing their plugin/environment;
updating 4.0 to 4.1 alone does not require a restart.
The stable `pitwall` agent namespace and each Pitwall agent's persistent ID as
its session avoid invalid names from project folders containing capitals or spaces.
The native inbox maps sessions back to the friendly Pitwall agent and project.
Named CLI profiles need their own plugin installation; the public SDK does not
expose account home directories to the extension.

## Feature coverage

| Upstream capability | Extension behavior |
| --- | --- |
| Thread list, session grouping and long polling | Native list with cursor pagination and one outstanding wait; stable session IDs match local agents. |
| Suggested answers, multiple choices, own words and decline | Native controls, five-second Undo, original request IDs preserved on retry. |
| Thread creation, replies and completed question history | Native new-thread composer for approved sessions, reply composer and read-only answers/withdrawals retained in the timeline. |
| Editing messages | Native replacement composer with Undo; preserves live answers, attachments and links. The server verifies authorship and rejects another person’s message. |
| Read/unread/archive marks | Native actions through messages actually loaded; open questions must be resolved before archiving. |
| Settled threads | Native status and settle-with-reply after open questions are resolved. |
| Participants, authorship and credential method | Read marks and message author/method shown with the thread. |
| Session status and bridge compatibility | Native status with plugin/server upgrade guidance when the bridge is behind or refused. |
| Simple inbox filtering | Native title/agent filtering and Inbox, Needs answer, Unread, Settled and Archived views. |
| Full-text search and priority/effort/PR/branch filters | Optional native server search with repeated array parameters; additional status, impact, agent/session/topic, group, draft-presence and read filters stay under More filters. |
| Saved views | Native list/apply/create/rename/replace/remove; needs saved-views:read/write. |
| Tags | Native create/rename/color/remove and replacement of session/agent tag sets; needs sessions:write for changes. |
| Attachments | Native metadata, project-file upload, text/image preview and new-file download to the project; explicit file grants and min(server limit, SDK 8 MiB). Text previews show first 64 KiB. Arbitrary local file selection, streaming and larger files use the web UI because the public SDK exposes project-relative byte operations only. |
| Registration approval | Native paginated list, approve/reject/revoke. Compare the code; existing-session approval requires an explicit whole-history acknowledgement. Decisions need sessions:approve. |
| Session groups — Added in 4.1 | Native creation, rename, color, full-order reordering, removal and session assignment/unassignment. sessions:read loads the whole group order; sessions:write changes it. Tag truncation does not make groups partial. |
| Session logs — Added in 4.1 | Native paginated log with observed read-through marking, friendly local agent labels and bounded native pages. Newer updates remain unread until loaded. |
| Registration mapping — Added in 4.1 | Native choice of agent/session names plus optional group/tags. Existing-history acknowledgement resets when identity changes. Group/tag changes additionally need sessions:write. |
| Bulk thread actions — Added in 4.1 | Native selection or all server-search matches, read/unread/archive/decline-and-archive, five-second Undo and maximum 500 threads. Matching actions carry the server as_of/expected guard; selected actions retain their observed through values. Refusals and uncertain outcomes are not automatically replayed. |
| Agent-owned status/topic writes | Upstream only allows the requesting session’s signed credential to report status or set topics; an operator API key or browser session cannot do so. Read-only status/topic data remains visible. |
| Bundled local server — Added in 4.1 | Exact pinned upstream distribution, native current-user localhost trust approval, Node 24 check, managed TLS start/stop/status, private first-sign-in and explicit official add-passkey recovery. Private CA/server keys remain host-owned. Linux/independent browser trust stores stay visibly unsupported with an existing HTTPS alternative. |
| API keys, passkeys, Settings, device push notifications, dictation and server drafts | Upstream explicitly forbids API-key calls for these operations. Use the signed-in Agention web UI; the extension never attempts to bypass that boundary. |
| Local server setup | **Added in 4.1:** bundled pinned server/web distribution, verified private materialization, guided Node 24/start/status/stop/sign-in flow. No npm runtime install. Exact-command approvals and first-operator guard remain explicit. |
| CLI plugin setup | Optional, pinned Claude Code/Codex default-profile install/check/remove. New environment values apply only to newly started agents. |

**Coverage is explicit, not a claim that every web feature is reimplemented.**
The native path covers the attention inbox and its normal answer/reply loop;
**Open Agention** retains access to the full upstream experience.

## Onboarding

The first screen asks for the server address and secure API key, followed by
**Connect**. Once connected, **Open inbox** is the primary action. Local server
and agent-plugin administration are optional sections; they do not occupy the
initial connection form. Permissions and actionable connection failures remain
visible. A browser link requires its own host grant.

Existing settings and the secure key retain their names and storage. A major
version marks the server/API/plugin upgrade requirement. Update the server and
plugins together; Agention's own database migration and backup requirements
still apply to an existing self-hosted installation.

## Validation

The fake API requires the version header on every request and rejects retired
operator routes. Tests cover global IDs, old-server negotiation, scoped keys,
connection invalidation, registration history acknowledgement, search serialization,
saved views, project transfer grants, Undo/idempotency, and server refusal of a
foreign message replacement. No tests read a real key or contact a live inbox.

## Browser authentication boundary

The authoritative v0.9 policy is `apps/server/src/policy.ts`; generated OpenAPI
security labels alone do not grant these operations. API keys receive 404 for
keys, passkeys, Settings, transcriptions, notifications and drafts regardless of
scopes. The browser mount `/api/web` rejects Authorization headers, uses a Secure
HttpOnly SameSite=Strict session cookie, and requires exact Origin plus CSRF for
mutations. Sensitive key/passkey/device/voice mutations need a recent (under ten
minutes) user-verifying passkey sign-in. This extension uses contextual browser
links and never copies browser cookies or bypasses that policy.

Verified web routes: `/settings/api-keys`, `/settings/passkeys`, `/settings/voice`,
`/settings/notifications`, `/settings/storage`, `/sessions`,
`/sessions/<agent>/<session>` and `/t/<id>`. No API authentication expansion or
agent plugin/environment change is part of 4.1.

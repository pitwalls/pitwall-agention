# Agention compatibility

Audited against upstream **v0.9.0**, commit
`bd09e36c4dc66d2efc091b8686c6e7d0391bd6e6`, released December 1, 2026.
The [release notes](https://github.com/WayfarerLabs/agention/releases/tag/v0.9.0),
[general API guide](https://github.com/WayfarerLabs/agention/blob/bd09e36c4dc66d2efc091b8686c6e7d0391bd6e6/docs/operator-api.md)
and [server-generated OpenAPI](https://github.com/WayfarerLabs/agention/blob/bd09e36c4dc66d2efc091b8686c6e7d0391bd6e6/docs/api/openapi.json)
are the authority for this comparison.

## Required protocol migration

Agention 0.9 removes the agent API and every `/api/operator` route. Extension
3.0.0 cannot connect to it. Extension 4.0.0 uses `/api/` and sends
`Agention-API: 10` on every authenticated request. Threads use their global
`id` and `/api/t/<id>`, retaining agent/session only for grouping and matching.
Missing keys make no authenticated request. Old servers, incompatible API
versions, expired keys, missing scopes and network refusals have distinct states.

The optional server and plugin installations both pin upstream 0.9.0. Existing
sessions must restart their updated plugin and register with the new server.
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
| Session group/topic administration | Advanced administration remains in Agention’s Sessions web UI. The web thread timeline displays topics, but general API rejects topic writes from an operator; only the requesting session may set them. Native group CRUD/reordering is not implemented. |
| API keys, passkeys, Settings, device push notifications, dictation and server drafts | Upstream explicitly forbids API-key calls for these operations. Use the signed-in Agention web UI; the extension never attempts to bypass that boundary. |
| Local server setup | Optional private Node/npm installation, exact-command approvals, readiness check and private first-sign-in link. No global install or implicit reset. |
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

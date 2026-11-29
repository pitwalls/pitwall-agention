# Agention

Your agents’ threads and questions in one Pitwall tile. Threads are grouped
by agent and session. Pick suggested answers, write your own words, decline,
or reply to the thread; every send has a five second Undo window. Mark read
and Archive apply only through messages the tile has loaded.

Agention extension **3.0.0** requires **Pitwall 0.9.0 or later**. Its optional
server and agent-plugin installation is pinned to **Agention 0.8.0**.

![Inbox, dark](screenshots/inbox-dark.png)
![Inbox, light](screenshots/inbox-light.png)

The inbox connects to the server’s operator v1 API. Its operator API key needs
`threads:read`, `threads:write`, and `sessions:read`. Pitwall keeps the key in
its secure store and adds it to requests by reference; the tile never reads it.
A missing, revoked, expired or insufficiently scoped key shows a setup message.

Allow network access to your server and agent access for counts and questions
beside the matching agent. Matching uses the session’s stable agent ID, never
its display name. Allow the shortcut permission to open the inbox with ⌘⇧U.
The toolbar count shows open asks. One long poll follows the server cursor;
connection failures retry with backoff and rate limits respect `Retry-After`.
Failed message sends keep their original request IDs when retried.

## Updating from 2.0.0

Review the new **Programs**, **agent environment variables**, and browser-link
permissions before updating. Your extension data folder, saved server address
and operator API key are kept. New permissions wait for Allow; each native
command also asks for its exact approval. Review shows these changes before
Update replaces the installed copy, which is retained for Go back.

Servers you run separately remain yours to manage. If 2.0.0 managed your local
server, Update stops it and keeps its data; allow Programs and start it from
Setup when ready. The local-server and agent-plugin controls below are optional.
Restart existing agents after changing their plugin or environment so that they
load the new setup.

## Develop

This extension was generated fresh from the checkout root with
`pitwall extension new extensions/agention --template list --sdk . --no-skill`,
then implemented against the public SDK and
[Agention 0.8.0’s operator API](https://github.com/WayfarerLabs/agention/blob/v0.8.0/docs/operator-api.md).
No adapter or previous tile source was reused.

```sh
cargo test                         # neutral in-memory API; no real server
cargo build --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/agention.wasm tile.wasm
pitwall extension check .           # offline manifest/component checks
```

`src/model.rs` holds the subset of the operator v1 schema used here;
`src/lib.rs` contains the inbox and request controller. `tests/fake/` models
the API’s authentication, message IDs, seen cursors and read/archive marks.
Tests use the public harness and virtual clock, with no sockets or keychain.

## Connect a server

Open **Set up** from the inbox. Enter your server address in the host-owned
Server address field. Network access must also be allowed in Permissions;
changing the address preserves an explicit refusal.

Use **Open server** to sign in in your browser (allow the separate browser-link
permission first), then open **Settings → API keys** and create an operator
key with `threads:read`, `threads:write` and `sessions:read`. Paste it into
the secure field. Pitwall saves it in the system secure store without sending
its value to this extension. **Check connection** checks the public operator
API versions, then authenticates to load the inbox. Setup shows Connected or
a reason to fix, including an unsupported server or a missing/revoked key.

Changing the address or replacing/removing the key invalidates old replies.
Removing a key clears the inbox’s questions and counts. Local server and agent
plugin controls are described below.

![Connected Setup, dark](screenshots/setup-dark.png)
![Connected Setup, light](screenshots/setup-light.png)

`test/app.json` uses independent Setup cases against a neutral loopback fake.
The generic shipped-extension app test captures unset, saved and failing
states in dark and light with `PITWALL_TILE_SHOTS=<output-folder>`; it never
opens a visible app window or reads the real user’s server/keychain.

### Agent plugins

These controls manage the default Claude Code and Codex profiles. Named Pitwall
accounts have separate configuration folders and need their own plugin setup.
The environment permission supplies connection and identity variables to new
agents; it does not install plugins into every account.

Setup checks Claude Code and Codex through their documented `plugin list --json`
commands. Install pins Agention's marketplace to **v0.8.0**, then installs
`agention@agention`. If the plugin is already detected, Install replaces that
marketplace first. **Replace marketplace and install** also handles a marketplace
left at another release without an installed plugin; it removes the marketplace's
installed plugins before adding the pinned source. Remove uninstalls the plugin
through its CLI. Every exact line needs Pitwall's Programs approval, and a denied
or failed line stops the sequence. No shell or provider configuration-file editing
is involved.

The plugin commands follow [Agention 0.8.0's operator guide](https://github.com/WayfarerLabs/agention/blob/v0.8.0/docs/operator-guide.md),
with plugin-list schemas from [Claude Code's command reference](https://code.claude.com/docs/en/plugins/cli-reference)
and [Codex's CLI implementation](https://github.com/openai/codex/blob/main/codex-rs/cli/src/plugin_cmd.rs).
An absent CLI or unsupported list format produces a useful state instead of
claiming the plugin is installed.

With **agent environment variables** allowed, newly started agents in enabled
projects receive `AGENTION_URL` from the server setting, `AGENTWORKS_AGENT` from
the project's folder name and `AGENTWORKS_SESSION` from their stable session ID.
The operator API key is never part of this environment. Existing sessions keep
their environment and loaded plugin until restarted. Plugin setup does not enable
agent queues or send prompts to agents.

### Optional local server

The local server controls follow [Agention 0.8.0’s CLI contract](https://github.com/WayfarerLabs/agention/blob/v0.8.0/docs/operator-guide.md).
Allow Programs, then check Node.js **24 or later** and npm. **Install server**
installs exactly `@wayfarerlabs/agention@0.8.0` under the extension’s private
`server/` prefix, checks its version, and waits for an explicit **Start server**.
It never installs globally. Every resolved native command has its own approval;
a denied or failed step stops the sequence.

Set **Server address** to the public HTTPS domain used for passkeys, and the
local listener to a loopback IP and port (default `127.0.0.1:8080`). Publish that
listener through your reverse proxy or Tailscale Serve. Readiness checks use the
public `/api/web/session` endpoint: the upstream server validates the public Host
header, so merely answering on localhost does not establish readiness.

Programs supervises the process and retries crashes after 1, 5 and 30 seconds.
An explicit start is remembered in private storage and resumes when the extension
is enabled again with Programs allowed. **Stop server** clears that choice. Off,
permission revocation, update, removal and quitting Pitwall stop managed processes.
If the listener already belongs to another process, Setup reports **Running
elsewhere**; **Stop monitoring** leaves that process alone. First sign-in is
unavailable for an external process.

For a server started here without an operator, **Open first sign-in** runs the
private-output passkey command and opens the expected one-time URL directly in
your browser. The URL never enters tile state, rendering, saved data or Pitwall’s
Log. The separate browser permission is required. The command includes the
upstream first-operator guard, so an existing operator’s passkeys and API keys
cannot be replaced by this flow. Finish sign-in and create the operator API key
in the browser, then save it in the secure field above.

The upstream database remains `agention.db` in the extension data folder;
installation uses its separate `server/` prefix. Tests use fake Programs outputs
and a virtual clock for install, denial, version checks, supervision, external
listeners, resume and private sign-in. They run no Node/npm or real server.

## Standalone development and releases

This source repository is `pitwalls/pitwall-agention`. The SDK, test harness and
offline checker share the exact commit in `.pitwall-sdk-rev`; keep `Cargo.lock`
committed after resolving that pin. Install the checker with:

```sh
cargo install --locked --git https://github.com/pitwalls/pitwall --rev "$(cat .pitwall-sdk-rev)" pitwall-cli
python3 scripts/build-component.py
python3 scripts/check-deps.py
pitwall-cli extension check . --human
```

The manual package workflow produces an unsigned `.pwtile`, SHA-256 and source/SDK
commit records. An operator downloads and checks it, signs it locally with
`pitwall-cli extension sign <file.pwtile> --key <private-key>`, and releases the
package and `.pwsig` together. Never add private keys or passwords to this repo.
Use `pitwall-cli extension publish` only after the release exists. Existing
screenshots and the Apache-2.0 license ship with the package; C4’s Inter font
license stays beside its source build fonts, which never enter the package.

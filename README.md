# Agention

Your agents’ questions, comments and replies in one Pitwall tile. Pick suggested
answers, write your own, decline, or reply; sends have a five second Undo window.
Start new threads in approved sessions and edit your own messages through the
same Undo window; the server verifies authorship. Replacements retain live
answers, file references and links. Threads show authors, read participants,
answer history and attachment links.
Filter titles or agents, switch between unread, pending, settled and archived
threads, mark read/unread, and settle a thread with a reply.

Extension **4.0.0** requires **Pitwall 0.9.0 or later** and **Agention 0.9.0
with general API 10**. The optional server and agent plugins are pinned to 0.9.0.
See the [upstream compatibility matrix](https://github.com/pitwalls/pitwall-agention/blob/main/docs/upstream-compatibility.md) for tested
native coverage and features that open in Agention’s web UI. Native tools include message search and filters, saved views, tags, registration
approval/rejection/revocation, and bounded project-file transfers.

![Inbox, dark](screenshots/inbox-dark.png)

## Connect

1. Open Setup and enter your existing Agention server address.
2. Open the server, sign in, and create a key in Settings → API keys with
   `threads:read`, `threads:write` and `sessions:read`.
3. Paste it into the secure key field and select Connect, then Open inbox.

Pitwall stores the key in its secure store and supplies it by reference; this
extension never reads its value. Network and browser permissions remain explicit.
Optional agent integration and local server installation are collapsed below
the connection form. Each native command still needs its own approval.

Pending registrations and refused bridges show an attention count. Approve,
reject or revoke registration in the optional tools panel, or open the Sessions
page. Registration decisions need `sessions:approve`; tags need `sessions:write`,
and saved views need `saved-views:read` / `saved-views:write`. These scopes are
optional for connecting the inbox. Passkey and API-key management, push, transcription
and server drafts remain in the web UI. Upload files from project-relative paths with `files.read`, preview text/images
natively, or save new project files with `files.write`. Transfers are bounded by
the smaller of the server’s limit and 8 MiB; text previews show the first 64 KiB.
Other folders and larger files open in the full web thread. The SDK has no
arbitrary file picker or streaming transfer API. Existing downloads are never
overwritten. Image preview cache is removed on connection/key changes.

## Updating from 3.0.0

The old operator API was removed upstream. Upgrade the server and plugins to
Agention 0.9.0 before connecting this major release. Older servers show an
explicit upgrade message. Saved server settings, secure key and extension data
are retained; your existing key needs the scopes above. Local server data stays
in the extension’s private folder. Review permissions and native commands.

New agent registrations use namespace `pitwall` and the stable Pitwall agent ID.
The inbox displays the matching local agent name and project. Existing agents
keep their old environment until restarted; approve registrations in the optional Tools panel with a `sessions:approve`
key, or in the web UI. No running agents or provider configuration are changed automatically.

## Develop

The public SDK and harness share the exact revision in `.pitwall-sdk-rev`.
Requests use general API 10 and global thread IDs. Tests run the actual component
against a neutral in-memory API with a virtual clock, without sockets, real
credentials or native programs. Compiler paths are remapped for portable builds.

```sh
python3 scripts/build-component.py
python3 scripts/cargo.py test --locked --all-features
python3 scripts/check-deps.py
pitwall-cli extension check . --human
```

### Agent plugins

These controls manage the default Claude Code and Codex profiles. Named Pitwall
profiles have separate configuration folders and need their own plugin setup.
The environment permission supplies connection and identity variables to new
agents; it does not install plugins into every profile.

Setup checks Claude Code and Codex through their documented `plugin list --json`
commands. Install pins Agention's marketplace to **v0.9.0**, then installs
`agention@agention`. If the plugin is already detected, Install replaces that
marketplace first. **Replace marketplace and install** also handles a marketplace
left at another release without an installed plugin; it removes the marketplace's
installed plugins before adding the pinned source. Remove uninstalls the plugin
through its CLI. Every exact line needs Pitwall's Programs approval, and a denied
or failed line stops the sequence. No shell or provider configuration-file editing
is involved.

The plugin commands follow [Agention 0.9.0's operator guide](https://github.com/WayfarerLabs/agention/blob/v0.9.0/docs/operator-guide.md),
with plugin-list schemas from [Claude Code's command reference](https://code.claude.com/docs/en/plugins/cli-reference)
and [Codex's CLI implementation](https://github.com/openai/codex/blob/main/codex-rs/cli/src/plugin_cmd.rs).
An absent CLI or unsupported list format produces a useful state instead of
claiming the plugin is installed.

With **agent environment variables** allowed, newly started agents in enabled
projects receive `AGENTION_URL` from the server setting, `AGENTION_AGENT` from
the stable namespace `pitwall` and `AGENTION_SESSION` from their stable Pitwall agent ID.
The operator API key is never part of this environment. Existing sessions keep
their environment and loaded plugin until restarted. Plugin setup does not enable
agent queues or send prompts to agents.

### Optional local server

The local server controls follow [Agention 0.9.0’s CLI contract](https://github.com/WayfarerLabs/agention/blob/v0.9.0/docs/operator-guide.md).
Allow Programs, then check Node.js **24 or later** and npm. **Install server**
installs exactly `@wayfarerlabs/agention@0.9.0` under the extension’s private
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
Use `pitwall-cli extension publish` only after the release exists. The Apache-2.0 license ships with the package.

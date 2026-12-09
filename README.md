# Agention

Your agents’ questions, comments and replies in one Pitwall tile. Pick suggested
answers, write your own, decline, or reply. Ordinary messages, answers and new
threads send immediately by default, with progress while the request is in flight.
Bulk actions and edits keep a five-second Undo window; the server verifies
authorship. Replacements retain live
answers, file references and links. Threads show authors, read participants,
answer history and attachment links.
Filter titles or agents, switch between unread, pending, settled and archived
threads, mark read/unread, and settle a thread with a reply. The unread total
refreshes after confirmed actions even while another list request is pending;
older attention responses cannot overwrite the latest total.

Extension **4.2.4** requires **Pitwall 0.9.3 or later** and **Agention 0.9.0
with general API 10**. The included server and optional agent plugins are pinned to 0.9.1.
See the [upstream compatibility matrix](https://github.com/pitwalls/pitwall-agention/blob/main/docs/upstream-compatibility.md) for tested
native coverage and features that open in Agention’s web UI. Native tools include message search and filters, saved views, tags, registration
approval/rejection/revocation, and bounded project-file transfers.

![Inbox, dark](screenshots/inbox-dark.png)

## Connect

Setup guides one step at a time. Choose **Set up on this computer** to use the
included server, or **Use an existing server** to enter your server address.
Local setup prepares HTTPS, downloads a private, verified Node.js runtime, starts
the included server through Pitwall's approved Programs flow, and guides browser
sign-in. No Node.js or npm installation is needed. **Connect through Tailscale**
is a separate setup choice for an existing HTTPS tailnet server; on macOS,
**Open Tailscale** launches the installed app. Create an operator
API key on that server with `threads:read`, `threads:write` and `sessions:read`,
then paste it into the secure field and connect.

A connected Setup shows **Open inbox** and **Change connection**. Optional agent
integration and account settings appear afterward. Pitwall stores the key in its
secure store and supplies it by reference; the extension never reads its value.
Normal web pages open in a Pitwall web tile. API-key setup also offers an
explicit **Open in browser** fallback. Private one-use passkey sign-in links
open only in the external browser. Page/browser grants and each exact native
command remain explicit.

**API key saved** means the key is stored, not that the connection succeeded.
A connection error explains whether the local server needs starting, HTTPS
needs attention, network access was denied, or the gateway cannot reach the
server. **Retry connection** checks again without replacing the key or starting
a process. **Manage local server** opens the relevant setup step. A `.ts.net`
address explains how to connect Tailscale before the first connection attempt;
localhost explicitly needs no Tailscale. The latest page action feedback stays
visible at the top of Setup, even when toast notifications are rate limited.
Returning to secure access while the included server is running offers Continue
when ready, or an explicit Stop server and prepare action when needed.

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

## Updating from 4.0.0

Your server address, secure key and extension data are retained. Agent identity
variables and the pinned plugin are unchanged; this update does not need a
plugin reinstall or agent restart. Connection management needs optional
`sessions:write`, and registration decisions need `sessions:approve`.

Use **Manage sessions and groups** for group creation, naming, colors, ordering,
session assignment and session logs. The attention banner opens native pending
registrations directly. You can choose a registration’s agent/session, group and
tags; granting existing history still requires an explicit acknowledgement.

Bulk tools can mark selected threads or all server-search matches read/unread,
or archive them with or without declining open questions. Actions keep their
observed message/snapshot boundary, allow five-second Undo, and support at most
500 threads. Changed result counts are refused instead of retried.

Passkeys, API keys, voice/dictation, notifications, server settings and server
saved drafts remain in the authenticated browser because upstream excludes API
keys. Contextual buttons open the exact settings, session or thread page.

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

Setup checks Claude Code with `plugin list --json` and Codex with
`plugin list --marketplace agention --json`, avoiding unrelated marketplace lookups.
Checks time out after 20 seconds of execution; install steps allow 120 seconds. Install pins Agention's marketplace to **v0.9.1**, then installs
`agention@agention`. If the plugin is already detected, Install replaces that
marketplace first. **Replace marketplace and install** also handles a marketplace
left at another release without an installed plugin; it removes the marketplace's
installed plugins before adding the pinned source. Remove uninstalls the plugin
through its CLI. Every exact line needs Pitwall's Programs approval, and a denied
or failed line stops the sequence. No shell or provider configuration-file editing
is involved. Each step shows progress while it waits for approval or runs.
A failure shows an error toast and a persistent explanation with a retry action
for that step. After installing, Setup checks the actual version and enabled
state before showing **Plugin ready**. Restart and resume existing agents to
load it, then approve their connection requests in the inbox. Plugin readiness
alone does not verify a live agent connection.

Inbox connection checks show progress and only toast success after the attention,
threads and sessions APIs are readable. Repeated background errors keep their
inline explanation without repeating the same toast on every retry.

The plugin commands follow [Agention 0.9.1's operator guide](https://github.com/WayfarerLabs/agention/blob/v0.9.1/docs/operator-guide.md),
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

### Included local server

The package includes the exact published **@wayfarerlabs/agention 0.9.1** server
and web UI, embedded in the component. It downloads no server package at runtime
and runs no npm command. A private **Node.js 24.23.0** runtime is downloaded once
for your platform, with both download and executable hashes pinned in the signed
extension. It is reused after verification on later starts; no system Node.js or
npm installation is needed. The runtime download requires internet access the
first time. Supported targets are macOS, Linux and Windows on x86-64 and ARM64.
The [vendoring receipt](https://github.com/pitwalls/pitwall-agention/blob/main/vendor/agention-server.json)
records the published archive and every member hash. `NOTICE` retains the upstream
MIT license and third-party notices. Reproduce the pinned import with
`python3 scripts/vendor-server.py`.

**Set up on this computer** continues from approved HTTPS preparation to runtime
preparation and the server start request, without a second Start click. The 19
server distribution files live in the extension's private
`files/server/agention-0.9.1/` directory; the runtime lives in its private `bin/`
directory. Files are prepared only while stopped. Each exact native command
still needs Programs approval. Denied or failed preparation stays visible with
an explanation. Database and secure key are preserved. The runtime receipt and
licenses are in `vendor/node-runtime.json` and `vendor/node-*-LICENSE.txt`;
`python3 scripts/prepare-node-runtime.py --help` describes reproducible asset
preparation from SHA-pinned official Node.js archives.

The upstream [origin contract](https://github.com/WayfarerLabs/agention/blob/v0.9.0/packages/api/src/origin.ts)
requires HTTPS, including for local passkeys. `https://localhost:8443` is valid
with a trusted certificate; plain HTTP and IP origins are not. A public domain
is optional. Readiness checks use public `/api/web/session` without cookies or
an API key. **Set up on this computer** guides you through native localhost trust,
starting the included server, browser sign-in and saving the API key. You do not
enter certificate paths or install a server package. Pitwall asks before changing
your current-user certificate trust; private keys never enter the extension.

macOS user Keychain and Windows current-user Root trust are supported. Unsupported
browser stores (including the current Linux backend) keep setup visibly unfinished
with an existing HTTPS server alternative. Browser-specific independent certificate
stores may need their own operator-managed trust. Normal chain/hostname checks
remain enabled, and extension HTTP trust belongs only to the owned running server
at its exact localhost port. Manage → Programs includes **Remove local HTTPS trust**;
that removes the exact CA/private identity while keeping the database and saved keys.

Existing connections are retained separately when selecting the local server. The
new local connection starts without the old server's key. New local agents inherit
the reviewed public CA only after agent integration is allowed; existing profile
certificate roots are kept, and existing agents need a restart after changing this
connection or certificate environment.

Programs supervises the process and retries crashes. **Start automatically with
Agention** is enabled by default and remembered in private storage; a configured
local server resumes when the extension is enabled with Programs allowed.
Disabling that option prevents automatic startup. **Stop server** is respected
until you explicitly start again. Permission revocation, disabling/removal and quitting Pitwall
stop managed processes. An occupied listener is reported as **Running elsewhere**;
**Stop monitoring** leaves that external process alone, and local first-sign-in
commands cannot issue credentials for it.

For a server started here without an operator, **Set up first sign-in** uses the
official private-output passkey-link command and opens its expected one-use URL
directly in the browser. That URL is never rendered, stored or logged. The
upstream first-operator guard prevents replacing an existing operator. API keys
are created through authenticated browser settings; upstream provides no API-key
bootstrap CLI. The extension never reads the credential database. If a preserved
operator's passkeys belong to a previous server address, **Cannot sign in at this
local address?** offers the official local add-passkey command with exact native
approval. It preserves existing passkeys and API keys and opens the one-use link
privately; it is available only for this extension's owned local server.

The upstream database remains `agention.db` in the extension data folder, outside
the versioned distribution. Runtime tests use fake Programs and isolated storage,
with no Node process, real browser or production credentials.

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
Use `pitwall-cli extension publish` only after the release exists. The Apache-2.0 extension license and bundled server MIT/third-party NOTICE ship with the package.


Native dark/light screenshots use isolated fake API fixtures. From the source checkout, reproduce them on
macOS with `python3 scripts/native-screenshots.py --pitwall /path/to/pitwall`.
This creates a temporary SDK-pinned host checkout and never changes live accounts,
OS trust, installed extensions or agent/plugin configuration.


Agent logos appear in plugin setup, inbox session headings, message authors,
participants and connection management. Local session IDs resolve to the actual
Pitwall agent kind; unknown tools use a neutral terminal icon.

Messages send immediately by default. In **Connection and settings → Message
sending**, enable **Wait five seconds before sending (Undo)** to delay ordinary
answers, replies and new threads. Edits and bulk actions always keep their Undo
window. Changing this preference preserves current drafts.

Plugin setup checks the installed version before and after installation. Each
command needs approval: **Run** allows one execution; **Always** remembers that
exact command for this extension. Opening setup alone never runs a plugin check.

Agent artwork: Agent marks reuse Pitwall’s bundled Simple Icons (CC0) artwork from `crates/pitwall-app/src/kit/logos.rs` at be15f03f07fe2f161b1ebb8e5c59a3b279bf7171. Brand marks identify their respective tools; no affiliation is implied. Neutral marks use gray for visibility in both themes.

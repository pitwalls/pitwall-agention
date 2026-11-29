# Headless Setup review

`app.json` is read by the generic shipped-extension test in
`crates/pitwall-app/src/tiles/shipped_tests.rs`. It uses a fresh temporary
data folder and loopback fake HTTP server for every case. It does not use
an installed extension or a real credential.

- `setup: true` opens the component's Setup view inside its extension page.
  Otherwise `tile` names an ordinary contributed tile.
- `cases` is an optional nonempty array of objects. Every case overrides the
  top-level defaults and runs independently. Objects and arrays replace a
  default whole; secrets and responses are never shared across cases.
- `settings` and `secrets` hold string values. `{url}` is replaced with that
  case's fake server address. `server` is a table of `method`, `path`, JSON
  `body`, optional HTTP `status`, and optional `hold: true` for long polls.
- `size` is the window width and height. `steps` requires nonempty `see`
  strings, optional node-path `click`, optional `shot` name, and optional
  host connection `status` (such as `connected` or `signed out`).
- With `PITWALL_TILE_SHOTS=<folder>`, every shot is rendered headlessly in
  dark and light. Names use letters, digits, hyphen or underscore.

The three Setup cases show an unset key, a saved key accepted by the API,
and a saved key the API refuses. The public `/api/operator` discovery is
separate from authenticated `/api/operator/v1/` requests.

The saved case also uses the generic per-step `agentEnv` assertion: a fake
agent starts in a neutral temporary project, and its recorded environment must
match the expected server URL, project name and stable session ID. Fixture
secrets must not appear in its launch command or environment. No provider CLI
is invoked.

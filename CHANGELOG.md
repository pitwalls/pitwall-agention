# Changelog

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

# Extension development

Read `.agents/skills/pitwall-extension-authoring/SKILL.md` before changing this
extension. Use only the public SDK and dev-only test harness at the pinned
revision. Run `cargo test --locked --all-features`, both guest/native clippy,
`python3 scripts/check-deps.py` and `pitwall-cli extension check .` before handoff.
Never create/read/sign with production private keys; only the operator signs.

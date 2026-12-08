## Summary
<!-- Briefly describe the problem, what changes for the user, and link related issues (e.g. Fixes #123). -->

## Type of change
- [ ] Bug fix
- [ ] New feature, module, agent tool, or display widget
- [ ] Performance or architecture refactoring
- [ ] Security hardening
- [ ] Documentation, i18n, or tests only
- [ ] Breaking change (configuration, API, or data format)

## Verification
<!-- Commands executed, test suites run, or screenshots/recordings for UI changes. -->

## Security & Privacy
- [ ] New endpoints declare explicit audience (`require_admin`, `require_display`, node token, or signed URL) and validate inputs/paths
- [ ] Risky real-world actions require explicit confirmation **in code** (`confirm`) and verify outcomes where possible
- [ ] Untrusted content (web, email, documents, external MCP replies, LLM output) is treated strictly as data
- [ ] Zero secrets, personal data, static MACs, or private LAN addresses in code, tests, logs, or examples
- [ ] External network calls are optional, documented, and allow-listed
- [ ] Not applicable *(explain briefly above)*

## Engineering & CI Checklist
- [ ] **Release note added:** every commit includes a valid multilingual `changelog/YYYYMMDDhhmmss-slug.json` (`it`/`en`/`fr`/`es`) passing `python scripts/ci/changelog_valid.py`
- [ ] Clean architecture & single responsibility respected; no tracked source file exceeds 500 lines
- [ ] Native Rust changes uphold `unsafe_code = "forbid"` and pass `cargo fmt --check`, `cargo clippy -- -D warnings`, and `cargo test`
- [ ] Tests added/updated and run offline without real hardware or external services
- [ ] Docs (`README*.md`, `installer_wizard/MCP.md`) updated if behavior, env vars, or APIs changed
- [ ] Commits are signed off (`git commit -s`) under the [Nuxiva Personal and Commercial License](../LICENSE)

## Upgrade Impact
<!-- Note any migrations, new env variables, service changes, or rollback considerations. -->

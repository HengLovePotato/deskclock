## What and why

<!-- What does this change, and what problem does it solve? Link the issue if there is one. -->

## How it was tested

- [ ] `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` in `api/`
- [ ] `npm run lint && npm run typecheck && npm test` in `web/`
- [ ] End-to-end tests (`e2e/`) if the change touches a user flow
- [ ] `docs/openapi.yaml` regenerated if the API changed

## Checklist

- [ ] Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/)
- [ ] `CHANGELOG.md` updated under **Unreleased**
- [ ] Docs and diagrams updated if behaviour or architecture changed
- [ ] New migration added instead of editing an applied one

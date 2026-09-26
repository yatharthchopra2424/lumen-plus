# Contributing to Lumen+

## Golden Rules (read before any PR)

1. **Event-driven only** — no `loop { sleep(); poll() }` patterns. Use Windows callbacks, WinRT events, or MPMC channels.
2. **Lazy initialization** — every Tier 2/3 module is `None` until its first event fires. Never pre-allocate unused resources.
3. **Zero idle background work** — if the island is idle or hidden, no background threads should be consuming measurable CPU.
4. **One state machine rules the UI** — no feature module writes to Slint directly. All transitions go through `StateMachine`.
5. **Hard resource caps enforced in code** — clipboard: 20 entries max; images: 256×256 JPEG; no unlimited in-memory growth.
6. **No WebView2 / WPF / React** — this is pure Rust + Slint. Any browser runtime dependency will be rejected.
7. **Every module is opt-out** — add a config flag for every new feature. Default `true` for Tier 1, `false` for Tier 3.

## Performance Budget

| Metric | Target |
|--------|--------|
| Idle CPU | ~0% |
| Idle RAM | <50 MB |
| Expanded RAM | <80 MB |
| Startup | <1 sec |
| Disk | <30 MB |

New PRs that demonstrably violate these targets will not be merged.

## PR Checklist

- [ ] `cargo check --workspace` passes
- [ ] `cargo clippy --workspace -- -D warnings` passes
- [ ] `cargo fmt --all` applied
- [ ] Feature is behind a config flag
- [ ] No polling added (or justified with a code comment if unavoidable)
- [ ] Data caps enforced in code (not just docs)
- [ ] Updated `ARCHITECTURE.md` if adding a new module

## Branch Naming

- `feat/<name>` — new feature
- `fix/<name>` — bug fix
- `refactor/<name>` — internal change
- `docs/<name>` — documentation only
- `perf/<name>` — performance improvement

## Commit Style

Use conventional commits:
```
feat(clipboard): add WinRT clipboard listener
fix(volume): debounce rapid slider events
perf(system): reduce poll rate when collapsed
```

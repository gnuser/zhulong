# Zhulong (烛龙)

A single-process, write-ahead-logged, **deterministic** prediction-market engine
in Rust — built from scratch, one step at a time, with every line of code and
every design decision open and free, no restrictions.

> 烛龙:视为昼,瞑为夜,不食不寝不息 — a being whose output depends only on its
> own state. That is the engine: the same write-ahead log, replayed, always
> produces the same state.

Companion code to the tutorial series at https://cryptocj.org. Work in progress.

## Status

Building from an empty repository, increment by increment:

- [x] Workspace scaffold + account model (`Balance`)
- [ ] Domain types (ids, enums, `Position`, `Order`, `Account`, `Command`, `EngineEvent`)
- [ ] Write-ahead log
- [ ] Orderbook + matching
- [ ] Engine core (command dispatch, handlers, actor, WAL replay)
- [ ] REST gateway
- [ ] Async persistence
- [ ] Operational readiness

## Layout

```
crates/
  types/   core domain types
  wal/     write-ahead log            (later)
  engine/  orderbook, matching, actor (later)
  gateway/ REST API                   (later)
  persistence/ async DB mirror        (later)
docs/      design + per-chapter notes
```

## Build

```bash
cargo build --workspace
cargo test  --workspace
```

Requires the nightly toolchain pinned in `rust-toolchain.toml`.

## License

MIT. Use it for anything, including commercially. No strings.

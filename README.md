# rt3c

T3 Code's client on [Rune](https://github.com/anomalyco/rune): native on Linux, macOS and Windows, and the same app in the browser over WebGPU. It connects to an unmodified T3 Code server.

```sh
cargo run -p rt3c                                   # fixture data for now
target/debug/rt3c --snap out.png --scene light      # headless snapshot
```

- [AGENTS.md](AGENTS.md): layout and rules for anyone (or any agent) changing the code.
- [docs/swarm.md](docs/swarm.md): how the work is split into cards and run in parallel.
- `parity/ledger.json`: the cards. `node scripts/cards.mjs board` shows where they stand.

# Pixel Guild

A pixel-art game for monitoring and interacting with Claude Code sessions across multiple machines.

Built on **GuildWire** — a headless Rust daemon that watches Claude Code JSONL transcripts, runs an HTTP hook server, and exposes session state and control over WebSocket.

## Status

**Phase 1 complete** — GuildWire daemon + CLI test client are functional.

- Incremental JSONL transcript parsing
- Session state machine (idle, thinking, coding, reading, running command, etc.)
- Activity summarization ("Editing src/auth.ts", "Reading 3 files")
- WebSocket event streaming + REST API
- CLI client for monitoring events

## Quick Start

```bash
# Run the daemon (watches ~/.claude/projects/ for active sessions)
cargo run --bin guildwired

# In another terminal, connect the CLI client
cargo run --bin guildwire-cli

# Or connect to a specific host
cargo run --bin guildwire-cli -- --host ws://localhost:7890
```

## Architecture

GuildWire (daemon) is the core — a headless session monitor that any UI can connect to. Pixel Guild (game) is one client.

```
┌─────────────────┐     WebSocket      ┌──────────────┐
│   GuildWire     │◄──────────────────►│  Pixel Guild  │
│   Daemon        │                     │  (Game UI)    │
│                 │     WebSocket      ┌──────────────┐
│  - File watcher │◄──────────────────►│  CLI Client   │
│  - State machine│                     └──────────────┘
│  - Hook server  │     WebSocket      ┌──────────────┐
│  - REST API     │◄──────────────────►│  Your Client  │
└─────────────────┘                     └──────────────┘
```

## Project Structure

```
crates/
  guildwire/          # Core library (parsing, state machine, protocol types)
  guildwired/         # Daemon binary
  guildwire-cli/      # CLI test client
docs/
  plans/              # Design documents and implementation plans
```

## Development

```bash
cargo test                              # All tests
cargo clippy -- -D warnings             # Lint
cargo fmt --check                       # Format check
```

## Acknowledgments

Inspired by [pixel-agents](https://github.com/AlteredCoder/pixel-agents) by Pablo De Lucca — a VS Code extension that visualizes AI coding agents as pixel-art characters. Licensed under MIT.

## License

MIT

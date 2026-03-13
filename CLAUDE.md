# Pixel Guild

A pixel-art game for monitoring and interacting with Claude Code sessions across multiple machines. Built on **GuildWire** — a headless Rust daemon + WebSocket protocol that watches Claude Code JSONL transcripts, runs an HTTP hook server, and exposes session state and control to any connected client.

## Tech Stack

- **GuildWire Daemon**: Rust, tokio, axum, notify (file watching), tokio-tungstenite (WebSocket)
- **CLI Test Client**: Rust, clap, tokio-tungstenite
- **Pixel Guild App** (future): Tauri v2, PixiJS, Svelte
- **Testing**: Rust built-in test framework, tempfile for integration tests

## Quick Reference

```bash
# Development
cargo run --bin guildwired                    # Run daemon
cargo run --bin guildwire-cli                 # Run CLI test client
cargo run --bin guildwire-cli -- --host ws://localhost:7890  # Connect to specific daemon

# Tests
cargo test                                    # All tests
cargo test --lib                              # Unit tests only
cargo test --test '*'                         # Integration tests only

# Lint & Build
cargo clippy -- -D warnings                   # Lint
cargo fmt --check                             # Format check
cargo build --release                         # Release build
```

## Core Architecture

### Two-Layer Design

GuildWire (daemon) is the core product — a headless session monitor that any UI can connect to. Pixel Guild (game) is just one client. The daemon:

1. **Watches** `~/.claude/projects/` for JSONL transcript files
2. **Parses** records incrementally (byte offset tracking, reads only new data)
3. **Maintains** a state machine per session (idle, thinking, coding, reading, waiting_permission, etc.)
4. **Serves** events over WebSocket and state over REST
5. **Receives** Claude Code hooks (PreToolUse, etc.) and relays permission requests to connected clients

### JSONL Record Types We Care About

| Record Type | Key Fields | What We Derive |
|-------------|-----------|----------------|
| `type: "assistant"` with `tool_use` content | tool name, input | Agent is using a tool — determine state (coding/reading/etc.) |
| `type: "assistant"` with `text` content | response text | Agent is responding |
| `type: "user"` with `tool_result` content | tool_use_id | Tool completed |
| `type: "user"` with text content | prompt text | User sent input |
| `type: "system"`, `subtype: "turn_duration"` | durationMs | Turn ended — reliable turn-end signal |
| `type: "progress"`, `data.type: "agent_progress"` | subagent data | Subagent activity |
| `type: "progress"`, `data.type: "bash_progress"` | output | Long-running command |

### WebSocket Protocol

All messages are JSON. Daemon pushes events (`session.discovered`, `session.state_changed`, `session.permission_requested`, etc.). Clients send commands (`session.spawn`, `session.permission_decide`, `session.send_input`, etc.). Full protocol spec in `docs/plans/2026-03-13-pixel-agent-visualizer-design.md` section 4.

### Project Structure

```
crates/
  guildwire/              # Core library (parsing, state machine, protocol types)
    src/
      lib.rs
      jsonl/              # JSONL parsing and file watching
      session/            # Session state machine
      protocol/           # WebSocket message types
      summary/            # Activity summarization
  guildwired/             # Daemon binary
    src/
      main.rs
      server/             # WebSocket + REST server
      watcher/            # File system watcher orchestration
  guildwire-cli/          # CLI test client binary
    src/
      main.rs
docs/
  plans/                  # Design and implementation plans
```

## Skill Directory

| Area | Skill | What it covers |
|------|-------|----------------|
| **Session start** | `start-session` | Branch context, plan docs, recent history |
| **Verification** | `verify` | Evidence-based testing, linting, build verification |
| **Code review** | `self-review` | Quality checklist per diff area |
| **Completion** | `finish` | Merge, PR, keep, or discard |

## Development Lifecycle

### Starting a session

Run `/start-session` at the beginning of every session.

### Lifecycle Gates

**Before creating a PR:**
- All tests pass: `cargo test`
- Lint clean: `cargo clippy -- -D warnings`
- Format clean: `cargo fmt --check`
- Self-review completed

## Key Design References

- **Full design doc**: `docs/plans/2026-03-13-pixel-agent-visualizer-design.md`
- **pixel-agents reference**: `~/code/pixel-agents/` — VS Code extension that inspired this project
- **JSONL samples**: `~/.claude/projects/` — real transcript files for testing against

# Pixel Guild — Design Document

**Date:** 2026-03-13
**Status:** Design complete, ready for implementation planning

---

## 1. Project Identity

**Pixel Guild** — a pixel-art game for monitoring and interacting with Claude Code sessions across multiple machines.

**GuildWire** — the headless daemon + WebSocket protocol that powers it. Runs wherever Claude Code runs, exposes session state and control to any connected client.

Together: GuildWire is the communication infrastructure; Pixel Guild is the flagship UI client built on top of it.

The daemon runs on any machine where Claude Code sessions exist. The UI client runs wherever the user works — locally or on a remote laptop over SSH. The core layer is the real product; the game is just the first (and coolest) client. Others could build CLI dashboards, web UIs, or entirely different visualizations on top of the same protocol.

**Inspiration:** [pixel-agents](https://github.com/pablodelucca/pixel-agents) by Pablo de Lucca — a VS Code extension that renders Claude Code sessions as pixel-art characters in an office. Our project extends this concept beyond VS Code, adds multi-machine support, interactive permission granting, session spawning, and a richer game world.

---

## 2. Architecture Overview

### Two-Layer Architecture

```
┌─────────────────────────────────────────────────────────┐
│  APP LAYER (flagship client)                            │
│  Tauri v2 + PixiJS + Svelte                             │
│  Renders sessions as pixel-art characters                │
│  Connects to 1+ daemons over WebSocket                   │
│  Runs on user's local machine (laptop/workstation)       │
├─────────────────────────────────────────────────────────┤
│  CORE LAYER (the product)                               │
│  Rust daemon per machine                                 │
│  Watches JSONL transcripts, runs HTTP hook server        │
│  Exposes WebSocket (events) + REST (commands) API        │
│  Manages session state machine                           │
│  Spawns sessions via Agent SDK                           │
│  Runs wherever Claude Code runs                          │
└─────────────────────────────────────────────────────────┘
```

### Connection Modes

| Mode | How It Works | Who It's For |
|------|-------------|--------------|
| **Local** | Daemon and app on same machine, WebSocket on localhost | Users running Claude Code on their workstation |
| **SSH tunnel** | App on laptop, daemon on remote VM, WebSocket tunneled through SSH | Primary use case — laptop to Unraid VMs |
| **Direct** | App connects to daemon over network (if ports are open) | LAN setups, future cloud use |

### Auto-Deploy

On first SSH connection to a new host, the app SCPs the daemon binary and starts it via SSH. No manual install on the VM required. Updates pushed the same way. The daemon is a single static Rust binary with no runtime dependencies.

### Multi-Machine

One app instance connects to multiple daemons simultaneously. Each daemon maps to one suite in the game world.

---

## 3. Core Layer — The Daemon

### Responsibilities

| Responsibility | Description |
|----------------|-------------|
| **JSONL file watching** | Scans `~/.claude/projects/` for active session transcripts. Triple-redundant watching (OS events via `notify` crate + stat polling + manual interval) for reliability across platforms |
| **Transcript parsing** | Incrementally parses JSONL records (tracks byte offset, reads only new data). Extracts tool calls, responses, subagent activity, turn boundaries |
| **Session state machine** | Maintains authoritative state per session: idle, thinking, coding, reading, running tests, waiting for permission, waiting for input, error, success |
| **HTTP hook server** | Listens on localhost for Claude Code lifecycle hooks (PreToolUse, PostToolUse, SubagentStart, SubagentStop, Stop, etc.). Routes permission requests to connected clients |
| **Permission relay** | Receives permission decisions from clients over WebSocket, responds to the pending HTTP hook request to allow/deny the tool |
| **Session spawning** | Starts new Claude Code sessions via the Agent SDK. Passes through `canUseTool` callback for interactive permission granting. Relays streaming events to clients |
| **Activity summarization** | Generates human-readable summaries from parsed tool calls (rule-based, no LLM). "Editing src/auth.ts", "Running npm test", "Reading 3 files" |

### What the Daemon Does NOT Do

- Render anything — pure headless process
- Store layout, theme, or visual preferences — that's the client's concern
- Make permission decisions — it only relays between Claude Code and connected clients
- Require any specific client — it's a standalone service

### Session Discovery

The daemon scans `~/.claude/projects/` on startup and watches for new directories/files. Sessions are detected by:

1. New `.jsonl` files appearing in project directories
2. Existing `.jsonl` files receiving new writes
3. Subagent transcripts appearing in `{sessionId}/subagents/agent-{agentId}.jsonl`

The daemon does not care how a session was started — terminal, claude-sessions, Agent SDK, or our app's spawn UI. A JSONL file is a session.

### Session State Machine

States derived from JSONL record parsing:

| State | Trigger | Exit Condition |
|-------|---------|----------------|
| `idle` | `turn_duration` system record (turn ended) | New `user` record with prompt |
| `thinking` | `user` record received (prompt sent) | First `assistant` record with content |
| `coding` | `tool_use` with Write/Edit/Bash tool | `tool_result` received |
| `reading` | `tool_use` with Read/Grep/Glob/WebFetch/WebSearch | `tool_result` received |
| `waiting_permission` | PreToolUse hook fires (or 7s silence heuristic fallback) | Permission decision received |
| `waiting_input` | AskUserQuestion `tool_use` detected, or `turn_duration` with question-ending response | User input received |
| `running_command` | `bash_progress` records streaming | `tool_result` for the Bash tool |
| `error` | Process died without clean exit, or API error in transcript | Session restart or removal |
| `success` | Turn completed after a tool sequence (heuristic) | Next prompt or idle timeout |
| `spawning_subagent` | Agent/Task `tool_use` detected | Subagent JSONL file appears |

Fallback for terminal sessions without hooks: the 7-second silence heuristic (tool_use fired but no tool_result within 7s → assume permission prompt). With hooks configured, this fallback is unnecessary.

### Adaptive Timeouts

Static thresholds don't work for all tools. The daemon tracks per-tool timing:

```
adaptive_threshold = max(
    baseline_for_tool_type,
    rolling_p95_duration * 1.5
)
```

This prevents false "stuck" detection on legitimately slow operations (npm install, large test suites) while catching genuinely stalled sessions.

---

## 4. WebSocket Protocol

All messages are JSON over a single persistent WebSocket connection per daemon. Each message has a `type` field for routing.

### Daemon → Client (Events)

#### Session Lifecycle

```jsonc
// New session detected
{
  "type": "session.discovered",
  "session_id": "abc-123",
  "project": "/home/user/code/my-app",
  "project_name": "my-app",          // derived from path
  "started_at": "2026-03-13T10:00:00Z",
  "pid": 12345
}

// Session ended (clean exit or crash)
{
  "type": "session.ended",
  "session_id": "abc-123",
  "reason": "completed" | "crashed" | "killed",
  "duration_ms": 300000,
  "total_cost_usd": 0.42
}
```

#### Session State

```jsonc
// State transition
{
  "type": "session.state_changed",
  "session_id": "abc-123",
  "state": "coding",
  "previous_state": "thinking",
  "tool": "Edit",                       // if tool-related
  "tool_input_summary": "Editing src/auth.ts",  // human-readable
  "raw": {                              // full detail for clients that want it
    "tool_name": "Edit",
    "tool_input": { "file_path": "src/auth.ts", "old_string": "...", "new_string": "..." }
  },
  "timestamp": "2026-03-13T10:01:23Z"
}

// Activity summary (condensed status for ambient display)
{
  "type": "session.activity_summary",
  "session_id": "abc-123",
  "summary": "Editing auth middleware, then running tests",
  "tools_used_this_turn": ["Read", "Read", "Edit", "Bash"],
  "turn_cost_usd": 0.08,
  "context_usage_fraction": 0.45
}
```

#### Permission & Input

```jsonc
// Permission needed (from HTTP hook)
{
  "type": "session.permission_requested",
  "session_id": "abc-123",
  "request_id": "req-456",            // for correlating the response
  "tool": "Bash",
  "tool_input": { "command": "npm test" },
  "tool_input_summary": "Run: npm test",
  "timestamp": "2026-03-13T10:02:00Z"
}

// Permission resolved (confirmation to all clients)
{
  "type": "session.permission_resolved",
  "session_id": "abc-123",
  "request_id": "req-456",
  "decision": "allow" | "deny",
  "source": "client" | "auto" | "timeout"
}

// AskUserQuestion detected
{
  "type": "session.ask_user",
  "session_id": "abc-123",
  "request_id": "req-789",
  "question": "Should I also update the migration file?",
  "timestamp": "2026-03-13T10:03:00Z"
}
```

#### Subagent Lifecycle

```jsonc
{
  "type": "session.subagent_spawned",
  "session_id": "abc-123",
  "subagent_id": "agent-001",
  "parent_session_id": "abc-123",
  "description": "Researching auth patterns"   // if available from transcript
}

{
  "type": "session.subagent_ended",
  "session_id": "abc-123",
  "subagent_id": "agent-001",
  "result": "completed" | "stopped"
}
```

#### Daemon Status

```jsonc
{
  "type": "daemon.status",
  "version": "0.1.0",
  "uptime_ms": 3600000,
  "active_sessions": 3,
  "hostname": "dev-vm-1",
  "platform": "linux",
  "timestamp": "2026-03-13T10:00:00Z"
}
```

### Client → Daemon (Commands)

```jsonc
// Spawn new session
{
  "type": "session.spawn",
  "request_id": "cmd-100",
  "project_dir": "/home/user/code/my-app",
  "prompt": "Fix the login bug",
  "model": "claude-opus-4-6",          // optional
  "permission_mode": "default"          // optional
}

// Send input to a session (prompt or answer)
{
  "type": "session.send_input",
  "session_id": "abc-123",
  "text": "Yes, update the migration too"
}

// Permission decision
{
  "type": "session.permission_decide",
  "request_id": "req-456",
  "decision": "allow" | "deny",
  "message": "..."                      // optional deny reason
}

// Interrupt current generation
{
  "type": "session.interrupt",
  "session_id": "abc-123"
}

// Kill session
{
  "type": "session.kill",
  "session_id": "abc-123"
}

// Keepalive
{
  "type": "daemon.ping"
}
// Response: { "type": "daemon.pong" }
```

### Protocol Notes

- All events include `timestamp` for ordering
- `request_id` fields correlate commands with responses/events
- Daemon sends `daemon.status` as heartbeat every 30 seconds
- Client sends `daemon.ping` if no message received in 60 seconds
- On WebSocket disconnect, daemon continues operating (sessions keep running). Client reconnects and receives current state snapshot
- On reconnect, daemon sends a `session.discovered` for every active session + their current state (full state sync)

---

## 5. HTTP Hook Server

The daemon runs an HTTP server on localhost (configurable port) that receives Claude Code hook events.

### Hook Configuration

The daemon auto-configures hooks in `~/.claude/settings.json` on startup (or the app does it during auto-deploy):

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "type": "http",
        "url": "http://localhost:{PORT}/hooks/pre-tool-use",
        "timeout": 30000
      }
    ],
    "PostToolUse": [
      {
        "type": "http",
        "url": "http://localhost:{PORT}/hooks/post-tool-use"
      }
    ],
    "SubagentStart": [
      {
        "type": "http",
        "url": "http://localhost:{PORT}/hooks/subagent-start"
      }
    ],
    "SubagentStop": [
      {
        "type": "http",
        "url": "http://localhost:{PORT}/hooks/subagent-stop"
      }
    ],
    "Stop": [
      {
        "type": "http",
        "url": "http://localhost:{PORT}/hooks/stop"
      }
    ]
  }
}
```

### Hook Endpoints

| Endpoint | Hook | Behavior |
|----------|------|----------|
| `POST /hooks/pre-tool-use` | PreToolUse | Emits `session.permission_requested` over WebSocket. Holds the HTTP response open until a client sends `session.permission_decide` or timeout. Returns `{"permissionDecision": "allow"}` or `{"permissionDecision": "deny"}` |
| `POST /hooks/post-tool-use` | PostToolUse | Emits state update. Returns 200 immediately |
| `POST /hooks/subagent-start` | SubagentStart | Emits `session.subagent_spawned`. Returns 200 |
| `POST /hooks/subagent-stop` | SubagentStop | Emits `session.subagent_ended`. Returns 200 |
| `POST /hooks/stop` | Stop | Emits state change to idle/success. Returns 200 |

### Permission Flow

```
Claude Code ──PreToolUse──▶ Daemon HTTP Server
                              │
                              ├──▶ WebSocket: session.permission_requested
                              │         │
                              │    Client shows speech bubble
                              │    User clicks Allow
                              │         │
                              ◀──────── WebSocket: session.permission_decide
                              │
Claude Code ◀──200 OK────── Daemon responds to held HTTP request
                             {"permissionDecision": "allow"}
```

If no client is connected or no decision arrives within the timeout, the daemon does NOT auto-decide. The permission falls through to Claude Code's normal terminal prompt. This ensures the daemon never silently blocks work.

### REST Command Endpoints

For debugging and alternative clients:

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/api/sessions` | GET | List all active sessions with current state |
| `/api/sessions/{id}` | GET | Get single session detail |
| `/api/sessions` | POST | Spawn new session |
| `/api/sessions/{id}/input` | POST | Send input to session |
| `/api/sessions/{id}/interrupt` | POST | Interrupt session |
| `/api/sessions/{id}/kill` | POST | Kill session |
| `/api/health` | GET | Daemon health check |

---

## 6. App Layer — Tauri Client

### Tech Stack

| Layer | Technology | Why |
|-------|-----------|-----|
| Desktop shell | Tauri v2 | 10-30MB RAM, system tray, always-on-top, multi-window, transparent windows. Rust backend for SSH management |
| Game rendering | PixiJS | Lightweight sprite rendering, AnimatedSprite from spritesheets, WebGL with Canvas fallback. No physics needed — lighter than Phaser |
| UI overlay | Svelte | HTML overlay for speech bubbles, panels, settings. Fast reactivity, small bundle |
| State management | Svelte stores | Reactive state flowing from WebSocket events to both PixiJS and Svelte layers |

### Performance Budget

| Component | RAM | CPU (idle) | CPU (active) |
|-----------|-----|-----------|-------------|
| Tauri shell | ~10-15 MB | <0.5% | <1% |
| PixiJS + sprites | ~5-10 MB | <0.5% | <2% |
| Svelte UI | ~2-5 MB | ~0% | <1% |
| WebSocket connections | ~1-2 MB | ~0% | <0.5% |
| **Total** | **~20-35 MB** | **<2%** | **<5%** |

Render at 30fps. Only re-render dirty regions when possible.

### Connection Management

On launch, the app:

1. Reads saved connection config (favorites + manual entries)
2. Reads `~/.ssh/config` for discoverable hosts
3. Auto-connects to favorited hosts
4. For SSH connections: establishes SSH tunnel, checks if daemon is running, auto-deploys if missing
5. Opens WebSocket to each daemon
6. Receives full state sync (all active sessions + current states)
7. Renders the building

### Host Configuration UI

- Settings panel lists all known hosts (from SSH config + manual entries)
- Each host: hostname, SSH config name, connection mode (local/SSH/direct), favorite toggle, status indicator
- "Add Host" for manual entry: hostname, port, SSH key path, daemon port
- Connection status: connected / connecting / disconnected / daemon not found (with "Deploy" button)

---

## 7. Game World Model

### Spatial Hierarchy

```
Building (one per app instance)
  └── Suite (one per connected machine/daemon)
        └── Room (one per active project)
              └── Desk (one per session)
                    └── Character (one per session, with optional helper sprites for subagents)
```

### Theme System

Themes are first-class. The game engine operates on abstract concepts; the theme maps them to visuals, audio, and dialogue.

| Abstract Concept | Office Theme (default) | Dungeon Theme (example) |
|------------------|----------------------|------------------------|
| Building | Office building | Castle |
| Suite | Floor / wing | Wing / tower |
| Room | Office / break room / conference room | Chamber / tavern / war room |
| Desk | Desk with monitors | Workbench / anvil |
| Character | Office worker | Adventurer / wizard |
| Subagent helper | Junior employee | Familiar / summoned creature |
| Permission request | Memo to sign | Scroll to approve |
| Error | Spilled coffee | Trap triggered |
| Success | High five | Treasure chest |

Theme definition is a JSON/config file specifying:

- Sprite sheet references (characters, tiles, furniture)
- Room type definitions (which rooms exist, their purpose)
- Dialogue templates (flavored activity summaries)
- Sound effects
- Color palettes
- Room layout templates

The engine never references theme-specific concepts directly. It emits abstract events ("character entered coding state") and the theme layer translates to visuals ("character sits at anvil and hammers").

### Room Lifecycle & Fog of War

Rooms are **dynamic**. They don't exist until needed:

1. **App starts, connects to daemon** → daemon reports active sessions (possibly zero)
2. **No sessions** → suite shows a lobby/entrance only (themed: office reception, dungeon entrance hall)
3. **Session detected for project X** → project room fades in from fog of war. Dissolve animation reveals tiles, furniture spawns, character walks in from the lobby
4. **Second session in same project** → second desk appears in existing room, second character spawns
5. **Session in new project** → new room fades in adjacent to existing rooms
6. **All sessions in a project end** → characters leave. Room holds for a cooldown period (configurable, ~60s default) then fades back to fog. Prevents flicker on session restart
7. **Suite has no active sessions** → returns to lobby-only state

### Suite Layout

Each suite starts with a default grid of potential room slots (e.g., 2x2 = 4 rooms). If more projects activate than slots available, the grid expands and the camera adjusts. Rooms are auto-placed; users can drag to rearrange.

**Shared spaces** (theme-dependent):

| Room Type | Purpose | Who's There |
|-----------|---------|-------------|
| Lobby / entrance | Default view when no sessions active. New characters spawn here | Characters arriving/departing |
| Break room / tavern | Idle agents wander here | Characters whose sessions are idle (waiting for user input, between turns) |
| Conference room / war room | Subagent coordination | Parent + subagent characters during Agent tool execution |
| Project room (per-project) | Active work | Characters whose sessions are working on that project |

Characters physically walk between rooms as their state changes (BFS pathfinding on the tile grid).

### Navigation

- **Pan**: middle-mouse drag or edge scroll to move around the building
- **Zoom**: scroll wheel, integer pixel scaling for crisp pixel art
- **Suite jump**: keyboard shortcut (Tab / Alt+Tab style) cycles through suites. Each suite has a label (machine hostname or user-defined name)
- **Character jump**: click notification to center camera on the relevant character
- **Minimap**: optional overlay showing the full building with highlighted activity

---

## 8. Character Model

### Terminology Mapping

| Claude Concept | Game Concept | Visual |
|----------------|-------------|--------|
| Machine/VM | Suite | Cluster of rooms |
| Project/repo | Project Room | Themed workspace |
| Claude Code session (main) | Character / Team Lead | Full-size sprite at desk |
| Subagent (Agent tool) | Helper | Smaller sprite, tethered to parent by faint line |
| Background agent | Background Helper | Visually distinct (different hat/color/badge) |

### Character State Machine

Each character has a state driven by daemon events:

| State | Animation | Visual Cues | Mapped From |
|-------|-----------|-------------|-------------|
| `idle` | Breathing/blinking at desk | Calm, occasional stretch | `session.state_changed` → idle after turn end |
| `thinking` | Head bobbing, thought bubble | `...` particles rising | Prompt sent, waiting for first response |
| `coding` | Typing at keyboard | Code symbols (`{}`, `=>`) floating up | Edit, Write, Bash tools active |
| `reading` | Page-turning | Document icon, scanning motion | Read, Grep, Glob, WebFetch, WebSearch tools |
| `running_tests` | Watching screen anxiously | Test tube icons, progress indicator | Bash tool with test-like commands |
| `waiting_permission` | Waving, jumping, seeking attention | Amber speech bubble with Allow/Deny | `session.permission_requested` |
| `waiting_input` | Holding up a sign | Speech bubble with text field | `session.ask_user` or idle with question |
| `error` | Slumped, distressed | Red `!` icon, smoke particles | Session crashed or API error |
| `success` | Victory pose | Confetti, green checkmark | Turn completed successfully |
| `spawning_subagent` | Casting/summoning animation | Theme-appropriate spawn effect | Agent/Task tool detected |
| `wandering` | Walking to break room | Relaxed walk cycle | Extended idle, no pending work |

### Subagent Visualization

When a parent character spawns subagents:

1. Summoning animation plays on the parent
2. Helper sprite(s) appear near the parent (smaller, visually linked)
3. Helpers have their own state machine (same states, subset of animations)
4. Helpers may move to the conference room / war room with the parent for coordination
5. When subagent completes: helper walks back to parent, merge/despawn animation plays
6. Concurrent background helpers are visually distinct (different accessory/color)

### Dialogue & Activity Display

Characters display condensed status via speech/thought bubbles:

- **Thought bubbles** (small, ambient): show condensed activity from `session.activity_summary`. "Editing auth.ts...", "Running tests..." Appear briefly and fade. Themed: "Hmm, this authentication needs work..." in office theme
- **Speech bubbles** (interactive): permission requests, user questions, prompt input. Persist until resolved
- **Status badges**: small icons near the character showing current tool (wrench for Bash, pencil for Edit, magnifying glass for Read)

Bubble frequency is throttled — no more than one thought bubble every few seconds per character to avoid visual noise.

### Transcript Access

**Slide-out panel**: click a character → panel slides in from the right showing the last ~50 messages. Scrollable. Shows both user prompts and assistant responses with tool calls. Good for "what just happened?"

**Pop-out window**: button in the slide-out panel → opens a full Tauri window dedicated to that session's transcript. Movable to another monitor. Shows the complete conversation with syntax-highlighted code blocks, tool inputs/outputs, and cost/token metadata.

---

## 9. Interactive Elements

### Speech Bubbles (Svelte HTML Overlay)

Positioned at sprite screen coordinates. Pixel-art 9-slice border via CSS `border-image`.

**Permission bubble:**
```
┌──────────────────────────────┐
│  Run `npm test`?             │
│  [Allow]  [Deny]             │
└──────────────────────────────┘
```

**Question bubble:**
```
┌──────────────────────────────┐
│  Should I also update the    │
│  migration file?             │
│  [________________________]  │
│  [Send]                      │
└──────────────────────────────┘
```

**Activity bubble (ambient):**
```
┌──────────────────────────────┐
│  Editing src/auth.ts...      │
└──────────────────────────────┘
```

### Character Context Menu (Right-Click)

- View transcript (opens slide-out panel)
- Send new prompt
- Change permission mode
- Interrupt / stop
- Focus terminal (if session has a WezTerm pane — uses `wezterm cli activate-pane`)
- Session info (model, cost, context usage, uptime)

### Global Controls

- **Spawn new session**: dialog with directory picker (recent dirs + browse), initial prompt, model selector, permission mode
- **Suite tabs**: labeled tabs or sidebar showing connected machines with session counts
- **Zoom**: integer scaling (1x, 2x, 3x) for pixel-perfect rendering
- **Camera**: pan with middle-mouse, edge scroll, or minimap click
- **Notifications**: desktop notifications when a character needs attention (permission, question, error). Configurable per-event
- **System tray**: icon with badge count for pending permissions/questions. Click to focus app
- **Always-on-top**: toggle for picture-in-picture mode
- **Theme switcher**: settings panel to change theme

---

## 10. Edge Case Handling

### Three-Tier Escalation

The app handles ~90% of interactions in-game. The remaining cases escalate gracefully:

**Tier 1 — Inline Resolution (~60% of edge cases)**

Handled entirely in-game with speech bubbles:
- AskUserQuestion tool (detected from JSONL, answered via bubble)
- Simple y/n prompts (detected from terminal output)
- Session transitions from `/clear` (old room fades, new session detected)

**Tier 2 — Quick Triage (~25% of edge cases)**

Character shows "confused" or "worried" state. "Check Status" reads last terminal lines:

```
┌──────────────────────────────────────────┐
│  Last terminal output:                    │
│  ┌──────────────────────────────────────┐ │
│  │ FAIL src/auth.test.ts               │ │
│  │   ● login should validate creds     │ │
│  │ Waiting for input: Fix test? (y/n)  │ │
│  └──────────────────────────────────────┘ │
│  [Type Response]  [Open Terminal]         │
└──────────────────────────────────────────┘
```

**Tier 3 — Terminal Handoff (~15% of edge cases)**

Character tells user to go to the terminal:
- Complex multi-line prompts
- Long stack trace debugging
- Crashed sessions

"Open Terminal" button spawns or focuses the WezTerm pane. Auto-recovers when JSONL activity resumes.

### Character States for Edge Cases

| State | Sprite | Bubble | Detection |
|-------|--------|--------|-----------|
| `confused` | Scratching head, question marks | "Something might need your attention" [Open Terminal] | JSONL silent >15s, process alive, no pending hook |
| `worried` | Sweating, pacing | "I've been quiet for a while" [Check Status] [Open Terminal] | JSONL silent >60s, process alive |
| `dead` | X eyes, ghost rising | "Session crashed" [View Last Output] [Restart] | Process gone, no clean exit |
| `long_running` | Watching progress | "Running long command (5m 23s)" [Open Terminal] [Cancel] | bash_progress streaming for >5min |

### Timeout Fallback

If no client is connected to decide a permission, the daemon does NOT auto-decide. The hook response times out and Claude Code falls back to its normal terminal prompt. This ensures the daemon never silently blocks or auto-approves work.

---

## 11. WezTerm Integration

### What WezTerm Provides

WezTerm's Lua config and CLI enable:

- **Pane discovery**: `wezterm cli list` enumerates panes with process info
- **Input injection**: `wezterm cli send-text --pane-id X "text\n"` sends input to a terminal session
- **Focus switching**: `wezterm cli activate-pane --pane-id X` focuses a specific pane
- **Terminal output**: WezTerm Lua can read last N lines from a pane

### Integration Pattern

The daemon (or the Tauri app for local mode) bridges WezTerm:

1. Periodically runs `wezterm cli list` to map Claude Code processes to pane IDs
2. When a user clicks "Open Terminal" → `wezterm cli activate-pane` or `wezterm cli spawn --cwd {dir}`
3. When sending input to a terminal-started session → `wezterm cli send-text`
4. For "Check Status" → reads last 20 lines from the pane via WezTerm Lua bridge

### WezTerm Is Optional

WezTerm integration is a convenience layer. The app works without it:
- Sessions spawned via the app use Agent SDK (no terminal needed)
- Terminal-started sessions are monitored via JSONL (no WezTerm needed for observation)
- Without WezTerm: "Open Terminal" and "Check Status" are unavailable; input to terminal sessions requires the user to switch to their terminal manually

---

## 12. Auto-Deploy Flow

When the user adds a new SSH host and connects:

```
1. App establishes SSH connection using config (key, host, port)
2. App checks: is the daemon binary present on the remote?
   → ssh user@host "test -f ~/.local/bin/guildwired && echo exists"
3. If not present:
   a. Detect remote platform/arch: ssh user@host "uname -m"
   b. SCP the correct daemon binary: scp guildwired-linux-x86_64 user@host:~/.local/bin/guildwired
   c. chmod +x
4. App checks: is daemon running?
   → ssh user@host "pgrep -f guildwired"
5. If not running:
   a. Start daemon: ssh user@host "nohup ~/.local/bin/guildwired --port {PORT} &"
   b. Configure Claude Code hooks if not already configured
6. App sets up SSH tunnel: local port → remote daemon port
7. App opens WebSocket to localhost:{tunneled_port}
8. Daemon sends full state sync
9. Suite appears in the game
```

Update flow: app compares daemon version (from `daemon.status` message) against bundled version. If newer available, SCP new binary, restart daemon.

---

## 13. Configuration

### App Config (on user's machine)

Stored in Tauri's app data directory:

```jsonc
{
  "hosts": [
    {
      "id": "vm-1",
      "name": "Dev VM",              // user-defined display name
      "type": "ssh",                  // "local" | "ssh" | "direct"
      "ssh_config_name": "dev-vm",   // references ~/.ssh/config entry
      "daemon_port": 7890,
      "favorite": true,              // auto-connect on launch
      "suite_position": 0            // ordering in the building
    },
    {
      "id": "local",
      "name": "This Machine",
      "type": "local",
      "daemon_port": 7890,
      "favorite": true,
      "suite_position": 1
    }
  ],
  "theme": "office",
  "zoom": 2,
  "notifications": {
    "permission_requested": true,
    "ask_user": true,
    "error": true,
    "success": false
  },
  "audio": {
    "enabled": true,
    "volume": 0.5
  },
  "always_on_top": false,
  "render_fps": 30
}
```

### Daemon Config (on each machine)

Minimal config, either CLI flags or config file:

```jsonc
{
  "port": 7890,                     // WebSocket + REST port
  "hook_port": 7891,                // HTTP hook server port
  "claude_home": "~/.claude",       // Claude Code data directory
  "log_level": "info"
}
```

### Per-Tool Behavior (in app config)

Users can configure how each tool type is handled:

```jsonc
{
  "tool_behavior": {
    "Bash": "bubble",              // show permission in speech bubble
    "Edit": "bubble",
    "Write": "bubble",
    "Read": "auto-allow",          // never show, just allow
    "Grep": "auto-allow",
    "Glob": "auto-allow",
    "AskUserQuestion": "bubble",
    "unknown": "bubble"            // unrecognized tools default to bubble
  }
}
```

When set to `auto-allow`, the daemon responds to the PreToolUse hook immediately without consulting the client.

---

## 14. Technology Choices

### Why Rust for the Daemon

- Single static binary, no runtime dependencies — critical for auto-deploy over SSH
- `notify` crate for reliable cross-platform file watching
- `tokio` for async WebSocket + HTTP serving
- `axum` or `warp` for the HTTP layer
- Low memory footprint (~5-10MB resident)
- Compiles to any target the user's VMs run (x86_64-linux, aarch64-linux, etc.)

### Why Tauri v2 for the App

- 10-30MB RAM vs Electron's 150-300MB
- Rust backend for SSH connection management (via `russh` or shelling out to `ssh`)
- System tray, multi-window, always-on-top, transparent windows
- Ships as a single installable binary per platform

### Why PixiJS over Phaser

- PixiJS is a rendering engine; Phaser is a game framework
- We don't need physics, collision detection, or audio management
- PixiJS: `AnimatedSprite`, `Container`, `TilingSprite` — everything we need at ~500KB
- Less abstraction, more control over the render pipeline

### Why Svelte for UI

- Lighter than React/Vue for overlay components
- Reactive stores connect naturally to WebSocket event streams
- Compiles away the framework — tiny bundle size
- Good Tauri ecosystem support

---

## 15. Testing & Validation Strategy

The core layer is fully testable without any UI:

### Daemon Testing

1. **Unit tests**: JSONL parser, state machine transitions, activity summarization, adaptive timeouts
2. **Integration tests**: file watcher detects new JSONL files, hook server receives and relays events, WebSocket protocol round-trips
3. **Mock Claude sessions**: write synthetic JSONL files to simulate session activity, verify daemon emits correct events
4. **CLI test client**: simple CLI that connects to daemon WebSocket and prints events as JSON — validates the protocol without any game rendering

### Protocol Validation

A minimal web page (plain HTML + JS) that connects to the daemon WebSocket and displays:
- Active sessions with current state
- Permission requests with Allow/Deny buttons
- Event log

This serves as both a test harness and a fallback client for users who don't want the game.

### App Testing

1. **Mock daemon**: WebSocket server that replays recorded event sequences — test the game rendering without real Claude sessions
2. **Visual regression**: screenshot comparison of sprite states, room layouts, speech bubbles
3. **Multi-daemon**: connect to 2+ mock daemons to validate multi-suite rendering

---

## 16. Implementation Phases

### Phase 1: Core Daemon (validate the foundation)

- Rust daemon scaffold with tokio async runtime
- JSONL file discovery and incremental parsing
- Session state machine
- WebSocket server emitting events
- REST API for session listing and health
- CLI test client that prints events
- Mock JSONL writer for testing
- **Deliverable**: daemon running on a VM, CLI client on laptop showing real-time session state over SSH tunnel

### Phase 2: Hook Integration & Interactivity

- HTTP hook server in daemon
- PreToolUse permission flow (hold HTTP, relay to WebSocket, respond)
- Auto-configure hooks in Claude Code settings
- Permission decision relay
- Session spawning via Agent SDK
- Input relay (send prompts to sessions)
- Subagent detection and tracking
- Activity summarization
- Minimal web UI test client with permission buttons
- **Deliverable**: grant permissions and send prompts from the web test client

### Phase 3: SSH Auto-Deploy & Multi-Machine

- SSH tunnel management in Tauri app (or standalone tool)
- Auto-deploy daemon binary to remote hosts
- Daemon version checking and update
- Multi-daemon connection manager
- SSH config import for host discovery
- Host favorites and auto-connect
- **Deliverable**: connect to 2 VMs from laptop, see sessions from both, interact with both

### Phase 4: Game Client Foundation

- Tauri v2 app scaffold with PixiJS canvas + Svelte overlay
- Tilemap rendering (basic office theme)
- Character sprites with state-driven animation
- BFS pathfinding for character movement
- Room lifecycle (fog of war fade in/out)
- Suite/room/desk spatial hierarchy
- WebSocket event → character state mapping
- **Deliverable**: see real sessions as animated characters in an office

### Phase 5: Game Interactivity

- Speech bubbles (permission, question, activity)
- Slide-out transcript panel
- Pop-out transcript window
- Character context menu
- New session dialog (spawn from game)
- Notification sounds (Web Audio)
- Desktop notifications
- System tray with badge
- Suite navigation (tab to jump)
- **Deliverable**: full interactive experience — manage sessions entirely from the game

### Phase 6: Polish & Themes

- Theme system implementation (abstract engine + theme config)
- Office theme (default, ship with this)
- Layout editor (drag furniture, resize rooms)
- WezTerm integration (pane mapping, "Open Terminal", "Check Status")
- Always-on-top / picture-in-picture mode
- Minimap
- Settings UI
- Additional themes (community contributions welcome)
- **Deliverable**: polished, themeable, release-ready product

---

## 17. Open Decisions (Deferred)

These don't need to be resolved before starting implementation:

1. **Project name** — brainstorm after Phase 1 when the identity is clearer
2. **Sprite assets** — commission custom, use free assets, or AI-generate. Can start with placeholder sprites
3. **Audio design** — sound effects, ambient music, notification sounds. Can be added incrementally
4. **License** — MIT or Apache 2.0 for open source
5. **Distribution** — how to package and distribute (GitHub releases, Homebrew, AUR, etc.)
6. **Cloud/team features** — multi-user, shared buildings, remote daemon without SSH. Future scope

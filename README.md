# BernOS

**A local-first operating system for LLM agents.**

BernOS runs AI agents the way an operating system runs programs. Each agent is a process with its own PID, priority, memory and permissions. A Rust kernel schedules the agents, runs the tools they ask for and records what they do. A desktop app lets you chat with them, connect them into workflows and inspect each run.

Models can run on your machine through [llama.cpp](https://github.com/ggml-org/llama.cpp) or remotely through OpenAI, Groq and OpenRouter.

> [!WARNING]
> BernOS is experimental. By default, agents can run shell commands and edit files with your user's permissions, without asking first. Read [Security](#security) before you start it.

## Contents

- [How it works](#how-it-works)
- [Features](#features)
- [Getting started](#getting-started)
- [Configuration](#configuration)
- [Security](#security)
- [Talking to the kernel](#talking-to-the-kernel)
- [Project structure](#project-structure)
- [Development](#development)
- [Current limits](#current-limits)

## How it works

The main idea is to apply familiar operating system concepts to agents:

| Operating system | In BernOS |
|---|---|
| Process | An agent, with a PID, a state and a priority |
| System call | A `TOOL:` or `ACTION:` line written by the model and intercepted by the kernel |
| Scheduler | Four priority levels, plus token and tool-call quotas |
| Memory and swap | A context window managed per process; local model state can be saved to disk |
| Inter-process communication | Typed messages between agents: `send`, `receive`, `ack` |
| Permissions | Per-process rules for tools, files and web access |
| Cron | Workflows that run at a set time, at an interval or on a cron schedule |
| Core dump | A snapshot of an agent that you can inspect and replay |
| Device driver | An inference backend, local or remote |

The kernel and the desktop app are separate programs that talk over a local TCP connection:

```mermaid
flowchart TB
    GUI["BernOS Workspace<br/>Tauri + React desktop app"]
    CLI["Scripts and other clients"]

    subgraph KERNEL["BernOS kernel (Rust)"]
        LOOP["Event loop<br/>commands, authentication, events"]
        SCHED["Scheduler, workflows, jobs"]
        INF["Inference worker"]
        TOOLS["Tool worker<br/>permissions, rate limits, audit"]
    end

    DB[("SQLite database")]
    LOCAL["llama-server<br/>local GGUF models"]
    CLOUD["OpenAI, Groq, OpenRouter"]
    HOST["Files, shell, Python, web"]
    MCP["MCP servers"]

    GUI <-->|"TCP 6380"| LOOP
    CLI <-->|"TCP 6380"| LOOP
    GUI -.->|"reads history"| DB
    LOOP --> SCHED
    LOOP --> DB
    SCHED --> INF
    SCHED --> TOOLS
    INF --> LOCAL
    INF --> CLOUD
    TOOLS --> HOST
    TOOLS --> MCP
```

When you send a message to an agent:

1. The kernel creates a process and tells the model which tools it can use.
2. The model's reply is streamed to you as it is generated.
3. If the reply contains a tool call, such as `TOOL:read_file {"path":"notes.txt"}`, the kernel pauses the process, checks permissions and limits, and runs the tool.
4. The result is added to the agent's context and the process resumes.

## Features

### Agents and tools

- **23 built-in tools:**

  | Area | Tools |
  |---|---|
  | Files | `read_file`, `read_file_range`, `write_file`, `append_file`, `replace_in_file`, `list_files`, `list_tree`, `find_files`, `search_text`, `path_info`, `diff_files`, `mkdir`, `inspect_document` |
  | Execution | `python`, `exec_command`, `calc` |
  | Web | `web_search`, `web_fetch`, `http_get_json`, `download_url` |
  | Interaction and system | `ask_human`, `request_capability`, `get_time` |

- **MCP servers:** add external tools by connecting [Model Context Protocol](https://modelcontextprotocol.io) servers over stdio. You can search the official registry from the app. MCP is off by default.
- **Human in the loop:** an agent can stop to ask a question, and an MCP tool can require approval before it runs.
- **Context strategies:** choose how long conversations fit the model's window: drop old messages (`sliding_window`), summarize them (`summarize`) or bring back the relevant ones (`retrieve`).

### Workflows and jobs

- **Multi-agent workflows:** define tasks and their dependencies as a graph. Each task's result is passed to the tasks that depend on it.
- **Visual builder:** edit the graph by drag and drop, or start from one of eight templates, such as *Planner → Worker → Reviewer* or *Research Pipeline*.
- **Scheduled jobs:** run workflows automatically, with timeouts and retries.

### Inspection and recovery

- **Core dumps:** save an agent's state on demand, or automatically when it fails or is killed. Replay it in a separate session, optionally with edited context or tool results.
- **Audit trail:** tool calls, messages, costs and runtime events are recorded locally.
- **Persistent sessions:** conversations, workflows and jobs are stored in SQLite, so you can resume a session after a restart.

## Getting started

### Requirements

BernOS is developed on Linux. You need:

- **Rust** (stable), a C compiler, `pkg-config` and the OpenSSL 3 development files
- **Python 3**, for the `python` and `calc` tools
- **Node.js 20+** and the [Tauri 2 system dependencies](https://v2.tauri.app/start/prerequisites/), for the desktop app
- **A model**, through at least one of these:
  - `llama-server` from [llama.cpp](https://github.com/ggml-org/llama.cpp) and a GGUF model from the Llama, Qwen or Mistral family
  - an API key for OpenAI, Groq or OpenRouter

### 1. Get the code

```bash
git clone https://github.com/Bernuz2003/BernOS.git
cd BernOS
```

### 2. Set up a model

You can use a local model, a remote one, or both.

<details open>
<summary><b>Remote model</b></summary>

Copy the example file:

```bash
cp config/env/bernos.env.example config/env/bernos.env
```

Open `config/env/bernos.env`, add the API keys you have and delete the other `replace-me` lines. Git ignores this file.

</details>

<details>
<summary><b>Local model</b></summary>

1. Put the GGUF file in its own folder under `models/`, next to its `tokenizer.json`. Tokenizers for three models are already included:

   ```text
   models/
   ├── llama3.1-8b/
   ├── qwen2.5-14b/
   └── qwen3.5-9b/
       ├── metadata.json
       ├── tokenizer.json
       └── <your model>.gguf
   ```

2. Create `config/kernel/local.toml` to tell the kernel where `llama-server` is:

   ```toml
   [external_llamacpp]
   executable = "llama-server"   # a command on your PATH, or a full path
   ```

3. Check `max_context_tokens` in the model's `metadata.json`. BernOS asks `llama-server` for the whole window, so lower this value if the model doesn't fit in memory.

You don't need to start `llama-server` yourself: the kernel does it when you load a model.

</details>

### 3. Start the kernel

```bash
cargo run --release -p bernos-kernel-bin
```

The kernel is running when the log shows `BernOS Kernel ready`.

<details>
<summary>The build fails on <code>openssl-sys</code></summary>

The pinned version of `openssl-sys` doesn't support OpenSSL 4. On Arch-based systems, install the `openssl-3` package and point the build to it:

```bash
export OPENSSL_INCLUDE_DIR=/usr/include/openssl-3
export OPENSSL_LIB_DIR=/usr/lib/openssl-3
cargo run --release -p bernos-kernel-bin
```

</details>

### 4. Start the desktop app

In a second terminal:

```bash
cd apps/bernos-workspace
npm ci
npm run tauri dev
```

Load a model from the **Dashboard**, then open **Chats** to start a conversation.

| Page | What it's for |
|---|---|
| Dashboard | Choose and load a model |
| Chats | Talk to agents and inspect their sessions |
| Workflows | Build workflows or start from a template |
| Jobs | Follow running workflows and scheduled jobs |
| Control Center | See the state of the runtime and its resources |
| Models | Browse the available models |
| Settings | Check the connection and manage MCP servers |

## Configuration

Settings are read from these sources; each one overrides those above it:

1. `config/kernel/base.toml`: shared defaults
2. `config/kernel/local.toml`: your machine's settings, ignored by Git ([example](config/kernel/local.toml.example))
3. `config/env/bernos.env`: API keys and other environment variables, ignored by Git ([example](config/env/bernos.env.example))
4. Environment variables set in your shell

The remote models on offer are listed in [`config/providers/remote_providers.toml`](config/providers/remote_providers.toml).

Common environment variables:

| Variable | Default | Purpose |
|---|---|---|
| `BERNOS_PORT` | `6380` | Kernel port; set it for the desktop app too |
| `BERNOS_OPENAI_API_KEY`, `BERNOS_GROQ_API_KEY`, `BERNOS_OPENROUTER_API_KEY` | – | Remote provider keys |
| `BERNOS_LLAMACPP_EXECUTABLE` | from `base.toml` | Command or path for `llama-server` |
| `BERNOS_EXEC_AUTO_SWITCH` | `false` | Choose a local model automatically for each kind of task |
| `BERNOS_SANDBOX_MODE` | `host` | Where the `python` tool runs (see [Security](#security)) |
| `BERNOS_MCP_ENABLED` | `false` | Turn MCP support on |
| `RUST_LOG` | `info` | Log level |

Data created at runtime, including the database, core dumps and logs, is stored in `workspace/`. Agents work in `workspace/files/` by default.

## Security

**Treat BernOS agents as programs running under your user account.** For anything sensitive, use a virtual machine or a dedicated user.

- **Commands run on your machine.** Every chat can use `python` and `exec_command` without confirmation.
- **Files outside the workspace are reachable.** File tools accept absolute paths. Path grants only apply when a session's filesystem boundary is set to `deny_all`; the default is `allow_all`.
- **There is no working sandbox yet.** With `BERNOS_SANDBOX_MODE=container`, the script is created outside the folder shared with Docker, so it fails and, by default, runs on the host instead. Set `BERNOS_ALLOW_HOST_FALLBACK=false` to prevent this. Sandbox mode never applies to `exec_command`, and `wasm` mode is not implemented.
- **Remote models receive your data.** Prompts, file contents and tool results are sent to the provider you choose.

Some protections are always on. The kernel listens only on `127.0.0.1` by default and requires a token that changes at every start. Tool calls are rate-limited, timed out and logged. Web tools refuse host names that resolve to private addresses.

## Talking to the kernel

The desktop app is one client; any program can be another. To send a prompt from the terminal, load a model in the app, then run:

```bash
./kernel_tcp_infer.sh --workspace-root . --prompt "Explain what a kernel does"
```

With a local model, the script can also load it for you. The model ID is the file's path inside `models/`, without `.gguf`:

```bash
./kernel_tcp_infer.sh --workspace-root . --load --model "llama3.1-8b/<file name>" --prompt "Hello"
```

### Protocol

Each request is a one-line header followed by a payload, and the length is in bytes:

```text
<COMMAND> <CLIENT_ID> <LENGTH>\n<payload>
```

Responses start with `+OK` or `-ERR`, and generated text arrives as `DATA` frames. A client authenticates by sending `AUTH` with the token in `workspace/.kernel_token`.

| Group | Main commands |
|---|---|
| Connection | `AUTH`, `HELLO`, `PING`, `STATUS`, `SUBSCRIBE`, `SHUTDOWN` |
| Models | `LIST_MODELS`, `SELECT_MODEL`, `LOAD`, `MODEL_INFO` |
| Agents | `EXEC`, `SEND_INPUT`, `STOP_OUTPUT`, `RESUME_SESSION`, `TERM`, `KILL` |
| Workflows and jobs | `ORCHESTRATE`, `ORCHESTRATION_STATUS`, `RETRY_TASK`, `SCHEDULE_JOB`, `LIST_JOBS` |
| Tools | `LIST_TOOLS`, `TOOL_INFO`, `REGISTER_TOOL` |
| Inspection | `COREDUMP`, `REPLAY_COREDUMP`, `CHECKPOINT`, `RESTORE` |

The full list is in [`crates/bernos-protocol`](crates/bernos-protocol/src/lib.rs), and the JSON schemas are in [`protocol/schemas/v1`](protocol/schemas/v1).

### Example workflow

This is the payload of an `ORCHESTRATE` command. The second task starts when the first one finishes, and receives its result:

```json
{
  "failure_policy": "fail_fast",
  "tasks": [
    {
      "id": "research",
      "role": "Researcher",
      "prompt": "List the main trade-offs between local and cloud LLMs."
    },
    {
      "id": "summary",
      "role": "Writer",
      "prompt": "Turn the research into a one-page summary.",
      "deps": ["research"]
    }
  ]
}
```

## Project structure

```text
BernOS/
├── crates/
│   ├── bernos-kernel/           The kernel: scheduling, inference, tools, storage
│   ├── bernos-kernel-bin/       Kernel executable
│   ├── bernos-kernel-macros/    The #[bernos_tool] macro for defining tools
│   ├── bernos-protocol/         TCP protocol
│   └── bernos-control-models/   Data types shared by the kernel and the app
├── apps/bernos-workspace/       Desktop app
│   ├── src/                     React + TypeScript interface
│   └── src-tauri/               Rust bridge to the kernel
├── config/                      Kernel settings, providers and environment
├── models/                      Local models and tokenizers
├── protocol/                    JSON schemas
├── tools/debug/                 Command-line client and core dump inspector
└── ARCHITECTURE.md              Internal design
```

[`ARCHITECTURE.md`](ARCHITECTURE.md) describes the kernel in depth. It's in Italian, and some sections are behind the code.

## Development

Run the tests:

```bash
BERNOS_OPENAI_API_KEY=test BERNOS_LLAMACPP_EXECUTABLE=/bin/true cargo test --workspace
```

Some tests expect a remote provider and `llama-server` to be configured; these placeholder values are enough.

List and inspect saved core dumps:

```bash
python3 tools/debug/agent_gdb.py list
python3 tools/debug/agent_gdb.py info <dump_id>
```

## Current limits

- **Source checkout only.** The kernel and the app look for their files in the folder they were compiled in, so there is no installable package yet.
- **Single machine.** BernOS is not designed to run across several computers.
- **Partial checkpoints.** `CHECKPOINT` and `RESTORE` save settings and metadata, but don't bring running agents back.
- **Old scripts in `src/`.** The Python client and benchmarks predate authentication and don't work with the current kernel.

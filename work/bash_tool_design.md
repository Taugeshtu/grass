# Task: Bash Process Design for Grass

- [[Grass]], [[Epistemic_Engine]], [[Process_Architecture]], [[System_Engineering]]

## System Context
We are designing the core architecture of **Grass**—a cognition and agent engine built in Rust with a Ratatui TUI.
Grass treats the LLM context window as live working memory (neocortex), performing live epistemic surgery to prevent alignment drift and hallucinations.

### Architectural Foundations
1. **Separation of Concerns**:
   - `State`: Session working memory (`.ass` session files, text buffer, active process runs, flat approval queue).
   - `Resources`: Ambient files/prompts referenced via URI (`workspace` path, `resource_roots[]`).
   - `Processes`: Distinct functional units.
2. **Process Archetypes**:
   - `llm`: Raw context assembly, model invocation, emits invocation requests.
   - `lookup`: Safe read-only resource inspection (files, search, lines).
   - `patch`: File modification via targeted search-and-replace.
   - `bash`: Command execution in the workspace.
3. **PolicyEngine & Invocations**:
   - Processes do not call child processes directly. They emit `InvocationRequest`s.
   - The `PolicyEngine` in Core gates all requests: auto-allows safe lookups, shows diffs for patches, and enforces human confirmation for bash commands before execution.

---

## The Problem: Designing the Bash Process

Bash execution in an agent loop is notoriously fraught with dangerous edge cases and friction.

### Key Dimensions & Seams to Analyze:
1. **Execution Model**:
   - Single-shot subshell (`tokio::process::Command`, `bash -c`) vs. persistent PTY / stateful session / tmux integration.
   - Statefulness: `cd`, environment variables, subshell leakage.
2. **Scoping & Security**:
   - Confining execution to `state.workspace`.
   - Preventing escaping or destructive commands (`rm -rf /`, git-destroying operations).
   - Distinction between `workspace` (where commands run) and `resource_roots` (read-only references).
3. **Interactive Commands & Hanging**:
   - Handling programs that prompt for input on stdin (e.g. `[y/n]`, passwords, `sudo`).
   - Environment flags (e.g., `CI=true`, `DEBIAN_FRONTEND=noninteractive`).
   - Hard mandate: agent must never hang forever on interactive prompts.
4. **Lifecycle, Timeouts & Cancellation**:
   - Handling long-running jobs (e.g. `cargo build`, test suites) vs. runaway loops.
   - Process tree management: ensuring child processes and forks are cleanly killed (`SIGTERM` -> `SIGKILL` on process group).
   - Cancellation triggered by user steering or TUI interrupt.
5. **Streaming vs. Buffering & Context Pressure**:
   - Streaming stdout/stderr live to TUI vs. buffering for LLM output.
   - Output bloat: commands dumping 100,000 lines (e.g. verbose compiler logs) that would blow up the LLM context window.
   - Head/tail truncation and summarizing strategies.
6. **Error Reporting & Exit Codes**:
   - Exit code handling, distinguishing operational error vs tool failure.
   - Packaging results back to the caller's transient state.

---

## Goal for DeepSeek
1. **Deconstruct**: Analyze the seams and failure modes of bash execution in this engine.
2. **Evaluate Consequence**: Rank failure modes by severity (data loss, hang, context corruption, user friction).
3. **Design**: Propose a concrete, elegant architecture for the `bash` process in Rust, detailing:
   - Data structures & configuration.
   - Execution lifecycle (invocation -> policy approval -> spawn -> stream -> terminate -> report).
   - Mitigation mechanisms for the high-consequence failure modes.

# System Architecture Graph

This document details the module boundaries and the exact payloads passing between each component of Grass.

```mermaid
flowchart TD
  subgraph External ["External Workspace & Environment"]
    Editor["User Editor (Helix / Neovim / Zed)"] -->|"edits directly"| Disk_Sheet["Disk: session.ass"]
    Disk_Workspace["Disk: Workspace Files"]
    Model_Endpoint["Inference Server: /v1/completions (Tower / Local)"]
  end

  subgraph Infra ["Infrastructure Layer"]
    FileSitter["FileSitter (Disk Watcher)"]
    Disk_Sheet -->|"fs notify / mtime"| FileSitter
  end

  subgraph CoreSystem ["Grass Core Engine"]
    Core["Core Conductor / Dispatcher"]
    PolicyEngine["PolicyEngine (Gatekeeper)"]
    Extractors["Parameterized Extractors (@, !!, ??, <|tag|>)"]
    ContextAssembler["Context Assembler (Prompt Compiler)"]
  end

  subgraph StateModule ["State (Working Memory)"]
    State["State Substrate\n- sheet: String\n- extractions: Vec<Extraction>\n- referenced_resources: Vec<Resource>\n- process_instances: Map<Id, Instance>\n- pending_invocations: Vec<Invocation>"]
  end

  subgraph Processes ["Process Runners"]
    LLM_Runner["LLM Process Runner"]
    Lookup_Runner["Lookup Runner (Bondage)"]
    Patch_Runner["Patch Runner (Bondage)"]
    Bash_Runner["Bash Runner (OS Muscle)"]
  end

  subgraph CompanionUI ["Grass TUI (Sidecar HUD)"]
    UI["Ratatui TUI Companion\n- Live Thought Stream\n- Approval Gating Prompt\n- Epistemic Working Set HUD"]
  end

  %% Flows & Payloads
  FileSitter -->|"SheetChanged(content: String)"| Core
  Core -->|"write_sheet(updated_content: String)"| Disk_Sheet

  Core -->|"scan(sheet: &str)"| Extractors
  Extractors -->|"Vec<Extraction { extractor, span, payload }>"| Core

  Core -->|"compile(template, &State, &Config)"| ContextAssembler
  ContextAssembler -->|"raw_prompt: String"| Core

  Core -->|"evaluate(InvocationRequest)"| PolicyEngine
  PolicyEngine -->|"Decision: AutoAllow | HoldForTau | Reject"| Core

  Core -->|"spawn(prompt: String, interrupt_rx)"| LLM_Runner
  LLM_Runner -->|"HTTP POST { prompt, stream: true, stop }"| Model_Endpoint
  Model_Endpoint -->|"SSE token chunks"| LLM_Runner
  LLM_Runner -->|"append_token(token)"| State
  LLM_Runner -->|"yields: Vec<Invocation> + Semantic Tags"| Core

  Core -->|"batch dispatch: target, query, range"| Lookup_Runner
  Lookup_Runner -->|"read_file / grep"| Disk_Workspace
  Lookup_Runner -->|"Resource { uri, title, content, provenance: Disk }"| Core

  Core -->|"approved dispatch: target, match, replace"| Patch_Runner
  Patch_Runner -->|"atomic in-place write"| Disk_Workspace
  Patch_Runner -->|"DiffSummary { changed_lines, status }"| Core

  Core -->|"approved dispatch: cmd, cwd: workspace"| Bash_Runner
  Bash_Runner -->|"tokio::process spawn"| Disk_Workspace
  Bash_Runner -->|"Output { stdout, stderr, exit_code, provenance: Sensory }"| Core

  Core -->|"stitches resources, patches sheet, updates status"| State

  UI -->|"UserAction: Approve | Reject | Interrupt | Trigger"| Core
  State -.->|"stealthy read borrow (60 FPS frame tick)"| UI
```

# Architecture: Gap Hunter (The Epistemic Ingress Organ)

## 1. Overview

The **Gap Hunter** is the epistemic gatekeeper organ connecting the Sea of Work to the Sea of Knowledge. It operates on **Work Fission**: whenever a task is created or decomposed into sub-tasks, the Gap Hunter intercepts the emission, queries the `[[Oracle]]` for unstated presuppositions, and anchors missing knowledge as prerequisites before execution can proceed.

---

## 2. Trigger & Protocol Flow

```
[Work Fission Occurs] ──> New Task $W$ Emitted
                              │
                              ▼
 ┌─────────────────────────────────────────────────────────────┐
 │ 1. Oracle Presupposition Query                              │
 │    - Input: Task $W$ + Hot Beliefs on The Sheet.            │
 │    - Prompt: "To accomplish $W$, what else must be known    │
 │      or presupposed that is missing from our beliefs?"      │
 └─────────────────────────────────────────────────────────────┘
                              │
                              ▼
 ┌─────────────────────────────────────────────────────────────┐
 │ 2. Triage & Deduplication                                   │
 │    - Is candidate gap already answered in cold memory?      │
 │      ├── Yes ──> Warm up existing belief to high heat.      │
 │      └── No  ──> Mint as `Precondition` anchor on Task $W$. │
 └─────────────────────────────────────────────────────────────┘
                              │
                              ▼
 ┌─────────────────────────────────────────────────────────────┐
 │ 3. Epistemic Gating & Resolution                            │
 │    - Task $W$ transitions to BLOCKED.                       │
 │    - Spawns a lightweight `ProbeTask` (read file, grep,     │
 │      curl, inspect env) to verify the unknown.              │
 │    - Probe returns stdout ──> Mints fresh `[[Belief]]`.     │
 │    - Precondition satisfied ──> Task $W$ transitions READY. │
 └─────────────────────────────────────────────────────────────┘
```

---

## 3. Progressive Epistemic Saturation

Because tasks decompose recursively (Macro Objective $\to$ Sub-tasks $\to$ Atomic Leaves), the Gap Hunter executes at every tier of the descent:

- **Tier 1 (Macro)**: Surfaces high-level architectural unknowns (e.g., protocol type, database flavor).
- **Tier 2 (Mid-level)**: Surfaces configuration and environment unknowns (e.g., env var names, port bindings).
- **Tier 3 (Atomic Leaf)**: Arrives at leaf execution with the surrounding belief space saturated with ground-truth facts.

---

## 4. Failure Modes & Human Steerability

- **Oracle Blindspot Failure**: If the Oracle misses a gap, the task executes speculatively. If it fails, runtime errors trigger reactive contention probes.
- **Transparent Human Override**: Because gaps and preconditions are explicit graph nodes (not hidden token traces), the human collaborator can inspect, inject, or dismiss gaps directly on The Sheet.

# Architecture: Objective-Reaching (The Sea of Work)

## 1. Overview

The **Objective-Reaching System** is the intentional, teleological substrate (The Sea of Work). While the Sea of Knowledge tracks _what is believed to be true_, the Sea of Work tracks _what needs to be accomplished_ to transform the current state into the target state.

---

## 2. Core Entities (Draft Conceptualization)

- **Objective**: The terminal goal or success state, defined with an explicit completion oracle (how we know we are done).
- **Task / Work Node**: An atomic unit of operational action (investigative probe or instrumental mutation).
- **Invariant**: Hard constraints that must never be broken during execution (e.g., resource limits, API boundaries).
- **Trajectory / Plan**: A directed acyclic graph (DAG) of tasks representing a candidate path to the objective.

---

## 3. The Inter-Sea Interface Dynamics

The two seas remain structurally distinct, communicating across three explicit dynamic bridges:

```
┌────────────────────────────────────────┐         ┌────────────────────────────────────────┐
│           SEA OF KNOWLEDGE             │         │              SEA OF WORK               │
│               (Beliefs)                │         │                (Tasks)                 │
├────────────────────────────────────────┤         ├────────────────────────────────────────┤
│                                        │         │                                        │
│  [Belief A] (Credence: Plausible)      │ <────── │  [Task 1] (Precondition: Belief A)     │
│       │                                │ (Anchor)│       │                                │
│       ├── Tension / Contention Erupts! │ ──────> │       └── [Probe Task] Spawned!        │
│       │                                │(Reflex) │                                        │
│       ▼                                │         │                                        │
│  [New Sensory Observation]             │ <────── │  [Task 2] (Mutates Disk State)         │
│                                        │ (Splash)│                                        │
└────────────────────────────────────────┘         └────────────────────────────────────────┘
```

### A. Precondition Anchors (Work $\to$ Knowledge)
- A task declares required belief preconditions:
  ```rust
  struct Precondition {
      target_belief_id: String,
      min_credence: Credence, // e.g. Plausible or RockSolid
  }
  ```
- If the target belief's credence in the Knowledge Sea falls below `min_credence`, the task is marked **BLOCKED**.
- When the belief reaches the required credence, the task transitions to **READY**.

### B. Reflexive Work Generation (Knowledge $\to$ Work)
- When high contention (potential energy) develops between conflicting beliefs in the Knowledge Sea, a shockwave triggers the Sea of Work.
- Downstream tasks relying on the contested beliefs are paused.
- A **Probe Task** is automatically synthesized in the Sea of Work to run a targeted check and discharge the tension.

### C. Instrumental State Mutation (Work $\to$ Knowledge)
- When an instrumental task modifies reality (edits a file, runs a build), the tool execution output splashes back into the Knowledge Sea.
- This creates a high-credence **Sensory Belief**, which ripples through the spring relaxation engine and unblocks downstream task preconditions.

---

## 4. FAFO Calculus & Reversibility Gates

The Sea of Work decides how much certainty is required before taking action based on the **Revert Cost**:

- **Two-Way Doors (Revert Cost $\approx 0$)**:
  - The task modifies isolated code or runs non-destructive trials.
  - Requires only low-to-moderate credence (`Plausible` or `WildGuess`). Fast empirical execution beats endless armchair deliberation.
- **One-Way Doors (High Revert Cost)**:
  - The task alters schemas, deletes data, or triggers irreversible external mutations.
  - Requires high credence (`RockSolid`) across all preconditions, mandating explicit verification probes before proceeding.

# Architecture: Ceremony Governor (Busywork Throttle)

## 1. Overview

The **Ceremony Governor** is a dynamic throttle on the system's epistemic loop. It monitors the ratio between _ceremony_ (epistemic probes, gap analysis, contention audits, read-only sweeps) and _instrumental progress_ (disk mutations, patches, state advancements). 

Its purpose is to prevent recursive verification loops and bureaucratic paralysis—stopping the system from endlessly checking checks instead of doing real work.

---

## 2. Core Metric: The Ceremony Ratio

The governor tracks activity over a sliding window of operational steps:

```rust
struct CeremonyMetrics {
    window_size: usize,          // e.g. 20 steps
    ceremony_steps: u32,         // Probes, Gap Hunter queries, tension audits
    instrumental_steps: u32,     // Successful patches, file writes, state advancements
}

impl CeremonyMetrics {
    pub fn ratio(&self) -> f32 {
        self.ceremony_steps as f32 / (self.instrumental_steps as f32 + 1.0)
    }
}
```

- **Ceremony Actions**: Spawning `ProbeTask`, querying Oracle for presuppositions, running non-mutating lookups, evaluating belief contention.
- **Instrumental Actions**: Applying patches via `Patch_Runner`, running mutating bash tasks, satisfying task objectives.

---

## 3. Governor States & Interventions

```
[Ratio <= Threshold] ──> NOMINAL: Unrestricted probing & epistemic gating
         │
         ▼ (Spike in consecutive read/probe loops without mutations)
[Ratio > Warning]   ──> THROTTLED:
                         - Cap recursive Gap Hunter depth (no probes-of-probes)
                         - Force speculative execution on two-way doors (FAFO)
                         - Clamp spring relaxation passes in Belief Network
         │
         ▼ (Sustained zero progress + high ceremony)
[Ratio > TripLimit]  ──> TRIPPED:
                         - Pause automated task generation
                         - Surface blocking contention to Companion UI (HoldForTau)
```

---

## 4. Inter-Sea Mechanics

- **Sea of Knowledge Dampening**: If belief tension between contradictory nodes fails to resolve after $N$ probe cycles, the governor forces a temporary truce—freezing reflexive probe generation for that cluster.
- **Sea of Work Bypass**: For two-way doors (low revert cost), the governor overrides `BLOCKED` preconditions, forcing tasks into execution to obtain ground-truth sensory feedback rather than deliberating.
- **Anti-Recursion Gate**: Forbids `ProbeTask` instances from spawning child `ProbeTask` instances.

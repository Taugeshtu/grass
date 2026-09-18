# Architecture: The Belief Atom

## 1. Overview

The `[[Belief]]` is the fundamental epistemic atom of The Sheet (within the Sea of Knowledge). It represents a single unit of mental model held by the system, tracking its proposition, subjective certainty, provenance, recency, and weighted coupling to other beliefs.

---

## 2. Structure

```rust
struct Belief {
    // Unique identifier & timestamp
    id: String,                  // e.g. "belief_server_port"
    created_at_step: u64,        // Step index / timestamp for recency tracking
    
    // Core proposition
    proposition: String,         // e.g. "The HTTP server listens on port 8081"
    
    // Epistemic state
    credence: Credence,          // RockSolid | Plausible | WildGuess | Refuted
    provenance: Provenance,      // Sensory | Oracle | Disk | User | Inferred
    
    // Local Epistemic Coupling (Springs)
    // Directed weighted bonds to other beliefs in the mesh
    connections: Vec<BeliefEdge>,
}

struct BeliefEdge {
    target_belief_id: String,
    coupling: f32,               // 0.0 to 1.0 (spring stiffness / dependence strength)
    relation: EdgeRelation,      // Supports | Qualifies | Contradicts
}

enum Credence {
    RockSolid,   // Verified by direct, recent sensory evidence
    Plausible,   // Supported by priors, code inspection, or strong inference
    WildGuess,   // Speculative hypothesis or weak hunch
    Refuted,     // Drained to near-zero by hard counter-evidence
}

enum Provenance {
    Sensory,     // Direct command execution stdout / exit code
    Disk,        // File contents read from workspace
    Oracle,      // Large model prior / common-sense proposal
    User,        // Explicit user mandate or declaration
    Inferred,    // Derived via logical connection from other beliefs
}

enum EdgeRelation {
    Supports,    // Target provides positive grounding/evidence
    Qualifies,   // Target narrows scope or specifies conditions
    Contradicts, // Target is in direct logical tension with this belief
}
```

---

## 3. Epistemic Behavior

- **No Rigid Version Trees**: Beliefs exist as persistent nodes in the mesh. When new evidence arrives, a new belief is dropped into the graph, and the physics relaxation engine updates the network's energy state.
- **Dynamic Credence Drain**: When a connected belief is refuted, tension across the coupling spring drains the dependent belief's credence proportionally to coupling strength.
- **Recency & Filtering**: When projecting the Sheet for a task, stale and low-credence beliefs are filtered out mechanically rather than manually deleted.

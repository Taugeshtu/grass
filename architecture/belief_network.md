# Architecture: The Belief Network (The Sea of Knowledge)

## 1. Overview

The **Belief Network** is the backend substrate representing the system's world model (The Sea of Knowledge). It operates not as a static knowledge base, but as an **Epistemic Physics Engine** where beliefs act as masses, dependencies act as coupling springs, and contradictions generate potential energy (tension).

---

## 2. Mesh Mechanics & The Physics Model

```
       [Sensory Belief D] (High Mass, Recent)
           │
           ├── (Contradicts: Tension High!) ──> [Belief A] (Draining Credence)
           │                                        │
           └── (Supports: Stiff Spring)             └── (Coupling: 0.8)
                    │                                    │
                    ▼                                    ▼
              [Belief C] (Lifted)                  [Belief B] (Falling)
```

- **Masses (Beliefs)**: Each belief carries a credence level and recency weight.
- **Springs (Coupling Edges)**: Define how tightly one belief leans upon another ($0.0 \to 1.0$).
- **Contention Energy (Cognitive Dissonance)**: When two high-credence beliefs contradict each other, the spring between them is under maximum stretch.

---

## 3. Ingestion & Relevance Matching (Coarse Posterization)

When a tool returns raw sensory stdout and a new belief is minted:

1. **Coarse Slicing / Posterization**: The proposition is mapped into 10–20 broad domain/entity buckets (e.g., `fs_layout`, `network_ports`, `build_config`, `api_types`) to avoid $O(N^2)$ pairwise sweeps.
2. **Local Tension Audit**: A micro-evaluator compares the new belief against existing beliefs within the matched bucket:
   - Does it support an existing belief? $\to$ Add `Supports` edge.
   - Does it qualify an existing belief? $\to$ Add `Qualifies` edge.
   - Does it clash with an existing belief? $\to$ Add `Contradicts` edge with high tension.

---

## 4. Spring Relaxation Dynamics

Rather than trying to calculate a closed-form logical proof across the entire graph, the network performs an iterative **relaxation step** (similar to game physics):

- **Step 1 (Anchor Insertion)**: New sensory observations drop in with high gravitational mass.
- **Step 2 (Tension Drain)**: Clashing older beliefs take immediate hits to their `Credence`.
- **Step 3 (Propagation)**: As an older belief drains, the springs connecting it to downstream beliefs go slack, eroding their credence proportionally to their coupling weight.
- **Step 4 (Equilibrium)**: After 2–3 propagation passes, the network settles into a new stable energy state.

---

## 5. Beliefs in Contention as the Exploration Engine

- Contradictory beliefs are intentionally kept alive in tension rather than immediately deleted.
- High-tension zones in the mesh light up the **Heat Map**.
- This tension signals to the Sea of Work where certainty is shaky and where a targeted probe will yield the highest value of information.

---

## 6. Projection & Rendering

The backend network is never dumped in its entirety into an LLM prompt. Instead:
- **Filtering**: Nodes with `Credence: Refuted` or high staleness are filtered out automatically.
- **Sub-graph Projections**: The system extracts a 1–2 hop subgraph around the active task focus and serializes it into a focused, human-readable Markdown narrative tailored for specific agent protocols.

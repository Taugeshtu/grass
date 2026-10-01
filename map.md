# MacroAI Conceptual Map & Glossary

This document serves as the conceptual map and operational glossary for MacroAI workflows, multi-model orchestration, and cognitive blackboard architectures.

---

## The Substrate

- **[[Sheet]]**: The central, structured, and malleable blackboard representing the working state of an active problem-solving session. Holds verified data, active hypotheses, and pending work. Modified strictly via atomic diffs and typed patches, never monolithic overwrites.
- **[[Collaboration Scratchpad]]**: The prompt-facing presentation of the [[Sheet]]. The LLM interacts with this as its immediate shared working area.

---

## Epistemic Atoms (The Sheet Entities)

- **[[Fact]]**: A proposition grounded in hard ground-truth (e.g., direct file reads on disk, tool execution outputs, compiler exits, or explicit user mandates). High certainty, verifiable, immutable once validated.
- **[[Claim]]**: An asserted statement or deduction that lacks direct grounding or proof. Carries assumptions and an estimated confidence level; must be verified before high-blast-radius execution.
- **[[Synthesis]]**: An aggregated, higher-order conceptual model or solution draft formed by connecting multiple facts and claims. Evolves iteratively as the Sheet is refined.
- **[[Task]]**: An atomic, verifiable unit of work situated inside the dependency graph (DAG) on the Sheet. Explicitly tracks prerequisites, blast radius (one-way vs. two-way door), and validation criteria.

---

## Taste & Steering

- **[[Taste]]**: The cognitive posture and aesthetic steering subsystem. Governs the behavioral mode, tone, epistemic caution, and exploratory divergence of reasoning rather than raw factual correctness.
- **[[Vibe_Steering]]**: The inference-time process of expanding short candidate token branches (e.g., 48-thread micro-bursts over 5–10 tokens), measuring their stylistic/epistemic characteristics, and collapsing the best-fitting branch back into the main trunk.
- **[[Guide]]**: The macro-level observer that inspects the whole Sheet and current task objectives. Dynamically sets the target vibe vector and cognitive posture dial (e.g., high-entropy brainstorming vs. low-entropy formal specification).
- **[[VibesEvaluator]]**: The fast, lightweight metric extractor that scores candidate micro-tails along defined axes (entropy/surprise, lexical density, conformity vs. deviation, hedging vs. assertiveness).

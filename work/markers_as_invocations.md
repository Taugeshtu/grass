# Markers as Invocations & Provenance Spans

- [[Grass]], [[Epistemic_Engine]], [[Maybe: Provenance]]

Preserved thought from early architecture discussion:

- Buffer markers (e.g. `@grass do thing`) could theoretically be first-class `InvocationRequest`s emitted by human actor.
- Requires span-based resource referencing (e.g. `file://session.ass#L10-L15`) and fine-grained provenance tracking.
- Deferred for v1 to avoid buffer-synchronization hell (handling user backspaces, live edits, and re-saving while invocations are pending).

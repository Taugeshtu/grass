# Oracle Questions, Assertions & Sheet Compactor

- [[Grass]], [[Epistemic_Engine]], [[Maybe: Compactor]]

## Concept Notes

1. Questions for Oracle (`??oracle <question>`):
   - Asking the Oracle / consulting large model priors directly from the notebook.
   - Symmetrical to `??tau <question>` (agent asking user) and `??<topic>` (general inquiry).

2. Assertions (`!!<claim>`):
   - Pinned claim or high-conviction proposition.

3. Inline Context Preservation:
   - Extracted tags (hypotheses, inferences, questions) remain inline in the `.ass` buffer during context assembly.
   - Surrounding text, bullet hierarchy, and proximity to answers provide the context the model needs.
   - State still indexes them in `extracted_tags` for TUI tabs and Core awareness.

4. Sheet Compactor / Nice-ificator (Post-v1):
   - Epistemic maintenance process.
   - Sweeps resolved Q&A threads and replaces them with verified claims and file pointers.

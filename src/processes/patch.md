# patch process wireframe

patch_process:
- archetype: "patch"
- safety: mutating (policy engine shows diff preview; requires tau approval)
- input_args:
  - target_file: string # path to file to edit
  - target_content: string # exact unique substring to replace
  - replacement_content: string # new text to substitute

execution:
- resolve target_file inside state.workspace
- verify target_content exists exactly once in file
  - if zero occurrences: fail with not_found
  - if >1 occurrences: fail with ambiguous_match (must be unique)
- perform atomic in-place replacement
- emit diff to state/UI

output:
- diff_summary: string # lines changed
- status: [ok, match_error, io_error]

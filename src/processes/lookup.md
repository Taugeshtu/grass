# lookup process wireframe

lookup_process:
- archetype: "lookup"
- safety: read_only (auto-approved by policy engine)
- input_args:
  - target: string # relative or absolute path to file or dir
  - query: optional<string> # text/pattern to grep within target
  - radius: optional<usize> # context lines around match (default: 5)
  - range: optional<[usize, usize]> # 1-indexed line slice [start, end]

execution:
- resolve target against state.workspace or state.resource_roots
- if target missing or outside roots: reject with error
- read content via Bondage tool_lookup logic
- register fetched file content into state.referenced_resources

output:
- content: string # matched lines, slice, or dir listing
- status: [ok, not_found, out_of_bounds, error]

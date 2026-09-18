# file reference extractor wireframe

file_extractor:
- input:
  - buffer: string
- output:
  - file_references[]:
    - raw_path: string # path following '@', e.g. "/src/main.rs" or "docs/spec.md"
    - span: [start, end] # byte offsets of the entire '@path' in buffer

logic:
- match marker: '@' preceded by whitespace or start of line, followed by '/' or relative path containing '.' (e.g. "@/path/file.rs" or "@src/main.rs")
- exclude: known process tags matched by tag_extractor (e.g. "@grass", "@coder")
- trim trailing prose punctuation (',', '.', ';', ':', ')')
- pure function: extracts candidate paths and byte spans without touching disk

validation (handled by Core via DataProvider):
- Core resolves raw_path against state.workspace and state.resource_roots
- if file exists: marked as valid resource for context assembly
- if file missing: skipped or flagged as broken reference

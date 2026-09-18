# tag extractor wireframe (parameterized scanner)

tag_extractor:
- config input:
  - prefix: string # exact marker token, e.g. "@coder", "@oracle", "!!", "??"
  - terminators[]: string # boundary tokens, e.g. ["\n\n", "\n#", "\n"]
- runtime input:
  - buffer: string
- output:
  - matches[]:
    - prefix: string # the marker that matched (e.g. "@coder")
    - span: [start, end] # byte offsets of entire matched segment
    - payload: string # content after prefix up to terminator

logic:
- find prefix preceded by whitespace or start of line
- scan forward until first occurrence of any terminator in terminators[] or EOF
- payload is text between end of prefix and terminator (trimmed of leading whitespace)
- pure function: one scanner in Rust powers all tag extractions directly

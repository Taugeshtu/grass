# file_sitter wireframe (resident disk session watcher)

file_sitter:
- role: resident background worker (watches session.ass, debounces saves, pokes Core)
- init:
  - sheet_path: PathBuf
  - core: CoreHandle # channel handle to Core actor
  - debounce: Duration # e.g. 50ms
- internal_state:
  - last_seen_hash: u64

loop:
- listen for fs notify events on sheet_path (via notify crate)
- on Modify/Create event:
  - wait debounce window (settles rapid editor writes)
  - read file: content = fs::read_to_string(sheet_path)
  - check hash(content) == last_seen_hash:
      - true: skip (kills echo when Core wrote @_done to disk!)
      - false:
          last_seen_hash = hash(content)
          core.sheet_changed(content).await

> brain surgery on your favorite LLM, now in text editor of your choice!

## why grass

Because smol local model have smol brain and get confuse when step-harness tries stuffing it with too many tokens. Append-only chat log is 80% model's rambling hallucination, of which useful is only a small fraction and tool calls. User's input gets buried in the scroll, in a dotfile fuck knows where. Cache hits are good for a hyperscaler. For small (local) models, treating context window as (appropriately) model's entire working set memory, and abiding by GIGO seems like a better idea.

## how grass

Sacrifice prompt caching, open up entirety of the prompt for editing. Add ergonomics by file-sitting and watching for markers/tags instead of providing yet-another-conversational-TUI.

## Usage

quick-jump (not overwhelming) instructions how to use

---

## Install

installation instructions; maybe you need Dependencies section, maybe you don't. For rust, I like this blurt:

Build & install with cargo:
```bash
cargo install --git https://github.com/Taugeshtu/grass --root ~/.local
```

_Alternatively:_
```sh
# navigate to where you want it to live, for example, ~/Applications/Gits
git clone https://github.com/Taugeshtu/grass
cd grass
cargo install --path . --root ~/.local
```

!!qwen: The current "why" block is 80% there; the missing 20% is the named enemy ("chat log paradigm"), the structural reason it exists (cache hits), and the small-model physics (context window = working memory, not a scrollback buffer).
!!qwen: The "how" block is correctly scoped to the interaction model; the architecture docs carry the internal engine. One bridging sentence about the sheet materializing the model's epistemic state would connect the two without overloading the README.
!!qwen: The "why" block needs one named-enemy sentence (chat log paradigm + cache-hit incentive) and one small-model-physics consequence sentence to go from 80% to complete. The "how" block needs one bridging sentence connecting the sheet to the model's epistemic state.

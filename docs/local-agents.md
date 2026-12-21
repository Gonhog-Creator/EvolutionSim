# Local coding and review

From a PyCharm terminal at the repository root, start Ollama and use Python 3.10 or later. Install the model weights once with `ollama pull qwen2.5-coder:7b` and `ollama pull qwen3:8b`. Jobs call only the loopback Ollama API, use one model at a time and request unloading after each answer. There is no API key, hosted model fallback or automatic push.

```powershell
python tools/local_agent.py review src/main.rs "Find a concrete startup issue, if any."
python tools/local_agent.py code src/lib.rs --lines 1-4 "Mention that the library is shared with the desktop app in the module comment."
```

Limit the excerpt to the relevant lines. The coding model proposes one replacement. Inspect the printed patch before applying it with `git apply "PATH_FROM_OUTPUT"`. Recheck the diff and run the relevant checks from AGENTS.md. Reviews use only the supplied excerpt. Neither model sees the whole repository. Use a larger review for changes to physics, inheritance, saves, randomness or benchmarking.

For trusted edits to src/*.rs on a clean tracked checkout, add `--check` to compile the proposal with Cargo offline in a temporary local clone. This runs build tools with your user permissions. The clone isolates file changes and is not a security sandbox. The first check builds dependencies and can take several minutes. Failed compilation or an ambiguous replacement allows up to three total attempts. Check logs, copies and patches stay under target/local-jobs. Shared build artifacts stay under target/local-agent. Cargo check does not establish behavioral correctness.

Run jobs directly in the terminal to avoid hosted orchestration usage. In a hosted chat, explicitly request local delegation for simple edits. Hosted planning and review still count. Avoid running inference while measuring simulation performance.

# Local coding and review

From a PyCharm terminal at the repository root, start Ollama and use Python 3.10 or later. Install the model weights once with `ollama pull qwen2.5-coder:7b` and `ollama pull qwen3:8b`. Jobs call only the loopback Ollama API, use one model at a time and request unloading after each answer. There is no API key, hosted model fallback or automatic push.

```powershell
python tools/local_agent.py review src/main.rs "Find a concrete startup issue, if any."
python tools/local_agent.py code src/lib.rs --lines 1-4 "Mention that the library is shared with the desktop app in the module comment."
```

Limit the excerpt to the relevant lines. The coding model proposes one replacement. Inspect the printed patch before applying it with `git apply "PATH_FROM_OUTPUT"`. Recheck the diff and run the relevant checks from AGENTS.md. Reviews use only the supplied excerpt. Neither model sees the whole repository. Use a larger review for changes to physics, inheritance, saves, randomness or benchmarking.

For trusted edits to src/*.rs on a clean tracked checkout, add `--check` to compile the proposal with Cargo offline in a temporary local clone. This runs build tools with your user permissions. The clone isolates file changes and is not a security sandbox. The first check builds dependencies and can take several minutes. Failed compilation or an ambiguous replacement allows up to three total attempts. Check logs, copies and patches stay under target/local-jobs. Shared build artifacts stay under target/local-agent. Cargo check does not establish behavioral correctness.

Run jobs directly in the terminal to avoid hosted orchestration usage. In a hosted chat, explicitly request local delegation for simple edits. Hosted planning and review still count. Avoid running inference while measuring simulation performance.

## The three-tier agent fleet

You pay for Windsurf (Cascade) and Codex. You also have unlimited local inference through Ollama. The goal is to spend hosted tokens only where they earn their cost, and let the free tiers absorb volume work.

| Tier | Engine | Cost | Best at | Worst at |
|---|---|---|---|---|
| **Local swarm** | `tools/local_agent.py` over Ollama (`qwen2.5-coder:7b`, `qwen3:8b`, or the `evolsim-*-32k` variants) | Free, private, offline | Bounded reviews of a line range, single-replacement patches, docs tweaks, grep-and-summarize sweeps, drafting tests | Whole-repo reasoning, multi-file changes, ambiguous tasks |
| **Cascade / Windsurf** | This IDE panel and remote Cascade agents (e.g. SWE-class models) | Subscription, per-credit | Multi-file implementation, debugging with tests, golden-snapshot work, anything needing workspace tools | Cheap mechanical edits — wasteful here |
| **Codex** | ChatGPT Codex (web tasks or IDE extension) | Subscription | Parallel independent tasks on branches, PR-style chunks, second-opinion review of a diff | Interleaved work on the same dirty tree as Cascade |

## Routing rules

- **Default to local.** If the task fits in one file excerpt (~12k chars), send it to `local_agent.py`. Reviews cost nothing, so run them liberally.
- **Batch local reviews as a swarm.** Launch several `review` jobs in parallel terminals against different `--lines` windows of a big file (e.g. `src/sim.rs` 0-800, 800-1600, ...). Each job is independent and unloads its model when done. Collect the findings, then bring only the confirmed ones to a hosted agent.
- **Use Cascade for connected work.** When a change crosses files, needs test runs, or touches determinism (RNG, saves, goldens), do it here. Write the prompt like the roadmap's commit format: cite the task ID, files, and the verify command.
- **Use Codex for parallel branches.** Give Codex self-contained tasks that produce a branch/PR: "add a regression test for X", "migrate fixture docs for Y". Keep it off files you are actively editing in Cascade to avoid merge friction.
- **Never pay for what local does.** Renames, comment updates, "does this function have a bug" questions, summarizing a subsystem — all local.

## Running a local swarm safely

```powershell
# Terminal 1..N — parallel bounded reviews of one big file
python tools/local_agent.py review src/sim.rs --lines 1-400    "List concrete defects only. Quote lines."
python tools/local_agent.py review src/sim.rs --lines 400-800  "List concrete defects only. Quote lines."
python tools/local_agent.py review src/sim.rs --lines 800-1200 "List concrete defects only. Quote lines."
```

- Each call uses `keep_alive=0`, so parallel jobs queue on the GPU rather than holding all models resident. Two to four concurrent jobs is comfortable on this machine.
- Local models see only the excerpt you pass. They cannot run tests — treat their output as leads, not verdicts.
- For `code` jobs, always read the printed diff; apply with `git apply`, then run the focused test before committing.

## Suggested division for ECO-10C

- **Local:** re-check the veto window and placement paths per line range; draft CSV header docs; review each hosted diff before commit.
- **Cascade:** the isolation tests themselves (they need compile + test cycles), pending-arrival save continuity, any `sim.rs` behavior change.
- **Codex:** an independent branch drafting the telemetry fix for reef bud leaf counting (the open ECO-10B item), reviewed before merge.

## Standing constraints (from AGENTS.md — apply to every tier)

- Reproduce with a seed and tick count; preserve failing seeds.
- Fixed sim time only — diagnostics must not consume `SimRng`.
- Never run local inference during performance measurement.
- Review generated diffs before applying; never push without the owner.
- Hosted agents must say explicitly when a verify step needs a GUI they cannot open.

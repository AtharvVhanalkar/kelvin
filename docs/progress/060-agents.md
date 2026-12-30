# Assembly agent work

CLI commands and script calls are wired to the shared loader, checks, traces, parts and renderer. Script edits use provisional outputs and the review gate. Agent paths are limited to the assembly folder. The CLI accepts explicit external links.

Pending proof on kelvin-a60. Shared wiring and fit are stubs at 8905381a47. Still to do: crew copies and merge, Reviewer, interface plan, render and replay evidence.

The Relay replay on kelvin-a60 passed in 2 s. Two Layout jobs wrote separate marks, one Reviewer accepted, both boards reached the destination, Undo removed acceptance and a later edit invalidated delivery. The first picture (~/kelvin-build/060/agents/relay.png) showed two plates and eight screws. The box has no stock 3D shapes. Wiring landed after this replay. Still to prove: fault, clash, access refusal, new product and final gates.

The second image, ~/kelvin-build/060/agents/marked.png, shows main in orange and all eight screws hidden. CLI picture and the reply renderer use the same scene. Initial workspace check passed. Four words failures came from pcm_dialog (2), checks/library and tools/snap_grid. The first source check flagged host.rs at 1,001 lines and stale theme data. Consolidated imports in host.rs. Rebuild the source checker before the final run.

Signed run, only after owner approval, on a copy of the example: kelvin crew run Chief "Have two Layout helpers put LEFT and RIGHT on main and output respectively. Preserve the cable map. Ask Reviewer to check both boards and the assembly. Show the result." --project "$PWD/tools/assembly/example/relay.kelvin-assembly"

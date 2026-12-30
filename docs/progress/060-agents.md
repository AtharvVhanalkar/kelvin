# Assembly agent work

060-agents adds CLI, scripts, MCP, assembly replies, private product jobs, per-board helpers, Reviewer acceptance, one delivery and undo. A private job requires all links inside the assembly folder. A direct CLI check can follow explicit external links. A merged result that differs from the reviewed files loses its acceptance.

On kelvin-a60 the Relay replay ran two Layout helpers at once, rejected a broken map, accepted the repair, delivered both boards and undid the delivery. A main-board clash left output untouched until resolution. Changing a reviewed board blocked delivery. An outside project failed by path. A new chat made and reopened two projects.

With six stock STEP models, CLI and script traces matched all four CSV pairs. The clean product had zero findings. Breaking the cable gave exit 1 and two errors. A preview cleared both without writing either board. Project access pins and symlink escapes were refused. MCP returned the highlighted output connector with screws hidden. Images are in ~/kelvin-build/060/agents/.

Merged 060-snap for Case and the script help interface. Inspected agents-chat.png (both boards in the reply) and mcp-product.png (output:J2 marked). Six stock models came from the Windows KiCad install. Missing shapes otherwise appear as unchecked.

Removing the review stamp comparison on the box made crew product fail with “Stale review allowed”. Restored it. The first full crew run passed 13/14. Shortened the view instructions after a 619-token helper launch. Final gates pending. No paid provider run.

Signed run, only after owner approval, on a copy of the example: kelvin crew run Chief "Have two Layout helpers put LEFT and RIGHT on main and output respectively. Preserve the cable map. Ask Reviewer to check both boards and the assembly. Show the result." --project "$PWD/tools/assembly/example/relay.kelvin-assembly"

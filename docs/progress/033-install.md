# Agent installation for 0.3.3

The baseline Linux build finished in 4m17s. The Accounts scene showed Get it, which opens the provider page. The lane now runs the official installers off the UI thread, checks the installed program, and scans both account lists again. The shell path is read once and passed to detected agents.

Pending checks include the isolated Linux install and failure cases, the three Accounts scenes, the source checks, and GitHub Actions run 52797716799 on macOS and Windows. Remove the temporary probe and workflow before merging. The separate Windows lane controls whether Codex is offered.

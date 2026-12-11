For each development task, follow this workflow without exception:

1. Create a dedicated directory: `.agents/plans/plan-<yyyy-MM-dd>-<NNN>/` where NNN is an increasing number.
2. Save the original task prompt verbatim as `initial-prompt.md`.
3. Before writing code, create `plan.md` with the implementation plan.
4. After implementation, create `result.md` with the changes made, validation performed, and all questions and answers from the conversation.

**NEVER** modify the code written by another git user.

Implementation notes:

- **No undocumented panics.** If a function can panic, say so in its doc comment and say when.
- Every public item carries a doc comment that says what it guarantees.
- Make atomic, conventional commits.
- Before committing, `cargo fmt --all` must pass. If it does not pass, and the latest commit is not authored by the current user, make a single commit: `style: format code`.


**resources**

- https://github.com/tridoz/AP-clions-project-2026 | our working repo, read and write if asked by user
- https://github.com/SharedCode-UniTn-AP-2026/Common_Code-AP_2026 | the common library, READ ONLY
- https://github.com/SharedCode-UniTn-AP-2026/AP-archipelago-protocol | the up to date common protocol file, READ ONLY
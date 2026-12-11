# Plan

1. Verify `700e59a` is HEAD of `main` on Common_Code-AP_2026 and that it adds the `messages` crate.
2. Replace every `rev = "..."` for the common code in all `Cargo.toml` files (only the root workspace manifest has them) with `rev = "700e59a"`.
3. Read the `messages` crate to summarize its API and enums for the user.
4. Run `cargo test --workspace`; report any breakage.
5. Write `result.md`.

# Auro architecture agent rules 

Docs, interface text and comments use no em dashes, en dashes or middle dots.
DO NOT be overly helpful and do not do anything that you are not specifically asked to, confirm whether the user wants to.

## Keep it lean
1. File names say what the file does: `flood_fill_areas.rs`, not `utils.rs`.
2. Find code with `ls`, not `grep`. If `ls` doesn't tell you, rename the file.
3. Every file stays under 1000 lines. Split by job before you hit it.
4. One folder per feature, named after it, so you open only that folder.
5. A converter for old files is a separate app. You will not work on it.

## Modules
6. Every feature is a plugin: it registers itself with the app.
7. Apps never depend on other apps, only on the shared core. The one
   exception is separate bridge scripts that let apps talk to each other.

## Keep it safe
8. OS code lives only in `sue-platform`.
9. All edits to user data are undoable.
10. Commit or push only when asked.

## Localization
The `.ftl` files live in a separate repo. Ask the user for them before you
`git push`.

## Running cargo
Agents don't run cargo, to save tokens. Write a script, ask the user to run
it, and have them report any warnings or errors.

**Everyday script:**

```bash
cargo run -p sue
```

**Pull request script:**

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p sue -- --self-check
```

## Before you push
Every time you `git push`, ask the user whether it will become a pull
request. If it will, have them run the pull request script and confirm
there are no warnings before you push.

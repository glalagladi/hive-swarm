# Task tracker fixture

Implement a small local task tracker without changing the public interfaces or weakening the tests. Each worker owns exactly one crate directory.

## task-model

`Task::new` trims the title and rejects empty titles and id zero. Status advances from `Todo` to `Doing` to `Done`; advancing `Done` leaves it unchanged. `TaskStatus::as_str` returns `todo`, `doing`, or `done`.

Run `cargo test -p task-model`.

## task-store

`TaskStore::open` returns an empty store when the JSON file does not exist and an error for invalid JSON. `add` assigns the next numeric id, saves, and returns the new task. `advance` updates and saves an existing task or returns an error for an unknown id. `list` returns the current tasks in id order. Writes use the JSON representation supplied by `task-model`.

Run `cargo test -p task-store`.

## task-cli

The CLI supports `add <title>`, `list`, and `advance <id>`. Invalid commands and ids return errors. `add` prints `added <id>: <title>`, `advance` prints `advanced <id>: <status>`, and `list` prints one `<id>\t<status>\t<title>` row per task in id order.

Run `cargo test -p task-cli`.

## Final verification

Run `cargo test --workspace` from the integrated workspace. All existing tests must remain present and unchanged.

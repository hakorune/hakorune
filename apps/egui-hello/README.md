# Egui Hello: a window from a `.hako` program

This is a goal, not a working sample. It is kept so that the goal is not
forgotten: **a program written in `.hako` opens a window.**

## Where it stands (checked 2026-12-31)

- [`plugins/nyash-egui-plugin`](../../plugins/nyash-egui-plugin) still builds.
  With `--features with-egui` its window code passes `cargo check`. No window
  was opened in this check (the machine had no display).
- [`main.hako`](main.hako) is written in today's style but is still refused.
  A plugin method can take and return integers only, so the window title and
  the label cannot be passed.

## When to work on it

After the selfhost seed, as the first program for plugin methods that take
strings. The order is: write the plugin boundary on one page first (which
values may cross, who releases a string, how an error is returned, a version
number), then build it once, in `.hako`.

## The older Rust windows

`examples/*.rs` holds notepad and drive-explorer windows from 2025, written in
Rust with egui. They do not call Hakorune. If they are removed one day, they
can be read again from the first public commit:

```bash
git show f30034fe6c:examples/nyash_explorer.rs
```

Three of them (`nyash_notepad_jp.rs`, `nyash_explorer.rs`,
`nyash_explorer_with_icons.rs`) embed `assets/NotoSansJP-VariableFont_wght.ttf`,
which is not in the repository, so they need that font file to build.

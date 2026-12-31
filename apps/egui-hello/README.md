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
strings. The boundary is decided in
[ADR-007](../../docs/development/adr/adr-007-plugin-calls-follow-the-ordinary-lifecycle.md):
a plugin method follows the same lifetime rules as any other Hakorune method.
How a string crosses into C is designed and reviewed just before the work.

## The older Rust windows

`examples/` once held nine notepad and drive-explorer programs from 2025,
written in Rust with egui: the first trials on the way to the EguiBox plugin.
They did not call Hakorune, and were removed on 2026-12-31. To read them again:

```bash
git ls-tree --name-only 69f1abcccb examples/ | grep '\.rs$'
git show 69f1abcccb:examples/nyash_explorer.rs
```

Three of them (`nyash_notepad_jp.rs`, `nyash_explorer.rs`,
`nyash_explorer_with_icons.rs`) embed `assets/NotoSansJP-VariableFont_wght.ttf`,
which is not in the repository, so they need that font file to build.

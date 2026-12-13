# charaWC config editor

A native Rust/egui app that reads and writes `~/.config/charawc/config.lua`
directly — no copy-pasting. Open it, it loads your current config; edit
any field, hit Save, it writes the file back in place. "Reload from disk"
re-reads it if you (or something else) changed it externally.

## Build (Arch Linux)

```sh
sudo pacman -S --needed rust
cargo build --release
```

The binary lands at `target/release/charawc-editor`.

## Install + add to rofi

```sh
./install.sh
```

This copies the binary to `~/.local/bin/charawc-editor` and adds a
`.desktop` entry to `~/.local/share/applications/`, so it shows up in
rofi's drun mode as "charaWC Config Editor". Make sure `~/.local/bin`
is on your `$PATH`.

## Notes

- Bindings whose `spawn` table matches the `terminal`/`filebrowser`
  locals are shown as "Launch default app" in the editor and re-emitted
  the same way (`spawn = terminal`) rather than as a literal argv list.
- The generated `ctrl+1..N` / `ctrl+shift+1..N` workspace bindings are
  never shown in the bindings list (they're regenerated from the
  Workspace count field on save) so they don't pile up on repeated saves.
- Parsing your existing file is done by actually running it through a
  real Lua interpreter (`mlua`), so it tolerates comments and formatting
  differences — it just reads back the final table.

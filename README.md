# note

A small one-file Markdown editor for macOS, Linux and Windows.

    cargo run --release              # opens the last file, or ~/note.md
    cargo run --release -- todo.md   # opens a given file

The program is built at target/release/note (note.exe on Windows).
Build it on each system you want to run it on.

Keys (Cmd on macOS, Ctrl elsewhere): O open, S save, + and - font size,
0 default size, W or Q close.

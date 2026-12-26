# Mosa Native

A fast, native moodboard app where every board is a folder on your disk.

Mosa Native is written in Rust and draws its own interface: there is no browser inside.
Your ideas stay in plain files that you can open, move and back up without the app. No
account, no database, no cloud.

> **Status:** just started. There is nothing to use yet.

## First goal: version 0.1

- Open a folder and see its notes on a canvas.
- Pan and zoom.
- Move notes with the mouse.
- Keep their positions after closing the app.

Editing notes comes right after. Images, nested boards, lines and columns come later.

## How ideas are stored

A board is a folder, and each Markdown file in it is a note. Positions are saved in a
`board.json` file next to them.

```text
Ideas/
├── board.json      where each card is
├── Note.md         a note
└── StoryBoard/     another board
```

## Run it from the code

You need [Rust](https://rustup.rs). On Windows, it also asks for the Visual Studio C++
build tools.

```sh
cargo run
```

| Folder       | What it is                                    |
| ------------ | --------------------------------------------- |
| `crates/app` | The app                                       |
| `target`     | What Cargo builds. It is created on its own   |

## License

[AGPL-3.0](LICENSE). You can use, study, change and share Mosa Native. If you distribute a
modified version, or offer it over a network, you must share its source code under the same
license.

# Mosa Native

A fast, native moodboard app where every board is a folder on your disk.

Mosa Native is written in Rust and draws its own interface: there is no browser inside.
Your ideas stay in plain files that you can open, move and back up without the app. No
account, no database, no cloud.

> **Status:** early. You can open a board and move its cards. Editing notes comes next.

## First goal: version 0.1

- Open a folder and see its notes on a canvas.
- Pan and zoom.
- Move notes with the mouse and edit their text.
- Keep everything in place after closing the app.

Images, nested boards, lines and columns come later.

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

Then choose the folder of a board. To open one directly, such as the example in this
repository:

```sh
cargo run -- "examples/Garden Party"
```

Moving a card changes the `board.json` of that folder, so use a copy to play around.

| Control                | What it does           |
| ---------------------- | ---------------------- |
| Wheel                  | Moves around the board |
| `Ctrl` + wheel         | Zooms at the cursor    |
| Drag a card            | Moves it and saves it  |

| Folder         | What it is                                        |
| -------------- | ------------------------------------------------- |
| `crates/app`   | The app: window, canvas and mouse                 |
| `crates/board` | Reads and saves boards, without any interface     |
| `examples`     | A small board to try the app and to run the tests |
| `target`       | What Cargo builds. It is created on its own       |

## License

[AGPL-3.0](LICENSE). You can use, study, change and share Mosa Native. If you distribute a
modified version, or offer it over a network, you must share its source code under the same
license.

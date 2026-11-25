# fluff

Full-screen terminal scenes. `fluff` opens the first one, `skull`, on the alternate screen. Further scenes are another variant of `Screen`.

The skull is a red scanline face with three eyes, drawn with half-block pixels. Empty cells stay unpainted, so the terminal background shows through. `examples/skull.mp4` is the reference.

| Path | What it is |
| --- | --- |
| `src/main.rs` | Alternate screen, keyboard protocol, event loop |
| `src/state.rs` | Which scene, the clock, pause, the hint |
| `src/keys.rs` | Keys to actions |
| `src/ui.rs` | Scene, then the hint row |
| `src/screens/` | One module per scene. `Screen::ALL[0]` is what a bare `fluff` opens |
| `src/theme.rs` | Hint colours from the Omarchy theme. Scene art does not read it |
| `tools/look.py` | Rasterize a frame dump |

## Running locally

Rust 1.88 or newer. ratatui 0.30 brings crossterm 0.29.

```sh
cargo run --quiet --
cargo run --quiet -- skull
cargo run --quiet -- --list
```

```sh
# optional. set it to skip the kitty keyboard protocol
# FLUFF_LEGACY_KEYS=1
```

| Variable | Required | Example |
| --- | --- | --- |
| `FLUFF_LEGACY_KEYS` | no | `1` skips the kitty keyboard protocol. Unset uses it when the terminal supports it |

`fluff` with no arguments opens `Screen::ALL[0]`. It refuses to start when stdout is not a terminal.

While a scene plays, the loop polls every 16 ms. Space pauses it and the loop blocks, so a paused screen uses no CPU.

## Keys

| Key | Does |
| --- | --- |
| `q`, `esc`, `ctrl-c` | quit |
| `space` | pause and resume |
| `left`, `right`, `h`, `l` | previous and next scene |
| `tab`, `shift-tab` | next and previous scene |
| `?` | hide or show the hint line |

`fluff --help` prints the same list.

## Build

```sh
cargo build --release
cargo test
```

The release binary is `target/release/fluff`. Install it with `cargo install --path . --locked` if you want it on `PATH`. Nothing installs itself.

To look at a scene without opening a terminal, dump frames and rasterize them with JetBrains Mono:

```sh
FLUFF_LOOK=/tmp/fluff-look cargo test --lib look_frames -- --ignored
python3 tools/look.py /tmp/fluff-look
```

| Symptom | Meaning | Fix |
| --- | --- | --- |
| `fluff: not a terminal` | stdout is not a tty | Run it in a terminal |
| The hint colours are the built-in grey | `~/.local/state/omarchy/current/theme/colors.toml` is missing or has no `#rrggbb` foreground | The scene still draws. The hint falls back |
| A key fires twice | The kitty protocol is reporting releases | `FLUFF_LEGACY_KEYS=1`, or keep the default, which ignores releases |
| `cargo build --locked` fails after a version bump | `Cargo.lock` is stale | Build once without `--locked` so the lockfile follows, and keep both |

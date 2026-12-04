<div align="center">

<img src="assets/readme/hero.svg" width="100%" alt="fluff playing the store: a cyan storefront terminal with category tiles of barcodes. A beam reads one tile, a dialog grows out of it asking the customer to confirm their account, scans their retina, and confirms it.">

# fluff - Full-Screen Terminal Scenes

**Fluff for your terminal. Something to look at while nothing's happening.**<br>
The project is `fluff-screens`, the command is `fluff`. Type it, lean back, don't blink.

<a href="#install"><img alt="built with Rust" src="https://img.shields.io/badge/built_with-Rust-ff2a1c?style=for-the-badge&logo=rust&logoColor=white&labelColor=1a0302"></a>
<a href="https://ratatui.rs"><img alt="ratatui 0.30" src="https://img.shields.io/badge/ratatui-0.30-ffd6c2?style=for-the-badge&labelColor=1a0302"></a>
<a href="https://omarchy.org"><img alt="made for Omarchy 4" src="https://img.shields.io/badge/made_for-Omarchy_4-b0120c?style=for-the-badge&labelColor=1a0302"></a>

<kbd>[install](#install)</kbd>&nbsp;
<kbd>[use](#use)</kbd>&nbsp;
<kbd>[keys](#keys)</kbd>&nbsp;
<kbd>[faq](#faq)</kbd>

</div>

```diff
+ [ ok ] scanline skull hologram with three eyes
+ [ ok ] glitch beams
+ [ ok ] a jump scare, every minute or so
+ [ ok ] it laughs about it afterwards
+ [ ok ] a cab fleet's maintenance terminal that never stops logging
+ [ ok ] an amber market terminal that panics now and then
+ [ ok ] a double-exposed water plant that traces a contaminant to a valve
+ [ ok ] an ice-blue terminal that scrubs tainted credit clean
+ [ ok ] shuffles scenes, a new one every 45 seconds
+ [ ok ] paused, it uses no CPU
+ [ ok ] leaves your terminal background alone
```

`fluff` plays full-screen scenes in your terminal, drawn with half-block pixels, built for [Omarchy](https://omarchy.org) and happy in any terminal with true colour. It plays them in random order and moves on every 45 seconds. Empty pixels stay unpainted, so your terminal's own background shows through.

<img src="assets/readme/divider.svg" width="100%" alt="">

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/uxeric/fluff-screens/HEAD/install.sh | bash
```

- It builds `fluff` from source into `~/.local/bin/fluff`, no root needed, and offers to install Rust if you don't have it.
- On Omarchy it adds `fluff` to the app launcher.
- When there's a newer version on GitHub, `fluff` offers it as it starts: <kbd>Enter</kbd> updates and restarts, <kbd>Esc</kbd> closes the offer. `fluff --update` updates any time, and so does running the same line again. It rebuilds only when there's something new; `--force` rebuilds anyway.
- From a checkout, `./install.sh` builds that checkout instead of downloading.
- `./install.sh --uninstall` removes it, and `./install.sh --help` lists the settings.

## Use

```sh
fluff              # the scenes in random order, a new one every 45 seconds
fluff --all        # the same, with the skull in the mix too
fluff fleet        # one scene, and it stays
fluff --list       # the scene names
fluff --help       # all of the above, plus the keys
fluff --version    # what you have installed
fluff --update     # download and install the latest version
```

The shuffle and the arrow keys leave out the skull unless you add `--all`, or set `FLUFF_ALL=1` to have it every time. Naming it plays it either way: `fluff skull`.

A scene you pick with the arrow keys gets its full 45 seconds before the shuffle moves on. Pause, and the shuffle waits with you.

## Keys

| Action | Keys |
|---|---|
| Quit | <kbd>q</kbd> / <kbd>Esc</kbd> / <kbd>Ctrl</kbd>+<kbd>C</kbd> |
| Pause and resume | <kbd>Space</kbd> |
| Previous / next scene | <kbd>←</kbd> / <kbd>→</kbd>, <kbd>h</kbd> / <kbd>l</kbd>, <kbd>Shift</kbd>+<kbd>Tab</kbd> / <kbd>Tab</kbd> |
| Hide or show the hint line | <kbd>?</kbd> |

## Scenes

<details>
<summary><b>skull</b></summary>

A red scanline hologram of a skull with three eyes, one on the forehead, and long drips running from each. It fills nearly the whole height of the screen and stretches sideways toward the edges, up to 1.6 times its natural width, so it still reads as a face on a wide terminal.

Glitch beams flash across it in bursts: pairs and triples of hairlines, and wide bands that shove the scanlines sideways.

Every 30 to 90 seconds it lunges. The print tears, the eyes go out, then the face slams forward over a red flood with its eyes burning white, and pulls back. The flood rises once and fades; it never strobes.

Then it laughs: the eyes squeeze shut into arches, the head bobs and the jaw drops open on every "ha". Between scares it lets out a shorter chuckle now and then.

</details>

<details>
<summary><b>fleet</b></summary>

The maintenance terminal of a robot-cab fleet, in cyan glass. A light title bar runs the full width of the top row. Under it sit two log panels that never stop scrolling, a ghosted logo, a procedure bar and a block of braille dots.

It comes up like an old monitor warming: a hairline across the middle opens to the edges, the title bar wipes in, and each frame traces itself before the logs type in.

Then the procedure loops, about 20 seconds a turn. Analysis sweeps a scanning beam across the empty block, calculation fills it with dots, and transfer lifts it away row by row. Then everything else dims and a slab unfolds from a hairline to say the transfer is done. Along the way, rows tear sideways for a moment and an interference band rolls down the glass.

</details>

<details>
<summary><b>market</b></summary>

A trading terminal on old amber phosphor. A peach title bar runs the full width of the top row, with your local day and time on it. Under it sit the range chips and the date span, from the start of the selected range to today, then a live chart of thin glowing bars with a price axis on the right, and a ticker tape crawls along the bottom.

The tube warms up from deep red. New bars stream in from the right, and the newest one climbs as its trades come in, with the latest price riding the axis. Every 12 seconds the range moves to the next chip: the dates and prices roll like a split-flap board, and the bars re-form in a wave. Now and then a crosshair glides across the chart and reads a bar out.

About 20 seconds in, and every 50 seconds after, the market panics. The bars cascade to the floor from the newest back, the glass jolts, and WARNING fills the chart in giant scanlined letters over an extreme-volatility notice and a countdown. The chart freezes until trading resumes and the bars grow back.

</details>

<details>
<summary><b>pipeline</b></summary>

A water plant's control wall on lime phosphor, double-exposed: everything is drawn twice, the picture and a dim copy of it a little out of register. Three bright beams run from the top row of the screen to the bottom one. Intake lines come in off the left edge through their filters and gather into a network that runs from an inlet bus down through eight valves to an outlet.

Fluid pulses through every open pipe. Valves close now and then for maintenance, and everything downstream of a closed valve goes dark. The scene comes up like a signal being acquired: the copy starts far off and slides into register while the pipes fill from the left edge.

About 15 seconds in, and every 40 seconds after, a contamination trace. A reticle drops from the edges of the screen onto one intake's filter and locks on, then follows the contaminant through the pipes, with a callout reading out what it found. The contaminant leaves a lit trail behind it. V-03 slams shut in front of it, the picture tears out of register, and a purge sweep crosses the screen, washing the trail away and snapping everything back into place.

</details>

<details>
<summary><b>quarantine</b></summary>

A credit-cleaning terminal in ice blue. The title is etched in outline across the top over network boot lines and a band of dot noise. A kernel log scrolls up the left side under the credit slot, the scrub passes sit in the middle, and a drive spins on the right. Function keys run along the bottom.

It cleans one credit chip after another. A tainted chip slides into the slot stamped QUARANTINED, its amount rolling like a slot machine. Six scrub passes run while the disc spins up and the scan head sweeps the dot band, leaving it calm behind; the digits lock in one by one. Then the screen dims, a dialog opens to say the credit is clean, OK presses itself, and the chip leaves for the next one.

</details>

<details>
<summary><b>netboot</b></summary>

A generator unit's console booting over the network, on cyan glass. The left side holds two panes of figures: the memory the boot image is written into, and the socket it arrives on. On the right, a slanted NETBOOT wordmark sits over a band of throughput bars, with the boot log and a ledger of packets under them. Function keys run along the bottom.

The tube opens as a bright line. The console finds a server and pulls its image down block by block, drawn as hash marks under LOADING, while the memory pane fills row by row. Partway through, the transfer stalls: the bars flatline, timeouts pile up as amber Ts, the wordmark tears, and the corner note says there's an issue with loading content. F6 presses itself, the lost blocks are fetched again, and the load finishes. A checksum sweep runs down the memory pane, marking each row OK, the kernel starts, and the log collapses like a tube switching off before the next image.

</details>

<details>
<summary><b>ledger</b></summary>

A refinery field tablet on a gold LCD, copying a sensor log into a sealed ledger. Along the top sit a certification notice, a small logo and a hatched strip, then the file's copyright comment beside a big V tile. Two columns of timestamped readings fill the middle, over a huge ghost page number, with the framed ledger on the right. A soft glare drifts across the glass.

A moment after each reading is logged, a copy lifts out of its column and flies into the ledger, trailing light. Once a page, a copy lands garbled and blinks flagged until it's sent again. When the page is full, a stamp slams PAGE 07 SEALED onto the ledger and the tile turns over to say SEALED. Then a bright rule wipes the page, and the ghost number rolls up to the next.

</details>

<details>
<summary><b>stages</b></summary>

A staged process climbing level by level, on a yellow display. A yellow title bar holds the unit's serial, with hex codes and a barcode beside it. Ten channels run down the left, each on the row of its step. In the middle, a staircase climbs from below the base level to the top right under a stack of stage pills, and a tall dot column streams live on the right.

Each stage climbs one channel at a time. A bright trace runs from the last lit step, along and up to the next, then that step's bar extrudes and its label types in. Two channels each stage are bypassed, and the trace jumps them. The stage's pill fills as it climbs, and the dot column's gauge rises with it. At the summit a ripple runs up the steps and the pill reads COMPLETE. Then the bars fall to the base, top first, the next stage's pill types in over the stack, and the hex codes reroll.

</details>

<details>
<summary><b>hydraulics</b></summary>

A hydraulic system's access console on orange glass. Four reservoirs stand on the left, each a gridded tank with a funnel bottom, a battery and a percentage over it, and readouts pointing at its surface and its reserve line. The right side is the system's card: what it is, its serial, the access signature and code, the maker's star and outlined mark, and four signature slots. A standard's badge, a barcode and hex sit under it.

The four signatures decode one by one, their text scrambling until it locks. Once all four are in, a dashed target line appears in each tank and the pumps run. The liquid rises or falls to meet it, rippling, with bubbles where it's filling, while the readouts and percentages roll. Later the signatures lapse one at a time, and the next cycle brings new targets.

</details>

<details>
<summary><b>vault</b></summary>

A key vault's terminal in electric blue. A copyright line and a row of function keys sit over a rule naming the terminal, the directory it's in, and the key it's looking for. Under that, a wall of eleven-character codes: framed pairs on lit glass, then plain columns. A footer carries hex and the unit's serial.

The wall rains in, column by column. Then the search runs: the columns scroll like slot reels, each at its own speed, while a scan bar sweeps down. One at a time a character of the key turns up somewhere on the wall, lights, and flies up into its place in the slot. With all eleven in, the reels stop, the whole key lights in its row, and F5 presses itself. Then a wave crosses the wall into the next directory's codes, and the search starts over.

</details>

<details>
<summary><b>kiosk</b></summary>

A sign-in kiosk on teal glass. Loading, a faceted diamond mark sits over a block of data glyphs with LOADING CONTENT under it, and a glowing bar along the bottom carries hex, a serial and a barcode. The glyphs churn as noise until a bright front sweeps across and settles them.

Then the loading screen becomes the sign-in screen. The block's dots squash into the two rules of the passphrase field, the bar narrows and rises into the ENTER button, and the mark glides up into the user's tile. The clock (your real local time), the user's name and the footer type in. The passphrase types itself, each key showing for a moment before it masks. ENTER presses, and the button fills while it signs in. Then it all runs backwards into the loading screen for the next user.

</details>

<details>
<summary><b>store</b></summary>

A store's access terminal in cold cyan. Glowing bars run across the top and bottom: the screen's name and the network serving it, the status and the build. Under the top bar, the provider's box with its mark, a banner of slanted hatched tiles over the customer's number, and the brand's mark. Below that, a grid of category tiles, each a barcode with its digits and a label.

A selection hops between the tiles, a beam reading each barcode it lands on, until ENTER presses on one. A dialog grows out of that tile, dimming the store behind it, and asks the customer to confirm their account. The highlight runs over the four ways to do it, settles on one, and the dialog scans: an eye with its iris turning, a strand of DNA read end to end, or a fingerprint for the chip. Confirmed, the dialog shrinks back into the tile, which opens. The next customer gets a new number and another way to confirm.

</details>

<img src="assets/readme/divider.svg" width="100%" alt="">

## FAQ

> [!NOTE]
> **How do I add a scene?**<br>
> A scene is one module in `src/screens/` and one line in `Screen::ALL`, and the shuffle picks it up from there. If it's dark enough to keep out of an office, say so in `Screen::corporate`, and it only plays with `--all` or by name. Each scene gets two clocks: ticks since launch, and ticks since it came up, for entrances.

> [!WARNING]
> **The skull got me.**<br>
> That's the jump scare. It comes every 30 to 90 seconds, never in the first 25. It's only in the shuffle with `fluff --all`, so leave that off and it stays away.

> [!CAUTION]
> **Is it safe to leave running?**<br>
> The scare's red flood is a single flash that rises and fades, and the beams cover thin strips, so it stays under three flashes a second. If flashing light affects you, give it a pass anyway.

> [!TIP]
> **Does it eat CPU?**<br>
> About a millisecond a frame. Press <kbd>Space</kbd> and it stops drawing altogether.

<details>
<summary><b>Development</b></summary>

Rust 1.88 or newer. ratatui 0.30 brings crossterm 0.29.

```sh
cargo run --quiet --              # shuffle
cargo run --quiet -- skull        # one scene
cargo build --release             # target/release/fluff
cargo test
```

| Path | What it is |
|---|---|
| `src/main.rs` | Alternate screen, keyboard protocol, event loop |
| `src/cli.rs` | Arguments and `--help` |
| `src/state.rs` | Which scene, the shuffle, the clock, pause, the hint |
| `src/keys.rs` | Keys to actions |
| `src/ui.rs` | Scene, then the hint row |
| `src/screens/` | One module per scene. `Screen::ALL` is what the shuffle draws from. `kit.rs` holds the canvas, colour helpers, frames and title font the scenes share |
| `src/theme.rs` | Hint colours from the Omarchy theme. Scene art does not read it |
| `src/update.rs` | The check for a newer version, and the update and restart |
| `install.sh` | Build and install, update, uninstall |
| `tools/look.py` | Rasterize a frame dump |
| `tools/readme_svg.py` | Build the animated hero above from frame dumps |

While a scene plays, the loop polls every 16 ms. Paused, it blocks on the next key.

To look at a scene without opening a terminal, dump frames and rasterize them with JetBrains Mono:

```sh
FLUFF_LOOK=/tmp/fluff-look cargo test --lib look_frames -- --ignored
python3 tools/look.py /tmp/fluff-look
```

`FLUFF_LOOK_TICKS=0,105,480` picks which frames to dump, `FLUFF_LOOK_SIZE=110x32` sets their size (default 160x50) and hides the hint row, and `FLUFF_LOOK_SCREEN=fleet` picks the scene (default skull). The first glitch burst lands around tick 102, the first scare runs from tick 3134 to 3204, and the cackle after it from 3204 to 3354. The first chuckle starts at tick 651. In fleet, the power-on runs to tick 150, then analysis to 450, calculation to 990, transfer to 1230, and the slab to 1380, when the procedure starts over. In market, the first range change is at tick 720 and the first warning runs from tick 1260 to 1680: the cascade to 1308, the letters to 1620, then the regrowth. The next warning starts 3000 ticks after the last one did. The clock and dates come from your system clock, so they differ from run to run. In pipeline, the first trace runs from tick 900 to 1340: the reticle drops and locks on to 980, follows the contaminant to V-03 until 1140, the picture tears to 1210, the purge sweeps to 1290, then it settles. The next trace starts 2400 ticks after the last one did. In quarantine, the boot runs to tick 120, and each chip takes 1500 ticks from there: it arrives over 90, the six passes take 100 each until 690, the dialog opens by 710, OK presses at 1050, the dialog closes by 1076, and the chip leaves from 1420. In netboot, the power-on runs to tick 90, and each image takes 1560 ticks from there: the transfer runs from 140 to 900 with a stall partway (where depends on the image and the screen size; at 160x50 the first runs from tick 500 to 660, F6 pressing at 600), the checksum sweep runs from 1040 to 1200, and the log switches off from 1400 to 1440. In ledger, the tablet wakes by tick 120, and each page takes 1800 ticks from there: the readings arrive across the first 1500, each copy lifting off 30 ticks after its reading and landing 20 later, the stamp slams at 1590, and the wipe runs from 1710 to 1770 while the ghost number rolls. In stages, the display wakes by tick 100, and each stage takes 1500 ticks from there: the new pill types in by 40, the climb runs from 60 with 108 ticks a step to the summit at 1140, the ripple runs from 1150, the pill reads COMPLETE at 1250, and the bars fall from 1270. In hydraulics, the console wakes by tick 120, and each cycle takes 1800 ticks from there: the signatures decode from 30, one every 70, all in by 280, the targets go up at 360, the tanks move from 400, each 60 after the last, over 600 ticks, and the signatures lapse from 1500. In vault, the wall rains in by tick 110, and each directory takes 1500 ticks: the reels start at 60, the key's characters turn up from 100, one every 64, all in by 756, the reels stop and F5 presses at 800, and the wave crosses into the next directory from 1300 to 1390. In kiosk, each visitor takes 1800 ticks from launch: the glyphs settle from 60 to 600, loading turns into sign-in from 640 to 700, the passphrase types from 840, ENTER presses at 1180, the button fills until 1520, and it turns back into loading from 1740. In store, the interface loads by tick 120, and each customer takes 1800 ticks from launch: the selection hops from 60, every 80, ENTER presses at 500, the dialog grows from 520 to 556, the option presses at 800, the scan runs from 820 to 1240, and the dialog shrinks back from 1400 to 1436. `examples/skull.mp4` is the reference the skull was drawn from.

To rebuild the hero image:

```sh
FLUFF_LOOK=/tmp/fluff-hero FLUFF_LOOK_SCREEN=store FLUFF_LOOK_SIZE=110x32 \
    FLUFF_LOOK_TICKS=400,700,1000,1300 cargo test --lib look_frames -- --ignored
python3 tools/readme_svg.py /tmp/fluff-hero assets/readme/hero.svg
```

| Variable | Does |
|---|---|
| `FLUFF_ALL=1` | Same as `--all` on every run: the skull joins the shuffle |
| `FLUFF_LEGACY_KEYS=1` | Skips the kitty keyboard protocol. Unset, fluff uses it when the terminal supports it |
| `FLUFF_NO_UPDATE_CHECK=1` | Skips the check for a newer version on GitHub |

| Symptom | Meaning | Fix |
|---|---|---|
| `fluff: not a terminal` | stdout is not a tty | Run it in a terminal |
| The hint colours are the built-in grey | `~/.local/state/omarchy/current/theme/colors.toml` is missing or has no `#rrggbb` foreground | The scene still draws. The hint falls back |
| A key fires twice | The kitty protocol is reporting releases | `FLUFF_LEGACY_KEYS=1`, or keep the default, which ignores releases |
| No update offer after a push | `~/.local/share/fluff/installed-rev` is missing: the install was built from a checkout with uncommitted changes, so there's no commit to compare | Install once from a clean checkout or with the curl line |
| `cargo build --locked` fails after a version bump | `Cargo.lock` is stale | Build once without `--locked` so the lockfile follows, and keep both |

</details>

<div align="center">
<br>

<img src="assets/readme/divider.svg" width="60%" alt="">

<sub><code>signal lost</code></sub>

</div>

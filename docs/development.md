# Development Guide

How to get a working toolchain, build, flash, lint and extend this firmware, plus the project
conventions and known rough edges.

## Toolchain

NEK builds for `xtensa-esp32s3-none-elf` with a **nightly ESP Rust** toolchain ("esp" channel),
the Xtensa GCC cross-compiler, and `rust-src` (required because `.cargo/config.toml` enables
`build-std = ["alloc", "core"]`).

Two ways to get it:

| Method | What you get | Notes |
| --- | --- | --- |
| `nix develop` (flake.nix) or direnv + `shell.nix` | esp-rs Rust nightly (flake: 1.97.0.0 + GCC 16.1.0; shell.nix: 1.92.0.0 + GCC 15.2.0), `espflash`, `cargo-edit` | Recommended on Nix/NixOS. The two descriptions are **not in sync** — bump both together. |
| rustup, channel `esp` (per `rust-toolchain.toml`) | esp-rs toolchain | Follow the [official esp-rs toolchain guide](https://docs.espressif.com/projects/rust/book/getting-started/toolchain.html) and add `rust-src`. |

The in-sandbox verification for this doc used the Nix flake shell (cargo 1.97.0-nightly from
esp-rs 1.97.0.0).

## Configuration files that matter

| File | What it controls |
| --- | --- |
| `.cargo/config.toml` | Target, default runner (`espflash flash --monitor --chip esp32s3 --log-format defmt`), `DEFMT_LOG=info`, `build-std`, `-nostartfiles` link arg |
| `rust-toolchain.toml` | rustup channel `esp` (used by rustup/rust-analyzer setups) |
| `.zed/settings.json` | rust-analyzer: target `xtensa-esp32s3-none-elf`, `RUSTUP_TOOLCHAIN=esp` for checks, `stable` for the language server itself |
| `.clippy.toml` | `stack-size-threshold = 1024` (firmware stack frames are cheap here) |
| `build.rs` | Injects `-Tdefmt.x` and `-Tlinkall.x` + a helper script that explains common link errors |
| `Cargo.toml` `[profile.dev]` | `opt-level = "s"` — debug builds are size-optimized because unoptimized Rust debug code is "too slow" for a 240 MHz MCU with 8 KB task stacks |

## Build, run, flash

```bash
cargo check                 # fast type-check
cargo check --offline       # works offline once deps are cached (verified)
cargo build                 # dev build
cargo build --release       # fat LTO, opt-level s, debug=2, debug-assertions off
cargo clippy                # lints (see "lint status" below)
cargo run                   # builds, FLASHES the board, opens the defmt monitor
```

`cargo run` requires a connected ESP32-S3 board (the runner flashes it). Manual flash:

```bash
espflash flash --monitor --chip esp32s3 --log-format defmt \
    target/xtensa-esp32s3-none-elf/debug/nek      # or /release/nek
```

Logs are defmt over the same UART; `DEFMT_LOG` (default `info`) changes verbosity at runtime,
e.g. `DEFMT_LOG=debug cargo run` (equivalently `export DEFMT_LOG=...` manually).

Panic output goes through `esp-backtrace` (enabled with `defmt` + `panic-handler` features).

## Lint status (as of the `feature/drivers` docs pass)

`cargo clippy` currently reports **1 deny-error and 5 warnings** — all pre-existing, fix before
merging larger work:

- `error: mutable borrow from immutable input(s)` — `clippy::mut_from_ref` on
  `GlobalProgramManager::get` (`&self -> &mut T`); the intended fix is to take all manager
  access under `critical_section`, not root out the `unsafe` (see commit pattern in
  `progman.rs` where callers already wrap `.get()` in a critical section).
- `warning: fields name and elf are never read` — `Program` stores data used only by future
  syscall/kill-API work (`name` for reporting, `elf` lifetime for teardown ordering).
- `warning x3: unsafe function's docs are missing a # Safety section` — includes
  `progman::init` and `hardware::peripheral_store::pin`.
- `main.rs` additionally denies `clippy::mem_forget` and `clippy::large_stack_frames` project-wide
  — keep those invariants when adding code.

## Ecosystem layout (path dependencies!)

`Cargo.toml` uses **path dependencies** on sibling checkouts — they must exist next to this
repo (or edit the manifest):

```text
ProjectAnything/
├── ne-kernel/            # this repo
├── expel/                # ELF loader (`expel = { path = "../expel" }`)
├── nek-drv/              # driver SDK (`nek-drv = { path = "../nek-drv/nek-drv" }`)
├── nek-sys/              # program SDK (syscalls bindings, GlobalAlloc)
├── nek-elf-tests/        # test/benchmark ELFs (counting, launcher, panic, ...)
├── neos-driver-cardputer-adv/
└── neos-driver-tdeck-plus/
```

The repos are *not* git submodules; keeps its own history, expects you to `git clone` them as
siblings. `expel` and `nek-drv` changes should be developed/tested in lockstep with this repo —
CI/nothing here gates them.

## The `binaries/` directory

Prebuilt **relocatable Xtensa ELFs** embedded with `include_bytes!`:

| File | Embedded by | Purpose |
| --- | --- | --- |
| `neos-driver-deck` | `src/hardware.rs` | T-Deck Plus driver — loaded at boot, feeds the `PeripheralStore` |
| `counting` | `src/bin/main.rs` | Demo program run on core 1 |
| `neos-driver`, `launcher`, `panic` | — (not currently referenced) | Extra fixtures kept for manual testing |

> [!WARNING]
> The README says development/testing happens on the **M5Stack Cardputer ADV**, but the driver
> currently embedded in `hardware.rs` is the T-Deck Plus one. Before assuming a board works,
> check which `binaries/*` file actually matches your hardware and swap it in
> (`src/hardware.rs` / `src/bin/main.rs`).

### Replacing a driver/program binary

1. Build the module in its own repo so the output is a **relocatable** ELF
   (`-Wl,-r`, custom `_start`, `-nostartfiles` — see the `nek-elf-tests` README for the exact
   flags; driver repos like `neos-driver-tdeck-plus` have a `build.sh` that also strips
   `.llvmbc`/`.llvmcmd` sections).
2. Copy the `.elf`/binary into `binaries/` (keep the name referenced by the code, or update the
   `include_bytes!` path).
3. `cargo build && cargo run` and watch the defmt log: driver init logs
   (`Registering pin`, `Creating SPI connection`, `Created device driver`) confirm the flow.

## Common extension recipes

### Add a syscall

1. Pick (or create) a module in `src/syscalls/`.
2. Write `#[unsafe(no_mangle)] extern "C" fn nek_...(...)`, taking only pointer/usize/primitive
   arguments (never `String`/`Vec` across the boundary).
3. Register it in that module's `export_all()` with `expel::elf_register_symbol("name", addr)`.
4. Document it in [syscalls.md](syscalls.md) and, for program-side use, in `nek-sys`.

### Add an embassy kernel task

Spawn from `main.rs` with `spawner.spawn(task())` — same pattern as
`progman::tasks::run_progman_deletions`. Keep blocking syscalls (`sleep`, task creation) on
core-1 tasks, not core-0 executors.

### Extend the peripheral store

`hardware::peripheral_store` deliberately supports only GPIO `Flex` + SPI `ExclusiveDevice`
today. Adding a bus type means extending `PeripheralStore`, the `init_peripherals` signature
(it currently takes exactly `(gpios, spis)` — driver requests carry interrupts too, currently
ignored) and the HW API surface if programs should see it.

## Testing

There are **no host-side tests** — no `tests/`, no `cargo test`, and for good reason: this is a
no_std kernel that only makes sense on silicon. The loop is:

1. `cargo check` (must pass; currently emits 1 dead-code warning).
2. Flash on the target board, read defmt logs.
3. For program-manager work, use `nek-elf-tests` binaries (they print via `nek_serial_print`,
   exit via `exit`, and exercise the alloc syscalls).

## Conventions

- `#![no_std]` everywhere in `src/`; `alloc` is on, but keep heavy allocation to boot/init paths
  (the IRAM heap is 32 KiB and the data heap 128 KiB).
- Shared mutable state follows the singleton pattern: `UnsafeCell<MaybeUninit<T>>` + one-time
  `init` under `critical_section::with`, `unsafe impl Sync` documented as "once" (see
  `GlobalProgramManager`, `PERIPHERALS`). New globals must do the same or better.
- Comments in the code are intentionally candid (TODOs, `CHANGE THIS ERROR MESSAGE LATER!!`,
  `ENTERING HELL`) — they mark real open work, not style complaints. Respect and extend them.
- Commit style is conventional-ish (`feat:`, `fix:`, `chore:`) with occasional `(sync)` squash
  commits seen on `feature/drivers`.
- Branches: `main` (older stable line), `dev`, `expel_test` (historical), **`feature/drivers`**
  (current active line: loadable drivers).

## Gotchas

- **Programs must not return from their entry** (`ElfEntry = extern "C" fn() -> !`); finish with
  `exit()`. A returning program's control flow falls out of `elf_task_trampoline` — undefined.
- **Driver entry typing**: `hardware.rs` transmutes Expel's entry to `extern "C" fn() ->
  PeripheralRequest` while Expel types it `fn() -> !`. Any change to either side is a kernel ABI
  break until both agree (tracked as a TODO).
- `AnyPin::steal` / `peripherals.X.clone_unchecked()` assume **no one else owns those pins**;
  a second `init_peripherals` (or a driver requesting an already-stolen pin) is UB-by-design.
  Init-once discipline is enforced only by boot order.
- All manager access outside core-0 boot must sit inside a `critical_section::with` — reclaiming
  that with proper typing is part of the known clippy error.
- Adding heavy debug builds to `release` is fine (debug=2) but they don't reduce size; use
  `opt-level = "s"`-style profiles, not `opt-level = 0`, for size problems.

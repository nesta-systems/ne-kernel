# NEK - NE Kernel

Core of the NE Operating System (NEOS), a microkernel for ESP32-based devices that supports any\* device.

> **\*any**: Not really, but the drivers are installed separately, so the OS
> can be run on anything that has NEOS drivers ;)

## Current state

Currently an experimental firmware using [Expel](https://git.black.observer/neos/expel)
to dynamically load native (C, Rust or similar) programs.

This firmware is currently being developed and tested on the M5Stack Cardputer ADV
and won't be supporting any other device for now. More devices will be supported once
I make drivers pluggable.

> [!WARNING]  
> From this point on, the README is AI Slop. **See AI disclaimer at the end**.

---

> [!NOTE]
> Active work happens on the `feature/drivers` branch, where device hardware is driven by a
> **loadable driver ELF** selected at boot (currently embedded from `binaries/neos-driver-deck`, the
> T-Deck Plus driver). See [Driver architecture](docs/architecture.md#driver-architecture).

## What is NEK?

NEK is a microkernel for embedded Rust. It owns the hardware and does three jobs:

1. **Boot**: sets up the CPU, two heaps, the timer/interrupt plumbing and a second core reserved
   for user programs.
2. **Load and manage programs**: dynamic ELF loading via Expel, PID management, task lifecycle
   (run, kill, unregister) in the program manager.
3. **Export a small C ABI** (syscalls) so dynamically loaded programs can print, sleep, exit,
   spawn other programs, allocate memory and (transiently, while a driver is loading) touch GPIOs.

Everything else — device drivers, applications, the userspace API wrappers — lives in separate
repositories and is loaded into the kernel as native code. See [Ecosystem](#ecosystem).

## Architecture at a glance

```mermaid
graph TD
    subgraph c0 [Core 0 — kernel]
        BOOT["boot: esp_rtos::main"]
        PM["progman: program manager"]
        SYS["syscalls: exported C ABI"]
        HW["hardware: driver loading + PeripheralStore"]
    end

    subgraph c1 [Core 1 — user programs]
        P1["program task: counting"]
    end

    subgraph dyn [dynamically loaded ELFs]
        DRV["device driver ELF (neos-driver-deck)"]
    end

    subgraph deps [static dependencies]
        EXP["expel: ELF loader"]
        RTOS["esp-rtos (FreeRTOS) + embassy"]
        HAL["esp-hal"]
    end

    BOOT --> PM
    BOOT --> HW
    HW -->|"PeripheralRequest"| DRV
    HW -->|"Peripherals"| c1
    PM -->|"task_create on core 1"| P1
    PM --> EXP
    SYS --> EXP
    BOOT --> RTOS
    RTOS --> HAL
```

Full details, including the boot sequence, memory map, program lifecycle and safety invariants:
[docs/architecture.md](docs/architecture.md).
The kernel ↔ program C ABI (syscalls, driver contract):
[docs/syscalls.md](docs/syscalls.md).

## Repository layout

```text
ne-kernel/
├── src/
│   ├── bin/main.rs              # Boot: init HAL, heaps, cores, progman, drivers, syscalls, demo program
│   ├── lib.rs                   # Crate root (no_std): re-exports hardware, progman, syscalls
│   ├── hardware.rs              # init_external_driver: driver ELF load → PeripheralStore → create_driver
│   ├── hardware/
│   │   ├── api.rs               # HW API exported to Expel while a driver loads (gpio_high/low/is_high)
│   │   └── peripheral_store.rs  # Global store of stolen GPIO/SPI peripherals
│   ├── progman.rs               # Program manager public interface (run, kill, unregistration bus)
│   ├── progman/
│   │   ├── global_program_manager.rs  # Unsafe global singleton wrapper
│   │   ├── program_manager.rs         # Program table + task_create + unregister
│   │   └── tasks.rs                   # Embassy task draining the unregistration bus
│   └── syscalls/
│       ├── libc.rs              # C-compatible syscalls: exit, sleep
│       └── nek.rs               # NEK syscalls: print, program_run, alloc family
├── binaries/                    # Prebuilt relocatable ELFs embedded with include_bytes!
│   ├── neos-driver-deck         # T-Deck Plus driver (loaded at boot)
│   └── counting                 # Demo program
├── docs/                        # In-depth documentation (architecture, syscalls, development)
├── .agents/skills/              # Agent skill for AI-assisted development
├── build.rs                     # Linker script injection (-Tdefmt.x, -Tlinkall.x) + friendly link errors
├── Cargo.toml                   # esp-hal stack + path deps on ../expel and ../nek-drv
├── .cargo/config.toml           # Target, runner (espflash), build-std
├── flake.nix / shell.nix        # ESP Rust toolchain dev shells
└── rust-toolchain.toml          # rustup "esp" toolchain channel
```

## Building

Requires the **ESP Rust** toolchain with the Xtensa GCC cross-compiler and `rust-src`
(for `build-std`). The easiest way, on Nix/NixOS:

```bash
nix develop        # or: use .direnv / shell.nix via direnv
```

Alternatively install the [esp-rs](https://docs.espressif.com/projects/rust/book/getting-started/toolchain.html)
toolchain with rustup (`rust-toolchain.toml` pins channel `esp`).

```bash
cargo build            # debug build (note: opt-level 2 size-optimized even in dev)
cargo build --release  # fat LTO, space-optimized, debug info kept
cargo check
cargo clippy
```

The build target `xtensa-esp32s3-none-elf` and the `espflash` runner are configured in
`.cargo/config.toml`.

## Flashing and monitoring

```bash
cargo run   # builds, flashes and opens the defmt monitor (needs a connected board)
```

or manually:

```bash
espflash flash --monitor --chip esp32s3 --log-format defmt \
    target/xtensa-esp32s3-none-elf/release/nek
```

Log level is controlled with the `DEFMT_LOG` env var (default: `info`, set in
`.cargo/config.toml`).

## Testing

There is no host-side test suite; this firmware is validated on real hardware. Bare-metal ELF
fixtures for programs live in the sibling repo [`nek-elf-tests`](https://git.black.observer/neos/nek-elf-tests)
and are embedded into `binaries/` for runtime testing (see [development docs](docs/development.md)).

## Ecosystem

NEK is developed alongside (but not `git`-submoduled from) these repositories, which must sit
as **siblings** in the same parent directory (they are path dependencies of `ne-kernel`):

| Repo | Role |
| --- | --- |
| [`expel`](https://git.black.observer/neos/expel) | `no_std` Xtensa ELF loader (relocations + symbol table). Path dependency. |
| [`nek-drv`](https://git.black.observer/neos/nek-drv) | SDK for driver developers: `PeripheralRequest`/`SpiRequest` C types + Rust helpers. Path dependency. |
| [`nek-sys`](https://git.black.observer/neos/nek-sys) | SDK for application developers: syscall bindings, `alloc` integration. |
| `nek-elf-tests` | Minimal C/Rust ELFs used to exercise the kernel at runtime. |
| `neos-driver-cardputer-adv` | Example + reference driver for the M5Stack Cardputer ADV. |
| `neos-driver-tdeck-plus` | Driver for the LILYGO T-Deck Plus (binary embedded as `binaries/neos-driver-deck`). |

## Roadmap (from code TODOs)

- Load drivers dynamically from a flash section instead of embedding them at compile time.
- Make drivers pluggable to support more devices.
- Replace placeholder error types/messages with reportable kernel errors.
- Consume the interrupt pin list in `PeripheralRequest` (currently parsed but unused).
- Decide whether programs keep (unsafe) direct hardware access via the HW API.

<!-- END OF AI-GENERATED README -->

## AI Disclaimer

### Is this AI Slop?

The architecture has been designed manually from start to finish. I even
have actual physical papers with diagrams for the driver model lol.

Most of the code has been written by hand, up until the implementation of
SPI for external drivers, where AI agents have been used sporadically to
speed up the development of things I didn't consider particularly enjoyable.

All the documentation is currently AI slop.

Agent used:

- **Qwen4-35B-A3B**: Running locally on my RX 9070XT

> **TL;DR**:  
> The documentation is AI slop, the code, except for very specific segments,
> is not.

## License

GPL-3.0-only (see [LICENSE](LICENSE)).

---
name: ne-kernel-dev
description: Develop NEK (ne-kernel), the NEOS microkernel for ESP32-S3 in no_std Rust — toolchain setup (Nix/esp-rs), build/flash/lint commands, boot flow, program manager, Expel dynamic ELF loading, syscall/driver C ABI, and repo invariants (path deps, IRAM budget, no-return entries, critical-section discipline). Use when editing ne-kernel source, docs, embedded binaries, or the related expel/nek-drv/nek-sys repos.
---

# NEK (ne-kernel) development

NEK is the microkernel core of NEOS: it boots the ESP32-S3, manages memory, dynamically loads
device drivers and user programs as ELF modules via `expel`, and exports a small C ABI
(syscalls). Programs and drivers are **separate repos' artifacts**; the kernel stays tiny.

Full docs (read these first, they are authoritative):

- `README.md` — overview, layout, build/flash quickstart
- `docs/architecture.md` — boot sequence, memory map, progman lifecycle, driver flow, safety model
- `docs/syscalls.md` — the complete kernel ↔ program/driver ABI
- `docs/development.md` — toolchain, lint status, workflows, gotchas

## Setup (first action in a new environment)

1. The kernel builds with the **esp-rs nightly toolchain** (channel `esp`) targeting
   `xtensa-esp32s3-none-elf`, and needs `rust-src` (`build-std = ["alloc", "core"]`).
   - Nix/NixOS: `nix develop` (flake.nix) or direnv (shell.nix) — both bundle the Xtensa GCC,
     `espflash` and `cargo-edit`. Note: flake and shell.nix pin different versions; bump both
     when updating one.
   - Otherwise install per <https://docs.espressif.com/projects/rust/book/getting-started/toolchain.html>
     and add `rust-src`.
2. **Path dependencies require sibling checkouts**: `Cargo.toml` references `expel = { path =
   "../expel" }` and `nek-drv = { path = "../nek-drv/nek-drv" }`. Those repos must sit next to
   `ne-kernel` in the same parent directory (they are separate git repos, not submodules).
   If they're missing, ask for them — do not vendor substitutes.
3. `.zed/settings.json` already configures rust-analyzer for the target with
   `RUSTUP_TOOLCHAIN=esp`.

## Verify a change

```bash
cargo check            # type-check (fast)
cargo check --offline  # works without network once deps are cached
cargo build            # dev build (opt-level "s" even in debug)
cargo build --release  # fat LTO release
cargo clippy           # see "known lint state" below
```

`cargo run` **flashes the board and opens the monitor** (`espflash flash --monitor --chip
esp32s3 --log-format defmt`); it is the only integration-test path — there are no host tests.
In a sandboxed/no-hardware environment, stop at `cargo check`/`clippy` and say so.

Log verbosity: `DEFMT_LOG` env (default `info`), e.g. `DEFMT_LOG=debug cargo run`.

## Invariants — breaking one causes silent misbehavior or UB

1. **Program entries must not return.** Expel entries are `extern "C" fn() -> !`; the kernel
   trampoline has no fallthrough. Test programs end with the `exit` syscall.
2. **Driver entry contract**: drivers export `#[no_mangle] extern "C" fn main() ->
   PeripheralRequest` and the kernel `transmute`s the ELF entry to that signature
   (`src/hardware.rs`). Keep `expel`'s expectations and this transmute in sync.
3. **Symbol names ARE the ABI.** The kernel publishes functions with
   `expel::elf_register_symbol("name", addr)`. Never rename or re-signature an exported symbol
   (see `docs/syscalls.md` for the full list); adding syscalls happens in
   `src/syscalls/{libc,nek}.rs` + their `export_all()`.
4. **One-time-init globals**: `PROGRAM_MANAGER`, `PERIPHERALS` (and any new global) follow the
   `UnsafeCell<MaybeUninit<T>>` + single `init()` + `critical_section::with`-guarded access
   pattern. Every read/write of manager/store state outside boot must be inside a critical
   section; peripheral stealing (`AnyPin::steal`, `.clone_unchecked()`) assumes unique ownership
   and must run exactly once during boot.
5. **Memory budgets are tiny and fixed**: IRAM heap **32 KiB** (all driver/program ELF sections
   live here — keep ELFs small), data heap 128 KiB, per-program task stack 8192 bytes, no
   `vec![]` in `progman::run`-time paths beyond the program table.
6. No_std everywhere in `src/`; `alloc` allowed but confined to kernel logic, never across the
   C ABI boundary (pointers + lengths only).
7. `main.rs` denies `clippy::mem_forget` and `clippy::large_stack_frames` — don't weaken these.

## Boot order (load-bearing; keep when reordering)

`esp_hal::init` → data heap → IRAM heap (`.rwtext`) → `esp_rtos::start` (core 0) →
`start_second_core` (core 1, for programs) → `progman::init` → spawn `run_progman_deletions` →
`hardware::init_external_driver` (driver ELF → `PeripheralStore` → `create_driver`) →
`syscalls::export_all` → first program → `pending()`.

Programs exit via `exit()`/`nek_program_run`→kernel `task_create` on core 1; teardown goes
through `PROGRAM_UNREGISTRATION_BUS` (bounded channel, capacity 16) drained by
`progman::tasks::run_progman_deletions` on core 0 — program stopping and unregistering are
deliberately split.

## Inserting test programs and drivers

`binaries/` holds prebuilt **relocatable** Xtensa ELFs embedded with `include_bytes!`:
`neos-driver-deck` (driver, `src/hardware.rs`) and `counting` (demo, `src/bin/main.rs`);
`neos-driver`, `launcher`, `panic` are spare fixtures.

1. Build the ELF in its source repo as a relocatable object (`-Wl,-r`) with a custom `_start`
   (`-Wl,-e,_start -nostartfiles`) — see the sibling `nek-elf-tests` README for exact flags.
2. Copy the result into `binaries/` (or update the `include_bytes!` path).
3. Rebuild + flash; driver init confirms via defmt logs (`Registering pin N`,
   `Creating SPI connection`, `Created device driver`).

Watch out: the README claims Cardputer ADV testing, but the currently embedded driver is the
T-Deck Plus one — verify which board actually matches before blaming your code.

## Adding a new kernel feature (order of operations)

1. Read the relevant module in `src/` (module map in `README.md`) and the matching doc.
2. Keep the boot-order invariant if touching `main.rs`.
3. New shared state ⇒ follow invariant 4 (singleton pattern + critical section) or use embassy
   primitives (`Channel`, etc.) like `PROGRAM_UNREGISTRATION_BUS`.
4. New syscall ⇒ `src/syscalls/` + `export_all()` registration + document in `docs/syscalls.md`.
5. Verify with `cargo check` + `cargo clippy`, compare against the lint baseline below.

## Known lint state (pre-existing, as of the docs pass)

`cargo clippy` reports **1 error + 5 warnings**, all pre-existing:

- `error: mutable borrow from immutable input(s)` (`clippy::mut_from_ref`, deny) —
  `GlobalProgramManager::get` returns `&mut` from `&self`. Fix by moving manager access behind
  `critical_section` wrappers rather than sprinkling more `unsafe`.
- `warning: fields name and elf are never read` — `Program` keeps them for future work.
- 3× `unsafe function's docs are missing a # Safety section` — include `progman::init`,
  `hardware::peripheral_store::pin`.

Fix these opportunistically when your change touches the same code; don't let unrelated
warning-fixes bloat a PR, but DO clear any warning you newly introduce.

## Ecosystem quick reference

| Repo (sibling dir) | Role |
| --- | --- |
| `expel` | `no_std` Xtensa ELF loader: `elf_relocate`, `elf_request`, symbol register/unregister |
| `nek-drv` | Driver SDK: `PeripheralRequest`/`SpiRequest` C types, `interrupts!` macro |
| `nek-sys` | Program SDK: syscall bindings, `GlobalAlloc` wiring |
| `nek-elf-tests` | Runtime test ELFs (counting, launcher, panic) |
| `neos-driver-tdeck-plus` / `neos-driver-cardputer-adv` | Reference device drivers |

Changes to `expel`/`nek-drv` affect this kernel's ABI surface — when in doubt, keep changes
additive and update `docs/syscalls.md` in the same pass.

## Current shaky ground (expect TODOs, don't rip them out)

- Driver binary is compile-time embedded; plan is dynamic load from flash + pluggable drivers.
- `elf_request` argv is a hardcoded placeholder (`&["amogus"]`) in `ProgramManager::run`.
- `PeripheralRequest.interrupts()` is parsed but unused by the kernel.
- Error handling is placeholder-grade (`Result<(), ()>`, panic-with-comment messages marked
  `CHANGE THIS ERROR MESSAGE LATER!!`).
- `current_task_kill` only kills the *caller*; no "kill PID X" syscall yet.

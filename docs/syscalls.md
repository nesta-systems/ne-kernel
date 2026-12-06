# Kernel ↔ Program ABI (Syscalls)

This is the contract between the NEK kernel and everything it dynamically loads:
programs and drivers. All of it is plain C ABI — symbol names are resolved by
[Expel](https://git.black.observer/neos/expel)'s symbol table at load time, not by the link
editor, so **symbol names and signatures are the ABI**. Renaming or re-signaturing an exported
function is a breaking change for every program in the wild.

## How symbol export works

- The kernel registers functions with `expel::elf_register_symbol(name, addr)`, which puts them
  into Expel's global symbol table.
- When an ELF is relocated, Expel resolves the ELF's undefined symbols (its imports) against
  that table.
- `syscalls::export_all()` registers everything in [`src/syscalls/`](../src/syscalls);
  `hardware::api::register/unregister` manages the transient hardware API.

> Availability note: syscall symbols are exported *after* the driver finishes loading, during
> boot. A driver therefore cannot call `nek_serial_print` etc. through the table during its own
> `create_driver` phase — it only uses the HW API (see below).

## `libc` syscalls (`src/syscalls/libc.rs`)

Convenience layer mimicking C runtime functions so plain C programs feel at home.

| Symbol | Signature | Behavior |
| --- | --- | --- |
| `exit` | `void exit(void)` | Kills the **calling** task: sends its PID on the unregistration bus and schedules its deletion (`progman::current_task_kill`). No exit code is carried today. |
| `sleep` | `void sleep(u32 seconds)` | Blocks the calling task for `seconds * 1_000_000` microseconds (`esp_radio_rtos_driver::usleep`). Blocking is allowed on program tasks; there is no syscall-returned-would-block construct yet. |

## `nek` syscalls (`src/syscalls/nek.rs`)

The kernel-specific API. Pointers + lengths (no NUL-termination assumed anywhere — print is
UTF-8-lossy).

| Symbol | Signature | Behavior |
| --- | --- | --- |
| `nek_serial_print` | `void nek_serial_print(const u8* ptr, usize len)` | Prints the bytes to the serial console. UTF-8-valid bytes print as-is; invalid sequences are replaced (`String::from_utf8_lossy`). Null `ptr` logs an error and returns. |
| `nek_program_run` | `void nek_program_run(const u8* elf, usize len, const u8* name_ptr, usize name_len)` | Loads and runs another ELF (same relocatable format as `binaries/*`) under the given name on core 1. Null `name_ptr` logs an error and returns. |
| `nek_alloc` | `void* nek_alloc(usize size, usize align)` | `alloc::alloc::alloc` with an explicitly passed `Layout`. |
| `nek_alloc_zeroed` | `void* nek_alloc_zeroed(usize size, usize align)` | `alloc::alloc::alloc_zeroed`. |
| `nek_realloc` | `void* nek_realloc(void* ptr, usize size, usize align, usize new_size)` | `alloc::alloc::realloc` (old `Layout` + `new_size`). |
| `nek_dealloc` | `void nek_dealloc(void* ptr, usize size, usize align)` | `alloc::alloc::dealloc` (old `Layout`). |

The four `nek_alloc*` functions are the pieces of the Rust `GlobalAlloc` glue in
[`nek-sys`](https://git.black.observer/neos/nek-sys): a Rust program can implement its global
allocator on top of them and thus allocate out of the kernel's 128 KiB heap. Layout creation is
`expect`ed inside the kernel — programs must pass valid sizes/alignments.

## Hardware API (transient; `src/hardware/api.rs`)

Only registered **while a driver is loading** (`api::register` before relocation, `api::unregister`
after `create_driver` returns). New programs cannot see or call these afterwards.

| Symbol | Signature | Behavior |
| --- | --- | --- |
| `gpio_high` | `void gpio_high(u8 gpio)` | Sets pin high. Panics with a placeholder message if the pin was not requested by the driver (TODO: proper kernel error reporting). |
| `gpio_low` | `void gpio_low(u8 gpio)` | Sets pin low. |
| `gpio_is_high` | `bool gpio_is_high(u8 gpio)` | Reads pin level. |

Pins must have been requested in the driver's `PeripheralRequest.gpios` (they are the only pins
in the store, so any other number is `Err` → panic).

## Driver contract

A **driver** is a relocatable ELF whose entry point returns what the pinout of the target device
is. The pieces (types from [`nek-drv`](https://git.black.observer/neos/nek-drv)):

### Entry point

```rust
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text")]
pub extern "C" fn main() -> PeripheralRequest { ... }
```

The kernel currently obtains the entry through `expel::elf_request` and `transmute`s it to
`extern "C" fn() -> PeripheralRequest`. Expel's own type is `ElfEntry = extern "C" fn() -> !` —
the "returns a value" trick is deliberate and flagged as a design TODO in `hardware.rs`; keep
both sides in sync when touching either.

### `PeripheralRequest` (`#[repr(C)]`)

| Field (Rust-side accessors) | Type | Meaning |
| --- | --- | --- |
| `gpios` / `gpios_len` | `*const u8` / `usize` | GPIO numbers the driver needs; each becomes a `Flex` pin in the store. |
| `interrupts` / `interrupts_len` | `*const u16` / `usize` | Interrupt pins packed as `[component type: 8 bits][pin: 8 bits]` (the `nek-drv` `interrupts!` macro builds these from `ComponentType` + pin). **Currently parsed but unused by the kernel** (see roadmap). |
| `spis` / `spis_len` | `*const SpiRequest` / `usize` | SPI bus requests; see below. |
| `create_driver_fn` | `usize` | Address of the driver's `create_driver` callback, called by the kernel once the store is built. The kernel calls it as `extern "C" fn()`. |

`PeripheralRequest::new(gpios, interrupt_pins, spis, create_driver_address)` is the constructor;
`gpios()`, `interrupts()`, `spis()`, `get_create_driver_fn()` are the read accessors the kernel uses.

### `SpiRequest` (`#[repr(C)]`)

| Field | Meaning |
| --- | --- |
| `label` | Driver-chosen unique byte used to address this connection in the store. |
| `spi` | SPI controller number (e.g. `2` → `SPI2`). |
| `sck` / `mosi` / `miso` | Bus pins (`0` = unused). |
| `cs` | Chip-select pin (driven low during transfers). |

The kernel builds these as `ExclusiveDevice<Spi<Blocking>, Output<NoDelay>>` at
80 MHz, SPI Mode 0.

### `ComponentType` IDs (`nek-drv`)

`LED = 0`, `KEYBOARD = 1`, `DISPLAY = 2`, `SD_CARD = 3`, `IR_EMITTER = 4` — used to tag
interrupt pins.

## Program contract

A **program** is any relocatable Xtensa ELF. Requirements (with the exact flags, see the
`nek-elf-tests` README):

- Compiled/linked as **relocatable**: `-Wl,-r`.
- Entry point `_start` given explicitly: `-Wl,-e,_start -nostartfiles` (relocatable objects
  have no standard crt0; the custom `_start` avoids colliding with GCC's).
- **The entry must not return** (`ElfEntry = extern "C" fn() -> !`): the kernel trampoline has no
  fallthrough handling. A program that finishes should call `exit`.
- Arguments to the entry: Expel passes `argc/argv`, but `ProgramManager::run` currently passes a
  hardcoded placeholder argv (`&["amogus"]`), so don't rely on real argv yet.
- Memory comes out of the kernel's **32 KiB IRAM heap**; keep ELFs small.
- Communication is only through the symbols above: printing, spawning, allocating, sleeping,
  exiting.

### Quick program skeleton (Rust)

```rust
#![no_std]
#![no_main]

use nek_sys::prelude::*; // bindings for the nek_* syscalls incl. a GlobalAlloc
use defmt_serial_hex::println; // or nek_serial_print directly

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    // ...
    exit(); // never return
}
```

## Stability rules for kernel changes

1. Adding a symbol is safe; **renaming, re-signaturing or removing one is not** — external
   ELFs depend on it.
2. Keep kernel-side signatures `extern "C"` with plain types (no Rust `String`/`Vec` across the
   boundary; pointers + lengths).
3. Anything temporarily registered in the HW API must also be unregistered, so the "capabilites"
   story (drivers can `steal` pins, programs can't) keeps working.

# Architecture

This document describes how NEK is put together: the boot sequence, how memory is carved up,
how programs and drivers are loaded and run, and the safety model the `unsafe` code relies on.

## Design philosophy

NEK is a **microkernel for embedded Rust**. Its scope is deliberately tiny:

- The kernel statically links the HAL (`esp-hal`), the RTOS (`esp-rtos` = FreeRTOS +
  embassy bindings), the allocator (`esp-alloc`) and an ELF loader ([`expel`](https://git.black.observer/neos/expel)).
- **Drivers are not part of the kernel binary.** They are separate executable modules, loaded
  at runtime, that request the pins they need and hand back a `create_driver` entry point.
  The kernel builds the peripheral objects from the request, then closes the temporary
  hardware API used by the driver.
- **Programs are plain dynamically-loaded native ELFs** (C, Rust or anything else that compiles
  to Xtensa relocatable objects). They run as FreeRTOS tasks pinned to core 1 and interact
  only through the C ABI exported in [`src/syscalls/`](../src/syscalls).

There is no memory isolation and no IPC beyond "run a program": programs share the kernel's
address space and heaps. Isolation of drivers (as opposed to plain programs) comes from the
transient availability of the hardware API, not from hardware protection.

## Components

```mermaid
graph TD
    subgraph c0 [Core 0 — kernel]
        BOOT["boot: esp_rtos::main (src/bin/main.rs)"]
        PM["progman: program manager"]
        SYS["syscalls: exported C ABI"]
        HW["hardware: driver loading + PeripheralStore"]
    end

    subgraph c1 [Core 1 — user programs]
        P1["program tasks (e.g. counting)"]
    end

    subgraph dyn [dynamically loaded ELFs]
        DRV["device driver ELF (binaries/neos-driver-deck)"]
    end

    subgraph deps [static dependencies]
        EXP["expel: ELF loader + symbol table"]
        RTOS["esp-rtos (FreeRTOS) + embassy-executor"]
        HAL["esp-hal"]
    end

    BOOT --> PM
    BOOT --> HW
    BOOT --> SYS
    HW -->|"expel::elf_relocate"| DRV
    HW -->|"PeripheralStore"| P1
    PM -->|"task_create (core 1)"| P1
    PM --> EXP
    SYS --> EXP
    BOOT --> RTOS
    RTOS --> HAL
```

| Module | Responsibility |
| --- | --- |
| [`src/bin/main.rs`](../src/bin/main.rs) | Boot: HAL init, heaps, second core, `progman::init`, driver init, syscall export, launching the first program. |
| [`src/hardware.rs`](../src/hardware.rs) | `init_external_driver`: register the HW API, relocate the driver ELF, translate its entry into a `PeripheralRequest`, build the `PeripheralStore`, call `create_driver`, unregister the HW API. |
| [`src/hardware/api.rs`](../src/hardware/api.rs) | The three GPIO functions temporarily exported to Expel while a driver loads. |
| [`src/hardware/peripheral_store.rs`](../src/hardware/peripheral_store.rs) | Global store of "stolen" `Flex` pins and SPI buses; lookup by pin number / SPI label. |
| [`src/progman.rs`](../src/progman.rs) | Public program-manager interface: `init`, `run`, `current_task_pid`, `current_task_kill(_async)`; the unregistration channel. |
| [`src/progman/global_program_manager.rs`](../src/progman/global_program_manager.rs) | `UnsafeCell`/`MaybeUninit` singleton wrapper for the manager. |
| [`src/progman/program_manager.rs`](../src/progman/program_manager.rs) | The program table (`Vec<Program>`), `run` (relocate + `task_create`), `unregister`, `program_from_task`. |
| [`src/progman/tasks.rs`](../src/progman/tasks.rs) | Embassy task draining the unregistration bus on core 0. |
| [`src/syscalls/`](../src/syscalls) | Symbol exports: `libc.rs` (`exit`, `sleep`) and `nek.rs` (print, run, alloc family). |
| [`build.rs`](../build.rs) | Injects `-Tdefmt.x`/`-Tlinkall.x` link args and a nicer linker-error script. |

## Boot sequence

All in [`src/bin/main.rs`](../src/bin/main.rs). The entry point is `#[esp_rtos::main] async fn main`,
which boots core 0 under the FreeRTOS-based RTOS driver with the embassy executor.

```mermaid
graph TD
    A["esp_rtos::main (core 0)"] --> B["esp_hal::init (CPU clock = max)"]
    B --> C["Global heap: 128 KiB (esp_alloc::heap_allocator!)"]
    C --> D["IRAM allocator: 32 KiB region in .rwtext (MemoryCapability::Internal)"]
    D --> E["esp_rtos::start: TIMG0.timer0 + software interrupt 0"]
    E --> F["esp_rtos::start_second_core: 64 KiB Stack, software interrupt 1 (programs live here)"]
    F --> G["progman::init(iram allocator)"]
    G --> H["spawn embassy task run_progman_deletions"]
    H --> I["hardware::init_external_driver: load driver ELF, build PeripheralStore"]
    I --> J["syscalls::export_all: publish C ABI symbols to Expel"]
    J --> K["progman::run(binaries/counting, \"counting\") on core 1"]
    K --> L["core::future::pending() forever"]
```

Notes on ordering, which is load-bearing:

- The **IRAM allocator must exist before any ELF is relocated** (drivers and programs allocate
  their sections from it).
- `progman::init` runs before driver loading so program management is available immediately.
- Syscalls are exported **after** driver init: the driver ELF itself only ever uses the HW API.
- `main` never returns: it parks on `pending()` and lets embassy/FreeRTOS own both cores.

## Memory layout

| Region | Size | Purpose |
| --- | --- | --- |
| Global data heap | `DATA_HEAP_SIZE = 128 KiB` | The default `EspHeap` (via `esp_alloc::heap_allocator!`) backing `alloc` in the kernel *and* in every loaded program that links against the kernel's allocator syscalls. |
| IRAM heap | `IRAM_HEAP_SIZE = 32 KiB` | `static mut IRAM_HEAP` placed in the `.rwtext` link section (executes from internal RAM). Exposed as `IRAM_ALLOCATOR: EspHeap` with a single `HeapRegion(MemoryCapability::Internal)`. **All driver/program ELF sections are relocated here by Expel** — this is the tightest budget in the system. |
| Core 1 stack | `PROGRAMS_STACK_SIZE = 64 KiB` | The static `Stack` handed to `esp_rtos::start_second_core` (the top-level executor stack of the program core). |
| Per-program task stack | `8192` bytes | Each program task, created with priority `0` pinned to core `1` in `ProgramManager::run` (`esp_radio_rtos_driver::task_create`). |

Because a ` peripherals会员卡 of the ESP32-S3` layout is fixed and small, the 32 KiB IRAM heap is the
main scaling constraint: large programs/drivers will fail `elf_relocate` on allocation.

## Program lifecycle

`ProgramManager` keeps a `Vec<Program>` where each `Program` holds `pid`, `name`, the relocated
`expel::Elf` (which owns/frees its IRAM allocations) and the FreeRTOS `ThreadPtr`.

```mermaid
sequenceDiagram
    participant U as Caller (kernel or program)
    participant K as progman (core 0)
    participant X as Expel
    participant R as FreeRTOS core 1

    U->>K: progman::run(program bytes, name)
    K->>X: elf_relocate(bytes, IRAM allocator)
    X-->>K: Elf (sections copied into IRAM, relocs applied)
    K->>X: elf_request(elf, argv)
    X-->>K: ElfEntry pointer (transmuted fn)
    K->>R: task_create(name, elf_task_trampoline, entry, priority 0, core 1, 8192)
    R-->>K: ThreadPtr
    Note over K: pushed into Vec<Program>, pid += 1
    R->>R: program runs (entry must not return!)
    U->>K: exit() syscall / current_task_kill()
    K->>K: send pid on PROGRAM_UNREGISTRATION_BUS
    K->>R: schedule_task_deletion(None)
    Note over K: run_progman_deletions task receives pid, unregisters Program, drops Elf (frees IRAM)
```

Details worth knowing when modifying this path:

- `elf_task_trampoline` transmutes the entry `*mut c_void` back to `ElfEntry = extern "C" fn() -> !`
  and calls it. If a program's entry ever returns, control falls out of the trampoline —
  programs **must not return from their entry point**.
- `progman::PROGRAM_UNREGISTRATION_BUS` is a bounded embassy `Channel<u32, 16>`; `current_task_kill`
  uses `try_send` and panics if full, while `current_task_kill_async` awaits.
- After `schedule_task_deletion`, the FreeRTOS task is torn down on core 1 while the *bookkeeping
  removal* happens only later on core 0, in the `run_progman_deletions` embassy task — the split
  exists to stop-the-world-free task deletion (see commit `e7148d9 fix: separate program deletion
  into stopping + unregistering`).
- `program_from_task` maps the running FreeRTOS task back to its `Program` so `current_task_pid`
  (used by `exit`) works from any program.

## Driver architecture

This is what the `feature/drivers` branch is building. Today the flow lives in
[`hardware::init_external_driver`](../src/hardware.rs):

```mermaid
graph TD
    A["init_external_driver(iram_alloc)"] --> B["api::register: export gpio_high/gpio_low/gpio_is_high to Expel"]
    B --> C["expel::elf_relocate(driver ELF bytes)"]
    C --> D["transmute entry → extern \"C\" fn() → PeripheralRequest, call it"]
    D --> E["init_peripherals(request.gpios(), request.spis())"]
    E --> F["call request.get_create_driver_fn()"]
    F --> G["api::unregister: HW API no longer callable by new programs"]
```

The contract, in words:

1. The kernel temporarily publishes a tiny HW API (GPIO read/write) through Expel's symbol table.
2. The driver ELF is relocated into the IRAM heap and its entry point is invoked. Per the
   `nek-drv` contract the entry is `extern "C" fn main() -> PeripheralRequest` (see
   [syscalls.md](syscalls.md#driver-contract) — the kernel currently `transmute`s the entry to that
   signature, which is called out as a TODO in the code).
3. The driver returns a `PeripheralRequest`: lists of GPIO numbers, interrupt pins and SPI bus
   requests, plus the address of a `create_driver` function.
4. The kernel "steals" the requested peripherals — `AnyPin::steal` for pins,
   `for_each_spi_master!` + steal for SPI controllers, `ExclusiveDevice` with 80 MHz / Mode 0
   SPI — and stores them in the global `PeripheralStore`.
5. `create_driver` is called: at this point the driver module builds its actual device drivers
   (display, keyboard, ...) using the store and its own code.
6. The HW API is unregistered so *new* programs can't call raw GPIO functions anymore
   (already-loaded code that captured the pointers still can — noted as a design question in the code).

`binaries/` currently embeds the T-Deck Plus driver (`neos-driver-deck`) with `include_bytes!`;
the TODO in `hardware.rs` is to load it dynamically from a flash section instead.

### PeripheralStore

A `GlobalPeripheralStore` (`UnsafeCell<MaybeUninit<PeripheralStore>>` + `unsafe impl Sync`) is
written once by `init_peripherals` under a critical section and read via
`peripheral_store::pin(number)`. Pins are looked up by raw GPIO number; every pin handed to a
driver is configured as `Flex` with output enabled. SPI connections are looked up by the
driver-chosen `label` byte (the first field of `SpiRequest`).

## Concurrency and safety model

The kernel mixes single-threaded kernel code (embassy, core 0) with multi-core FreeRTOS tasks,
so the shared state uses a consistent pattern:

- **One-time-init singletons** wrapped as `UnsafeCell<MaybeUninit<T>>` + `unsafe impl Sync`
  (`PROGRAM_MANAGER`, `PERIPHERALS`). They are written exactly once (during boot) and read from
  either core afterward.
- **All access to those singletons goes through `critical_section::with`** (see
  `GlobalProgramManager::run`, `GlobalProgramManager::get`, `progman::current_task_pid`,
  `run_progman_deletions`, `init_peripherals`, `pin`). Any new shared state must follow the same
  rule or get equivalent mutual exclusion.
- `unsafe` is honest about where it happens: peripheral stealing (`AnyPin::steal`,
  `peripherals.X.clone_unchecked()`), entry-point transmutes, and pointer passes across the ABI.
  The crate denies `clippy::mem_forget` and `clippy::large_stack_frames` in `main.rs`.
- `mem::forget` on HAL types is explicitly rejected: buffers must not be leaked while a
  transfer owns them.

## Known limitations / TODO backlog

Collected from `TODO`/`FIXME` comments and current behavior:

- Driver file is compile-time embedded (`include_bytes!`); planned: load dynamically from a flash
  section, make drivers pluggable per device.
- The driver entry signature (assumed `extern "C" fn() -> PeripheralRequest` vs Expel's generic
  `ElfEntry`) should be revisited — a TODO in `hardware.rs` asks Expel to stop assuming `fn() -> !`.
- `PeripheralRequest.interrupts()` is parsed but **never consumed** by the kernel.
- Error reporting is placeholder-grade: `Result<(), ()>` in `pin()`, panic messages like
  `"CHANGE THIS ERROR MESSAGE LATER!!"`, `ProgramManager::run` expects on relocation failure.
- `elf_request` is called with a hardcoded `&["amogus"]` argv in `ProgramManager::run` — real
  program arguments are not wired up yet, though Expel supports argv.
- Both `current_task_kill` variants schedule deletion of the *current* task only
  (`schedule_task_deletion(None)`); there is no "kill program X" syscall yet.

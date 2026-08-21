#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]
// #![feature(asm_experimental_arch)] // To run inline Xtensa assembly

use core::mem::MaybeUninit;

use defmt::{info, warn};
use embassy_executor::Spawner;
use esp_alloc::{EspHeap, HeapRegion, MemoryCapability};
use esp_hal::system::Stack;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::{clock::CpuClock, interrupt::software::SoftwareInterruptControl};
use nek::syscalls::export_all;
use nek::{hardware, progman};
use static_cell::ConstStaticCell;

use {esp_backtrace as _, esp_println as _};

extern crate alloc;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

const PROGRAMS_STACK_SIZE: usize = 64 * 1024;

// GLOBAL (DATA) ALLOCATOR
const DATA_HEAP_SIZE: usize = 128 * 1024;

// IRAM ALLOCATOR
const IRAM_HEAP_SIZE: usize = 32 * 1024;

#[unsafe(link_section = ".rwtext")]
static mut IRAM_HEAP: MaybeUninit<[u8; IRAM_HEAP_SIZE]> = MaybeUninit::uninit();

static mut IRAM_ALLOCATOR: EspHeap = EspHeap::empty();
//

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    info!("Device booted");

    // Set up main allocator
    esp_alloc::heap_allocator!(size: DATA_HEAP_SIZE);

    // Init the allocator
    unsafe {
        (*&raw mut IRAM_ALLOCATOR).add_region(HeapRegion::new(
            (&raw mut IRAM_HEAP) as *mut u8,
            IRAM_HEAP_SIZE,
            MemoryCapability::Internal.into(),
        ));
    }

    // Safety: The Peripheral Store of the drivers only care about pins.
    let timg0 = TimerGroup::new(unsafe { peripherals.TIMG0.clone_unchecked() });
    let software_interrupt =
        SoftwareInterruptControl::new(unsafe { peripherals.SW_INTERRUPT.clone_unchecked() });
    esp_rtos::start(timg0.timer0, software_interrupt.software_interrupt0);

    // Start second core, this one is for programs
    static STACK: ConstStaticCell<Stack<PROGRAMS_STACK_SIZE>> = ConstStaticCell::new(Stack::new());
    esp_rtos::start_second_core(
        // Safety: The Peripheral Store of the drivers only care about pins.
        unsafe { peripherals.CPU_CTRL.clone_unchecked() },
        software_interrupt.software_interrupt1,
        STACK.take(),
        || {
            // Later on we could theoretically init some core apps directly from here
        },
    );

    info!("Allocators created, second core initialized");

    // Get allocator
    let alloc = unsafe { &*(&raw const IRAM_ALLOCATOR) };

    // Start program manager
    unsafe {
        progman::init(alloc);
    }
    spawner.spawn(
        progman::tasks::run_progman_deletions()
            .expect("Program deletion task won't run. Can't start"),
    );

    info!("Program manager started");

    // START DEVICE DRIVERS !!!
    warn!("ENTERING HELL");
    hardware::init_external_driver(alloc).expect("Couldn't initialize device drivers!!");

    // Export symbols for programs
    export_all();
    info!("ELF Symbols Exported!");

    // Get code and run it.
    let counting = include_bytes!("../../binaries/counting");
    progman::run(counting, "counting");

    // Run other tasks
    core::future::pending::<()>().await;
    loop {}
}

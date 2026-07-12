#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]
#![feature(asm_experimental_arch)] // To run inline Xtensa assembly

use core::mem::MaybeUninit;

use defmt::info;
use embassy_executor::Spawner;
use esp_alloc::{EspHeap, HeapRegion, MemoryCapability};
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use expel::elf_request;
use nek::symbols::export_all;

use {esp_backtrace as _, esp_println as _};

extern crate alloc;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

// GLOBAL (DATA) ALLOCATOR
const DATA_HEAP_SIZE: usize = 128 * 1024;

// IRAM ALLOCATOR
const IRAM_HEAP_SIZE: usize = 32 * 1024; // 32 KB

#[unsafe(link_section = ".rwtext")]
static mut IRAM_HEAP: MaybeUninit<[u8; IRAM_HEAP_SIZE]> = MaybeUninit::uninit();

static mut IRAM_ALLOCATOR: EspHeap = EspHeap::empty();
//

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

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

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    info!("Embassy initialized!");

    export_all();

    info!("ELF Symbols Exported!");

    // Get allocator
    let alloc = unsafe { &*(&raw const IRAM_ALLOCATOR) };

    // Get code and run it.
    let elf = include_bytes!("../../binaries/elf_dbg.elf");
    // let elf = include_bytes!("../../binaries/single_print.elf");
    // let elf = include_bytes!("../../binaries/single_add.elf");
    // let elf = include_bytes!("../../binaries/c.elf");
    // let elf = include_bytes!("../../binaries/fn_ptr_test.elf");

    // Relocate
    let elf = expel::elf_relocate(elf, alloc).expect("Lil' error in ELF stuff :(");

    // let literal = unsafe { *(elf.sections.literal.addr as *const u32) };
    // info!("literal[0] = {:#010x}", literal);

    // let text = elf.sections.text.addr as *const u32;
    // for i in 0..((elf.sections.text.size + 3) / 4) {
    //     let word = unsafe { *text.add(i as usize) };
    //     info!("text[{}] = {:#010x}", i, word);
    // }

    info!("Relocated! Running...");

    unsafe { core::arch::asm!("memw", "isync") };

    let returned_val = elf_request(&elf, &["amogus"]);
    info!("Obtained this from Payload: {}", returned_val);

    loop {}
}

#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]
#![feature(asm_experimental_arch)] // To run inline Xtensa assembly

use core::{
    mem::{MaybeUninit, transmute},
    ptr::copy_nonoverlapping,
};

use allocator_api2::vec::Vec;
use defmt::info;
use embassy_executor::Spawner;
use esp_alloc::{EspHeap, HeapRegion, MemoryCapability};
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use {esp_backtrace as _, esp_println as _};

extern crate alloc;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

// CREATE TEST ALLOCATOR FOR EXECUTABLE CODE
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

    info!("Beginning test...");

    // Get code and run it.
    let program_bytes = include_bytes!("../../binaries/return67.text");
    let alloc = unsafe { &*(&raw const IRAM_ALLOCATOR) };

    info!(
        "Obtained bytes of payload, obtained reference to allocator. PAYLOAD: {:?}",
        program_bytes
    );

    let word_count = (program_bytes.len() + 3) / 4;
    let mut vec = Vec::<u32, _>::with_capacity_in(word_count, alloc);
    info!("Allocated with a capacity of {}", program_bytes.len());

    // Copy into Vec
    // TODO: Make sure everything is aligned first! We don't manually align `program_bytes` so it might not always work
    let dest_ptr = vec.as_mut_ptr() as *mut u32;
    unsafe {
        copy_nonoverlapping(program_bytes.as_ptr() as *const u32, dest_ptr, word_count);
        vec.set_len(word_count);
    }

    info!("Bomb has been planted; payload is in the heap");

    let returned_val = unsafe {
        core::arch::asm!("memw"); // Memory wait, for waiting until all read/write operations are done
        core::arch::asm!("isync"); // Instruction sync, to flush the instruction pipeline

        info!(":flushge:");

        let func_ptr = vec.as_ptr();
        let func: extern "C" fn() -> i32 = transmute(func_ptr);

        info!("Transmuted vector's data pointer as function, running...");

        func()
    };
    info!("Obtained this from Payload: {}", returned_val);

    loop {}
}

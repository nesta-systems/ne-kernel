use core::error::Error;

use alloc::boxed::Box;
use allocator_api2::alloc::Allocator;

pub mod api;

/// Initializes the device's hardware using a dynamically loaded Driver file
///
/// This function does the following:
///
/// 1. Store Peripherals into structure, assign handles to peripherals
/// 2. Registers the `HW API` to Expel
/// 3. Finds and loads the Driver file\*
///
/// -- THIS SPACE TENDS TO BE RE-DESIGNED AND RE-DEFINED, I'LL ADD IT LATER. SEE CODE COMMENTS FOR UPDATED INFO --
///
/// X. Unregisters the `HW API` from Expel. This prevents **new** programs from using hardware directly
///
/// After `build_drivers` is called, assuming that there are no errors, it will be safe to call the `HAL API`.
///
/// > \*_Finds and loads the Driver file_: For now, the Driver file is hard-coded, but it should be
/// > installed separately and loaded dynamically from a section in Flash
pub fn init_external_driver(iram_alloc: impl Allocator) -> Result<(), Box<dyn Error>> {
    // Store Peripherals in a very cool and very nice structure

    // Register API, load driver, etc.
    api::register();
    let driver_file = include_bytes!("../binaries/panic");
    let driver = expel::elf_relocate(driver_file, iram_alloc)?;

    // Crabs

    // Now we can unregister the `HW API` from Expel
    api::unregister();
    Ok(())
}

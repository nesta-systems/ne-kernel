use core::{error::Error, mem::transmute};

use alloc::boxed::Box;
use allocator_api2::alloc::Allocator;
use defmt::info;
use nek_drv::PeripheralRequest;

use crate::hardware::peripheral_store::init_peripherals;

pub mod api;
pub mod peripheral_store;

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
    // Register API, load driver, etc.
    api::register();
    let driver_file = include_bytes!("../binaries/neos-driver-deck");
    let driver = expel::elf_relocate(driver_file, iram_alloc)?;

    // Get entry point and call it.
    // TODO: Consider making Expel not assume that the entry point is always an `extern "C" fn() -> !`
    let entry: extern "C" fn() -> PeripheralRequest =
        unsafe { transmute(expel::elf_request(&driver, &[]).expect("No entry point?")) };

    info!("Entry point obtained, calling driver to obtain a peripheral request");
    let request = entry();
    info!("Request obtained, preparing requested peripherals");

    unsafe {
        init_peripherals(request.gpios(), request.spis());
    }

    // Create the driver using the code in the imported HAL
    let create_driver = request.get_create_driver_fn();
    info!("Creating device drivers, calling driver module");
    create_driver();

    // Now we can safely unregister the `HW API` from Expel, it only prevents _new_ programs from using said API
    // TODO: Consider leaving some of the API usable to program to allow (unsafe) direct hardware usage in programs
    api::unregister();

    Ok(())
}

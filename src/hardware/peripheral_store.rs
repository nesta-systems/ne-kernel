use core::{cell::UnsafeCell, mem::MaybeUninit};
use defmt::{error, info, warn};
use esp_hal::gpio::{AnyPin, Flex};

use alloc::vec::Vec;

pub struct PeripheralStore {
    /// Pins. The first element is the index and the second one is the interface to the pin
    pub gpio: Vec<(u8, Flex<'static>)>,
}

struct GlobalPeripheralStore {
    inner: UnsafeCell<MaybeUninit<PeripheralStore>>,
}
unsafe impl Sync for GlobalPeripheralStore {}

static PERIPHERALS: GlobalPeripheralStore = GlobalPeripheralStore {
    inner: UnsafeCell::new(MaybeUninit::uninit()),
};

// ------

/// Transforms a slice of pin numbers to actual pins that the driver can interact with
fn get_pins(gpios: &[u8]) -> Vec<(u8, Flex<'static>)> {
    gpios
        .iter()
        .map(|&pin| unsafe {
            info!("Registering pin {}", &pin);
            let mut gpio = Flex::new(AnyPin::steal(pin));
            gpio.set_output_enable(true);
            (pin, gpio)
        })
        .collect()
}

/// Initializes the global Peripheral Store object with the ESP-HAL
/// peripherals.
///
/// # SAFETY:
///
/// This function must only be called once in the entire program.
pub unsafe fn init_peripherals(gpios: &[u8]) {
    let gpio_vector = get_pins(gpios);
    critical_section::with(|_| unsafe {
        (*PERIPHERALS.inner.get()).write(PeripheralStore { gpio: gpio_vector });
    });
    warn!("Saved peripherals in store");
}

/// Obtains a mutable reference to the global Peripheral Store.
///
/// # SAFETY:
///
/// `init_peripherals` must be called before calling this function, since
/// it returns a reference to an object that might be uninitialized.
unsafe fn obtain_peripherals_mut() -> &'static mut PeripheralStore {
    critical_section::with(|_| unsafe { (*PERIPHERALS.inner.get()).assume_init_mut() })
}

pub unsafe fn pin(number: u8) -> Result<&'static mut Flex<'static>, ()> {
    let peripherals = unsafe { obtain_peripherals_mut() };
    match peripherals.gpio.iter_mut().find(|pin| pin.0 == number) {
        Some(pin) => {
            info!("Found pin {}", number);
            Ok(&mut pin.1)
        }
        None => {
            error!("Attempted to obtain pin {}", number);
            // TODO: Change this to a proper error for reporting
            Err(())
        }
    }
}

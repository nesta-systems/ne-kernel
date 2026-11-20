use core::{cell::UnsafeCell, mem::MaybeUninit};
use defmt::{error, info, warn};
use embedded_hal_bus::spi::{ExclusiveDevice, NoDelay};
use esp_hal::{
    Blocking,
    gpio::{AnyPin, Flex, Level, Output, OutputConfig},
    spi::{
        Mode,
        master::{AnySpi, Config, Spi},
    },
    time::Rate,
};

use alloc::vec::Vec;
use nek_drv::SpiRequest;

pub type SpiConnection = ExclusiveDevice<Spi<'static, Blocking>, Output<'static>, NoDelay>;

pub struct PeripheralStore {
    /// Pins. The first element is the index and the second one is the interface to the pin
    pub gpio: Vec<(u8, Flex<'static>)>,
    /// SPI Connections, this can't be right but it's a test... maybe
    pub spi: Vec<(u8, SpiConnection)>,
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

/// Steal all SPI peripherals so that they can be used dynamically
pub fn steal_spi_peripherals() -> Vec<(u8, AnySpi<'static>)> {
    // It warns because of an unused mut; we can ignore this because we _are_ pushing data into the vector within the macro
    #[allow(unused_mut)]
    let mut v = Vec::new();
    esp_metadata_generated::for_each_spi_master! {
        (all $(($instance:ident, $sys:ident, $sclk:ident [$($cs:ident),*] [$($sio:ident),*] $($is_qspi:literal)?)),*) => {
            $(
                {
                    let name = stringify!($instance); // e.g. "SPI2"
                    let n: u8 = name.trim_start_matches("SPI").parse().unwrap();
                    let peri = unsafe { esp_hal::peripherals::$instance::steal() };
                    v.push((n, AnySpi::from(peri)));
                }
            )*
        };
    }
    v
}

/// Transforms a slice of SPI requests to actual SPI connections in the worst possible way
fn get_spis(spis: &[SpiRequest]) -> Vec<(u8, SpiConnection)> {
    let mut spi_peripherals = steal_spi_peripherals();

    spis.iter()
        .map(|spi| unsafe {
            info!("Creating SPI connection");
            let peripheral = spi_peripherals
                .iter()
                .find(|(n, _)| spi.spi == *n)
                .expect("ERROR: SPI connection not found");

            // Get necessary pins
            let sck = AnyPin::steal(spi.sck);
            let mosi = AnyPin::steal(spi.mosi);

            let cs = Output::new(AnyPin::steal(spi.cs), Level::Low, OutputConfig::default());

            // Create config
            let spi_config = Spi::new(
                spi_peripherals.swap_remove(peripheral.0 as usize).1,
                Config::default()
                    .with_frequency(Rate::from_mhz(80))
                    .with_mode(Mode::_0),
            )
            .unwrap()
            .with_sck(sck)
            .with_mosi(mosi);

            // Create device (Exclusive Device for now :( )
            // TODO: Change ExclusiveDevice to something else
            (
                spi.label,
                ExclusiveDevice::new_no_delay(spi_config, cs)
                    .expect("Couldn't create SPI device :(((("),
            )
        })
        .collect()
}

/// Initializes the global Peripheral Store object with the ESP-HAL
/// peripherals.
///
/// # SAFETY:
///
/// This function must only be called once in the entire program.
pub unsafe fn init_peripherals(gpios: &[u8], spis: &[SpiRequest]) {
    let gpio_vector = get_pins(gpios);
    let spi_vector = get_spis(spis);

    critical_section::with(|_| unsafe {
        (*PERIPHERALS.inner.get()).write(PeripheralStore {
            gpio: gpio_vector,
            spi: spi_vector,
        });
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

# NEK - NE Kernel

The Kernel for NEOS (AnyOS), yet another operating system for ESP32s.

Currently, this is just a bunch of Cardputer ADV drivers on an otherwise
empty firmware. Eventually this will become a testing ground for an ELF
loader for Xtensa. When the loader is ready, this will become an OS written
around that loader, which would enable you to write applications for any
ESP32 device that run natively, instantly.

## Notes and the technical side

This firmware is written in `no_std` Rust instead of C++. It doesn't use the
ESP-IDF or Arduino libraries, including the official cardputer library from
M5Stack. This is the roadmap for drivers of the Cardputer.

Why do I bring up the Cardputer? Because this is a work in progress and I've
forked this project from an existing one I had lying around that was for the
Cardputer ADV. This firmware should work for any (Xtensa?) ESP32-based device
but for now it's only for the Cardputer to simplify development.

"Why Rust? There are already ELF loader libraries for Xtensa ESP32 boards for
IDF and C++ has more support and tools." All of that is correct, but I like
the Rust ecosystem (just `cargo run` and the code is running on the board),
I already know how embedded Rust works and with the `no_std` ESP-HAL library
I can make smaller firmware, which I prefer.

- [x] **G0**
- [x] **Display**
- [x] **Cardputer ADV Keyboard**
  - [ ] **Cardputer** (not ADV) **Keyboard**: Can't test
- [ ] **SD Card**
- [ ] **IR Emitter**
- [ ] **Audio In/Out**
- [ ] **LoRa Cap**
- [ ] **Gyro / Accelerometer**

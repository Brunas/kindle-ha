//! kindle-ui: a small toolkit for native Home Assistant apps on jailbroken Kindles.
//!
//! - `screen`: device profile (size, rotation, scale) and settings files
//! - `canvas`: 8-bit gray canvas, shapes, icons, IBM Plex text
//! - `widgets`: the shared visual vocabulary (header, band, tiles, buttons, icons)
//! - `display`: sends the canvas to the e-ink panel through FBInk, with the right waveform
//! - `input`: touchscreen and hardware buttons
//! - `ha`: Home Assistant WebSocket client
//! - `mqtt`: MQTT publisher (Home Assistant discovery)
//! - `i18n`: on-screen language

pub mod canvas;
pub mod display;
pub mod ha;
pub mod i18n;
pub mod input;
pub mod mqtt;
pub mod screen;
pub mod widgets;

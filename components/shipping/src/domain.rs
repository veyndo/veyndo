//! Rules of carrier booking and packages, free of I/O.
pub mod booking;
/// Keep the existing public address API for shipping consumers.
pub use veyndo_geography::service as geography;
pub mod split;

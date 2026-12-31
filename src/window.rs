#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(target_os = "android")]
mod mobile;

#[cfg(not(target_os = "android"))]
pub use desktop::{connect, when_native};
#[cfg(target_os = "android")]
pub use mobile::{connect, when_native};

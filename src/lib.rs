pub mod config;
pub mod console;
pub mod error;
pub mod execute;
#[cfg(feature = "handler")]
pub mod handler;
#[cfg(feature = "mail")]
pub mod mail;
pub mod schedule;

cfg_if::cfg_if! {
    if #[cfg(windows)] {
        mod windows;
        use windows as sys;
    } else {
        mod unix;
        use unix as sys;
    }
}

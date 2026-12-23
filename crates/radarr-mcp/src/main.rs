#![doc = include_str!("../README.md")]

mod app;
mod commands;
mod config;
#[cfg(test)]
mod log_capture;
mod logging;
mod shared;
mod stdio;
mod tools;

fn main() -> std::process::ExitCode {
    app::run()
}

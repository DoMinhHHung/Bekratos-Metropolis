//! Bekratos Metropolis desktop entry point.
//!
//! Keeps the executable thin: construct the application via [`app::build_app`]
//! and run it. All plugin composition and configuration live in the `app`
//! and `config` modules.

mod app;
mod config;
mod diagnostics;
mod input;

fn main() {
    app::build_app().run();
}

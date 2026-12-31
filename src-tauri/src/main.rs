#![windows_subsystem = "windows"]
mod dashboard;
mod portable_swap;
mod queue;
mod schedule;
#[cfg(test)]
mod tests;
mod uninstall;
fn main() {
    dashboard::start()
}

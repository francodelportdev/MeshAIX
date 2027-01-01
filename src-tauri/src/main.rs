// Without this, the installed app opens a console on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    meshaix_lib::run()
}

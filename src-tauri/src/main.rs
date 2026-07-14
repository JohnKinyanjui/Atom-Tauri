// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Prefer the discrete NVIDIA GPU on Optimus laptops (Windows).
#[cfg(target_os = "windows")]
#[used]
#[no_mangle]
pub static NvOptimusEnablement: i32 = 1;

/// Prefer the discrete AMD GPU on PowerXpress / switchable graphics (Windows).
#[cfg(target_os = "windows")]
#[used]
#[no_mangle]
pub static AmdPowerXpressRequestHighPerformance: i32 = 1;

fn main() {
    // Ensure WebView2 keeps GPU acceleration even when tauri.conf is overridden by env.
    // Callers can still set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS before launch.
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            concat!(
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection ",
                "--enable-gpu ",
                "--enable-gpu-rasterization ",
                "--enable-zero-copy ",
                "--ignore-gpu-blocklist ",
                "--enable-native-gpu-memory-buffers ",
                "--disable-gpu-driver-bug-workarounds"
            ),
        );
    }

    atom_tauri_lib::run()
}

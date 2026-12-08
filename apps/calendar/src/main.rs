#![windows_subsystem = "windows"]

fn main() -> anyhow::Result<()> {
    // Web parity: the webapp renders at html `zoom: 1.25` on desktop
    // (layout px * 1.25 = visual px). Match it so the calendar's fixed
    // topbar coordinates, its 264px sidebar, its 56px gutters and every
    // 34px row land on the web's CSS px one-for-one.
    //
    // This is the same line apps/notes/src/main.rs carries. Without it the
    // calendar renders at scale 1.0: 1 logical px == 1 device px, so every
    // fixed coordinate lands 20% short of where the web puts it (the topbar's
    // Create button measured device x 871..1005 against the web's
    // 1072..1171 CSS = 1340..1464 device).
    if std::env::var("SLINT_SCALE_FACTOR").is_err() {
        std::env::set_var("SLINT_SCALE_FACTOR", "1.25");
    }
    // Force PerMonitorV2 DPI awareness BEFORE any window is created, so Slint
    // receives the true system scale factor (no Windows bitmap scaling / clipping).
    #[cfg(target_os = "windows")]
    {
        extern "system" {
            fn SetProcessDpiAwarenessContext(value: isize) -> i32;
        }
        const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
        let ok = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if ok == 0 {
            eprintln!("[calendar] warning: SetProcessDpiAwarenessContext failed");
        }
    }
    calendar::run()
}

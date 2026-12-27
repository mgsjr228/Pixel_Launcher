use super::*;
#[test]
fn desktop_frames() {
    let Some(out) = std::env::var_os("PIXEL_PROOFS").map(std::path::PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&out).unwrap();
    PROFILE.set(out.clone()).unwrap();
    assert!(paint::init());
    unsafe {
        platform::RoInitialize(0);
    }
    let mut cfg = std::fs::read_to_string(out.join("Pixel.settings"))
        .ok()
        .and_then(|text| config::Config::parse(&text, false))
        .unwrap_or_default();
    suite::migrate(&mut cfg);
    let mut ui = view::Ui::new(cfg);
    ui.apps.catalog = ui.cfg.pins.clone();
    ui.filter();
    for (scale, w, h) in [
        (100, 1920, 1080),
        (125, 1920, 1080),
        (150, 2560, 1440),
        (200, 3840, 2160),
        (100, 1280, 720),
    ] {
        ui.dpi = scale as f32 / 100.;
        ui.screen.work = platform::Rect {
            l: 0,
            t: 0,
            r: w,
            b: h,
        };
        ui.screen.bounds = ui.screen.work;
        ui.editing = false;
        ui.section = 0;
        for (i, name) in [
            "dock", "shade", "start", "bar", "clock", "settings", "hub", "menu", "editor", "board",
        ]
        .into_iter()
        .enumerate()
        {
            let frame = match i {
                0 => ui.dock(),
                1 => ui.shade(),
                2 => ui.start(),
                3 => ui.bar(),
                4 => ui.clock(),
                5 => ui.options(),
                6 => ui.hub_frame(),
                7 => {
                    ui.menu_id = ui.cfg.pins.first().cloned().unwrap_or_default();
                    ui.menu()
                }
                8 => {
                    ui.editing = true;
                    ui.shade()
                }
                _ => ui.board(),
            };
            frame.c.flush();
            let suffix = if h == 720 { "-720p" } else { "" };
            assert!(frame
                .c
                .png(&out.join(format!("{name}-{scale}{suffix}.png"))));
            assert_eq!(pixel_files::typography::fallbacks(), 0, "{name} {scale}");
        }
    }
}

use super::capture::run_bounded;
use super::worker::{may_retry_after_timeout, texel_size};
use super::*;

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
}

/// A fake `gsettings`/`xfconf-query`: answers from a table, `None` otherwise.
fn fake(
    table: &'static [(&'static str, &'static str)],
) -> impl Fn(&str, &[&str]) -> Option<String> {
    move |program: &str, args: &[&str]| {
        let key = format!("{program} {}", args.join(" "));
        table
            .iter()
            .find(|(k, _)| key.ends_with(k))
            .map(|(_, v)| v.to_string())
    }
}

const GNOME: &[(&str, &str)] = &[
    ("picture-uri", "'file:///home/user/.config/background'"),
    ("picture-options", "'zoom'"),
    ("primary-color", "'#000000000000'"),
    ("color-scheme", "'default'"),
];

#[test]
fn gnome_wallpaper_from_gsettings() {
    let run = fake(GNOME);
    let wallpaper = discover("ubuntu:GNOME", &run, Path::new("/nope"), Path::new("/nope"))
        .expect("gnome answers");
    assert_eq!(
        wallpaper,
        Wallpaper {
            path: Some(PathBuf::from("/home/user/.config/background")),
            fit: Fit::Zoom,
            primary: [0, 0, 0],
        }
    );
}

#[test]
fn gnome_dark_scheme_uses_the_dark_picture() {
    const DARK: &[(&str, &str)] = &[
        ("picture-uri-dark", "'file:///dark%20one.png'"),
        ("picture-uri", "'file:///light.png'"),
        ("picture-options", "'scaled'"),
        ("primary-color", "'#FFFF80000000'"),
        ("color-scheme", "'prefer-dark'"),
    ];
    let run = fake(DARK);
    let wallpaper = discover("GNOME", &run, Path::new("/nope"), Path::new("/nope")).unwrap();
    assert_eq!(wallpaper.path, Some(PathBuf::from("/dark one.png")));
    assert_eq!(wallpaper.fit, Fit::Scaled);
    assert_eq!(wallpaper.primary, [255, 128, 0]);
}

#[test]
fn gnome_none_option_means_colour_only() {
    const NONE: &[(&str, &str)] = &[
        ("picture-uri", "''"),
        ("picture-options", "'none'"),
        ("primary-color", "'#336699000000'"),
    ];
    let run = fake(NONE);
    let wallpaper = discover("GNOME", &run, Path::new("/nope"), Path::new("/nope")).unwrap();
    assert_eq!(wallpaper.fit, Fit::Solid);
    assert_eq!(wallpaper.path, None);
    // Sixteen bits a channel: 3366 9900 0000, so the high bytes are 33 99 00.
    assert_eq!(wallpaper.primary, [0x33, 0x99, 0x00]);
}

#[test]
fn no_settings_tool_means_no_wallpaper() {
    let run = |_: &str, _: &[&str]| None;
    assert_eq!(
        discover("GNOME", &run, Path::new("/nope"), Path::new("/nope")),
        None
    );
}

#[test]
fn uri_and_path_parsing() {
    assert_eq!(
        file_path("file:///home/a%20b/x.png"),
        Some(PathBuf::from("/home/a b/x.png"))
    );
    assert_eq!(
        file_path("/usr/share/x.jpg"),
        Some(PathBuf::from("/usr/share/x.jpg"))
    );
    assert_eq!(file_path("relative.png"), None);
    assert_eq!(unquote("'file:///x'"), Some("file:///x".to_string()));
    assert_eq!(unquote("''"), None);
    assert_eq!(colour("'#FFFFFFFFFFFF'"), Some([255, 255, 255]));
    assert_eq!(colour("#0a0b0c"), Some([0x0a, 0x0b, 0x0c]));
    assert_eq!(colour("'nonsense'"), None);
}

#[test]
fn fit_names_map_to_fits() {
    assert_eq!(fit_from_name("zoom"), Fit::Zoom);
    assert_eq!(fit_from_name("spanned"), Fit::Spanned);
    assert_eq!(fit_from_name("wallpaper"), Fit::Wallpaper);
    assert_eq!(fit_from_name("none"), Fit::Solid);
    assert_eq!(xfce_fit("5"), Fit::Zoom);
    assert_eq!(xfce_fit("4"), Fit::Scaled);
}

#[test]
fn kde_and_script_wallpapers_are_read() {
    let kde = "[Containments][2][Wallpaper][org.kde.image][General]\n\
               Image=file:///usr/share/wallpapers/Flow/contents/images/1920x1080.png\n\
               FillMode=2\n\
               [Containments][3]\n";
    assert_eq!(
        kde_wallpaper(kde),
        Some((
            PathBuf::from("/usr/share/wallpapers/Flow/contents/images/1920x1080.png"),
            Fit::Zoom
        ))
    );
    let feh = "#!/bin/sh\nfeh --no-fehbg --bg-fill '/home/u/a b.jpg'\n";
    assert_eq!(
        fehbg(feh),
        Some((PathBuf::from("/home/u/a b.jpg"), Fit::Zoom))
    );
    let nitro = "[xin_-0]\nfile=/home/u/n.png\nmode=4\n";
    assert_eq!(
        nitrogen(nitro),
        Some((PathBuf::from("/home/u/n.png"), Fit::Zoom))
    );
}

#[test]
fn desktop_hint_orders_the_lookup() {
    assert_eq!(order("ubuntu:GNOME")[0], Family::Gnome);
    assert_eq!(order("X-Cinnamon")[0], Family::Cinnamon);
    assert_eq!(order("")[0], Family::Gnome);
    assert_eq!(order("XFCE").len(), 7);
}

#[test]
fn env_override_values() {
    assert_eq!(Pref::from_env(Some("backdrop")), Pref::Backdrop);
    assert_eq!(Pref::from_env(Some(" Frost ")), Pref::Frost);
    assert_eq!(Pref::from_env(Some("solid")), Pref::Solid);
    assert_eq!(Pref::from_env(Some("nonsense")), Pref::Auto);
    assert_eq!(Pref::from_env(None), Pref::Auto);
}

#[test]
fn paused_glass_and_solid_need_no_backdrop_work() {
    // While glass is paused the surfaces draw Solid unless the env names a
    // look, so reading, blurring and capturing would be invisible work.
    assert!(!wanted(Pref::Auto));
    assert!(!wanted(Pref::Solid));
    // The explicit overrides still ask for the glass look.
    assert!(wanted(Pref::Backdrop));
    assert!(wanted(Pref::Frost));
}

#[test]
fn blur_of_a_known_pixel() {
    // One white pixel on black, sigma 1. The centre keeps k0 * k0 of it,
    // with k0 = 0.39903 for this kernel, so 255 * k0^2 = 40.6, rounded to 41.
    let mut img = RgbaImage::from_pixel(5, 5, Rgba([0, 0, 0, 255]));
    img.put_pixel(2, 2, Rgba([255, 255, 255, 255]));
    let out = blur(&img, 1.0);
    assert_eq!(out.get_pixel(2, 2)[0], 41);
    // Symmetric: the four neighbours match.
    assert_eq!(out.get_pixel(1, 2), out.get_pixel(3, 2));
    assert_eq!(out.get_pixel(2, 1), out.get_pixel(2, 3));
    // Alpha is untouched by the blur of an opaque image.
    assert_eq!(out.get_pixel(0, 0)[3], 255);
}

#[test]
fn blur_is_deterministic_and_keeps_flat_colour() {
    let mut img = RgbaImage::new(7, 6);
    for (x, y, p) in img.enumerate_pixels_mut() {
        *p = Rgba([(x * 37 + y * 11) as u8, (x * 5) as u8, (y * 40) as u8, 255]);
    }
    assert_eq!(blur(&img, 2.5), blur(&img, 2.5));

    let flat = RgbaImage::from_pixel(9, 9, Rgba([90, 120, 150, 255]));
    assert_eq!(blur(&flat, 4.0), flat, "a flat colour stays flat");
    assert_eq!(blur(&img, 0.0), img, "sigma 0 is the identity");
}

#[test]
fn compose_places_the_image_by_fit() {
    // 4:3 image on a 16:9 canvas, texels: zoom crops the sides, scaled leaves bars.
    let src = (400, 300);
    assert_eq!(
        placement(Fit::Zoom, src, (480, 270)),
        Some((480, 360, 0, -45))
    );
    assert_eq!(
        placement(Fit::Scaled, src, (480, 270)),
        Some((360, 270, 60, 0))
    );
    assert_eq!(
        placement(Fit::Stretched, src, (480, 270)),
        Some((480, 270, 0, 0))
    );
    assert_eq!(placement(Fit::Solid, src, (480, 270)), None);
}

#[test]
fn canvas_is_the_monitor_under_the_window() {
    let left = rect(0.0, 0.0, 1920.0, 1080.0);
    let right = rect(1920.0, 0.0, 1280.0, 1024.0);
    let monitors = [left, right];
    // Mostly on the right monitor.
    let window = rect(1800.0, 100.0, 483.0, 640.0);
    assert_eq!(canvas_for(&monitors, window, false), Some(right));
    // Spanned covers both.
    assert_eq!(
        canvas_for(&monitors, window, true),
        Some(rect(0.0, 0.0, 3200.0, 1080.0))
    );
    assert_eq!(canvas_for(&[], window, false), None);
}

#[test]
fn crop_maths_at_scale_one() {
    // Window at (100, 50) on a 1920x1080 monitor, 1.0 scale. One texel is 4 px.
    let canvas = rect(0.0, 0.0, 1920.0, 1080.0);
    let window = Pos2::new(100.0, 50.0);
    let map = Mapping::new(TextureId::Managed(1), canvas, window);
    let texels = (1920.0 / DOWNSCALE, 1080.0 / DOWNSCALE);
    let origin = map.uv(Pos2::ZERO);
    assert!((origin.x * texels.0 - 25.0).abs() < 1e-4);
    assert!((origin.y * texels.1 - 12.5).abs() < 1e-4);
    // The window's far corner lands at 483 px, 640 px further on.
    let corner = map.uv(Pos2::new(483.0, 640.0));
    assert!((corner.x * texels.0 - (100.0 + 483.0) / DOWNSCALE).abs() < 1e-4);
    assert!((corner.y * texels.1 - (50.0 + 640.0) / DOWNSCALE).abs() < 1e-4);
}

#[test]
fn crop_maths_at_scale_one_and_a_half() {
    // Physical 2880x1620 monitor. The texture is 720x405 texels at 1.5 scale.
    let canvas = rect(0.0, 0.0, 1920.0, 1080.0);
    let scale = 1.5;
    let texels = texel_size(canvas, scale);
    assert_eq!(texels, (720, 405));
    let map = Mapping::new(TextureId::Managed(1), canvas, Pos2::new(100.0, 50.0));
    // Window at physical (150, 75): texel (37.5, 18.75).
    let origin = map.uv(Pos2::ZERO);
    assert!((origin.x * 720.0 - 37.5).abs() < 1e-3);
    assert!((origin.y * 405.0 - 18.75).abs() < 1e-3);
}

#[test]
fn crop_maths_on_a_second_monitor_at_one_and_a_half() {
    // The second monitor starts at logical (1920, 0). A window at (2000, 30)
    // sits 80 px into it. Texels are 720 wide for 1920 logical px.
    let right = rect(1920.0, 0.0, 1920.0, 1080.0);
    let map = Mapping::new(TextureId::Managed(1), right, Pos2::new(2000.0, 30.0));
    let origin = map.uv(Pos2::ZERO);
    assert!((origin.x * 720.0 - 30.0).abs() < 1e-3, "80 px at 1.5 scale");
    assert!((origin.y * 405.0 - 11.25).abs() < 1e-3);
}

#[test]
fn rounded_outline_stays_inside_its_rect() {
    let window = rect(10.0, 20.0, 483.0, 640.0);
    let ring = rounded_ring(window, 12.0);
    assert_eq!(ring.len(), 4 * (CORNER_STEPS + 1));
    assert!(ring.iter().all(|p| window.expand(1e-3).contains(*p)));
    // A capsule: radius half the height.
    let pill = rect(0.0, 0.0, 220.0, 56.0);
    let ring = rounded_ring(pill, 28.0);
    assert!(ring.iter().all(|p| pill.expand(1e-3).contains(*p)));
}

#[test]
fn sigma_follows_the_design_radius_and_scale() {
    // 40 px blur at 1.0: sigma 20 px, which is 5 texels.
    assert!((sigma_texels(WINDOW_BLUR_RADIUS, 1.0) - 5.0).abs() < 1e-6);
    // 12 px blur at 1.5: sigma 6 px, which is 9 physical px, or 2.25 texels.
    assert!((sigma_texels(PILL_BLUR_RADIUS, 1.5) - 2.25).abs() < 1e-6);
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn capture_setting_defaults_to_capture() {
    assert_eq!(CapturePref::from_env(None), CapturePref::Capture);
    assert_eq!(CapturePref::from_env(Some("capture")), CapturePref::Capture);
    assert_eq!(
        CapturePref::from_env(Some("nonsense")),
        CapturePref::Capture
    );
    assert_eq!(
        CapturePref::from_env(Some(" Wallpaper ")),
        CapturePref::Wallpaper
    );
}

#[test]
fn fallback_uses_the_capture_only_when_wanted_and_working() {
    // Working capture, wanted: the capture.
    assert_eq!(basis(CapturePref::Capture, true), Basis::Capture);
    // Not yet, refused or failing: the wallpaper.
    assert_eq!(basis(CapturePref::Capture, false), Basis::Wallpaper);
    // The user asked for the wallpaper: never the capture.
    assert_eq!(basis(CapturePref::Wallpaper, true), Basis::Wallpaper);
}

#[test]
fn portal_replies_map_to_a_file_or_an_error() {
    assert_eq!(
        reply_path(0, Some("file:///run/user/1000/shot%20one.png")),
        Ok(PathBuf::from("/run/user/1000/shot one.png"))
    );
    // The user refused: no retry this session.
    assert_eq!(reply_path(1, None), Err(CaptureError::Refused));
    // Other codes, a success without a picture, or a non-file uri: retry later.
    assert!(matches!(reply_path(2, None), Err(CaptureError::Failed(_))));
    assert!(matches!(reply_path(0, None), Err(CaptureError::Failed(_))));
    assert!(matches!(
        reply_path(0, Some("https://example.org/x.png")),
        Err(CaptureError::Failed(_))
    ));
}

#[test]
fn request_path_follows_the_portal_rule() {
    // The unique name ":1.2110" becomes "1_2110" in the path.
    assert_eq!(
        request_path(":1.2110", "tamatisi3"),
        "/org/freedesktop/portal/desktop/request/1_2110/tamatisi3"
    );
}

#[test]
fn capture_canvas_is_the_whole_desktop_and_the_window_maps_into_it() {
    let left = rect(0.0, 0.0, 1920.0, 1080.0);
    let right = rect(1920.0, 0.0, 1280.0, 1024.0);
    let desk = desktop_rect(&[left, right]).unwrap();
    assert_eq!(desk, rect(0.0, 0.0, 3200.0, 1080.0));
    assert_eq!(desktop_rect(&[]), None);

    // The window sits 80 px into the second monitor at 1.5 scale: its texel
    // hole starts at (2000 - 1920) * 1.5 / 4 = 30 texels in x.
    let hole = rect(2000.0, 30.0, 483.0, 640.0);
    let canvas = rect(1920.0, 0.0, 1920.0, 1080.0);
    let texels = hole_in_texels(hole, canvas, 1.5);
    assert!((texels.min.x - 30.0).abs() < 1e-4);
    assert!((texels.min.y - 11.25).abs() < 1e-4);
    assert!((texels.width() - 483.0 * 1.5 / DOWNSCALE).abs() < 1e-4);
}

#[test]
fn moves_accumulate_into_one_hole() {
    let a = rect(10.0, 10.0, 100.0, 100.0);
    let b = rect(300.0, 10.0, 100.0, 100.0);
    assert_eq!(union_rect(None, a), a);
    assert_eq!(union_rect(Some(a), b), a.union(b));
}

#[test]
fn splice_keeps_old_pixels_only_inside_the_holes() {
    let old = RgbaImage::from_pixel(8, 8, Rgba([255, 0, 0, 255]));
    let fresh = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 255, 255]));
    let out = splice(&old, &fresh, &[rect(2.0, 2.0, 2.0, 2.0)]);
    assert_eq!(out.get_pixel(2, 2), &Rgba([255, 0, 0, 255]), "inside");
    assert_eq!(out.get_pixel(0, 0), &Rgba([0, 0, 255, 255]), "outside");
    // The one-texel margin keeps the hole's edge from showing the window.
    assert_eq!(out.get_pixel(1, 1), &Rgba([255, 0, 0, 255]), "margin");
    assert_eq!(out.get_pixel(6, 6), &Rgba([0, 0, 255, 255]), "far away");
    assert_eq!(splice(&old, &fresh, &[]), fresh, "no hole: all fresh");
}

#[test]
fn first_capture_is_immediate_and_nothing_runs_when_disabled() {
    let t0 = Instant::now();
    let timing = Timing {
        enabled: true,
        ..Timing::default()
    };
    assert_eq!(timing.due(t0), Due::Now);
    let off = Timing::default();
    assert_eq!(off.due(t0), Due::Never, "capture not wanted");
}

#[test]
fn a_capture_in_flight_blocks_the_next() {
    let t0 = Instant::now();
    let timing = Timing {
        enabled: true,
        asked: Some(t0),
        captured: Some(t0),
        painted: Some(t0),
        ..Timing::default()
    };
    assert_eq!(timing.due(t0 + secs(6)), Due::Never);
}

#[test]
fn a_moving_window_waits_until_it_settles() {
    let t0 = Instant::now();
    let mut timing = Timing {
        enabled: true,
        captured: Some(t0),
        painted: Some(t0 + secs(1)),
        ..Timing::default()
    };
    // Moved one second in; drag keeps it moving, so the debounce restarts.
    timing.moved = Some(t0 + secs(1));
    assert_eq!(timing.due(t0 + secs(1)), Due::At(t0 + secs(1) + SETTLE));
    timing.moved = Some(t0 + secs(1) + Duration::from_millis(300));
    assert_eq!(
        timing.due(t0 + secs(1) + SETTLE),
        Due::At(t0 + secs(1) + Duration::from_millis(800)),
        "still moving at the old settle time"
    );
    assert_eq!(
        timing.due(t0 + secs(1) + Duration::from_millis(800)),
        Due::Now,
        "settled 500 ms after the last move"
    );
}

#[test]
fn refresh_runs_every_five_seconds_while_visible() {
    let t0 = Instant::now();
    let timing = Timing {
        enabled: true,
        captured: Some(t0),
        painted: Some(t0 + secs(4)),
        ..Timing::default()
    };
    assert_eq!(timing.due(t0 + secs(4)), Due::At(t0 + secs(5)));
    assert_eq!(timing.due(t0 + secs(5)), Due::Now);
}

#[test]
fn a_hidden_window_is_not_captured_again() {
    let t0 = Instant::now();
    let timing = Timing {
        enabled: true,
        captured: Some(t0),
        painted: Some(t0),
        ..Timing::default()
    };
    // Not painted for more than ALIVE_TTL: the window is hidden.
    assert_eq!(timing.due(t0 + secs(10)), Due::Never);
    assert!(!timing.visible(t0 + secs(10)));
    assert!(timing.visible(t0 + Duration::from_secs(2)));
}

#[test]
fn a_failure_waits_before_the_next_try() {
    let t0 = Instant::now();
    let timing = Timing {
        enabled: true,
        captured: Some(t0),
        painted: Some(t0 + secs(59)),
        retry_at: Some(t0 + secs(60)),
        ..Timing::default()
    };
    assert_eq!(timing.due(t0 + secs(59)), Due::At(t0 + secs(60)));
    assert_eq!(timing.due(t0 + secs(60)), Due::Now);
}

#[test]
fn a_stuck_capture_is_given_up_after_the_timeout() {
    let t0 = Instant::now();
    let mut timing = Timing {
        enabled: true,
        asked: Some(t0),
        captured: Some(t0),
        ..Timing::default()
    };
    assert!(!timing.expire(t0 + secs(14)));
    assert!(timing.expire(t0 + CAPTURE_TIMEOUT));
    assert_eq!(timing.asked, None);
    assert_eq!(timing.retry_at, Some(t0 + CAPTURE_TIMEOUT + RETRY_AFTER));
}

static WORK_GATE: AtomicBool = AtomicBool::new(false);

#[test]
fn a_bounded_wait_returns_the_work_result() {
    let result = run_bounded(&WORK_GATE, Duration::from_secs(1), || Ok(42u32));
    assert_eq!(result, Ok(42));
    assert!(!WORK_GATE.load(Ordering::Acquire), "the gate is released");
}

static SLOW_GATE: AtomicBool = AtomicBool::new(false);

#[test]
fn a_slow_reply_is_cut_off_at_the_timeout() {
    let started = Instant::now();
    let result = run_bounded(&SLOW_GATE, Duration::from_millis(10), || {
        std::thread::sleep(Duration::from_millis(200));
        Ok(1u32)
    });
    assert_eq!(result, Err(CaptureError::TimedOut));
    assert!(
        started.elapsed() < Duration::from_millis(150),
        "the wait is bounded, not the full reply time"
    );
}

static HANG_GATE: AtomicBool = AtomicBool::new(false);

#[test]
fn a_hung_call_times_out_and_keeps_a_second_call_from_starting() {
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let result = run_bounded(&HANG_GATE, Duration::from_millis(20), move || {
        let _ = started_tx.send(());
        let _ = release_rx.recv();
        Ok(7u32)
    });
    assert_eq!(result, Err(CaptureError::TimedOut));
    started_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("the work thread started before the timeout");

    // The work is still blocked: a second call fails at once instead of adding
    // another thread per retry.
    let second = run_bounded(&HANG_GATE, Duration::from_secs(1), || Ok(8u32));
    assert_eq!(second, Err(CaptureError::TimedOut));

    release_tx.send(()).expect("release the hung work");
    for _ in 0..200 {
        if !HANG_GATE.load(Ordering::Acquire) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        !HANG_GATE.load(Ordering::Acquire),
        "the helper clears the gate when the portal finally answers"
    );
    assert_eq!(
        run_bounded(&HANG_GATE, Duration::from_secs(1), || Ok(9u32)),
        Ok(9),
        "a later call may start once the first one finished"
    );
}

#[test]
fn capture_timeouts_are_bounded() {
    assert!(may_retry_after_timeout(1));
    assert!(may_retry_after_timeout(MAX_CAPTURE_TIMEOUTS - 1));
    assert!(!may_retry_after_timeout(MAX_CAPTURE_TIMEOUTS));
    assert!(!may_retry_after_timeout(MAX_CAPTURE_TIMEOUTS + 1));
}

#[test]
fn a_refused_capture_is_disabled_for_the_session() {
    let t0 = Instant::now();
    let mut timing = Timing {
        enabled: true,
        captured: Some(t0),
        painted: Some(t0 + secs(100)),
        ..Timing::default()
    };
    // What the worker does on a refusal.
    timing.enabled = false;
    assert_eq!(timing.due(t0 + secs(100)), Due::Never);
    assert!(!timing.expire(t0 + secs(200)));
}

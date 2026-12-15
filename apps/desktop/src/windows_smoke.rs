use openplayer_playback::{Player, Presentation, Status};
use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, GW_CHILD, GetWindow, MSG, PM_REMOVE,
            PeekMessageW, TranslateMessage, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        },
    },
    core::w,
};

struct TestWindow(HWND);

impl Drop for TestWindow {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

#[test]
#[ignore = "requires a Windows desktop, D3D11, libmpv, and a local video fixture"]
fn d3d11_video_embeds_in_win32_window() {
    let library = PathBuf::from(std::env::var_os("OPENPLAYER_MPV_DLL").expect("libmpv DLL path"));
    let clip = PathBuf::from(std::env::var_os("OPENPLAYER_TEST_MEDIA").expect("test video path"));
    let window = TestWindow(
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("OpenPlayer D3D11 smoke test"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                0,
                0,
                640,
                360,
                None,
                None,
                None,
                None,
            )
        }
        .expect("create a Win32 playback parent"),
    );
    let parent = window.0.0 as isize;
    let hardware = openplayer_hardware::windows::scan();
    assert!(!hardware.cpu.is_empty() && hardware.logical_cores > 0);
    let display = openplayer_hardware::windows::scan_displays(parent)
        .active
        .expect("find the monitor containing the Win32 window");
    assert!(display.width > 0 && display.height > 0);
    let playback = thread::spawn(move || {
        let mut player = Player::new(&library, parent).expect("initialize the D3D11 player");
        let mut target = Presentation {
            decoder: openplayer_playback::Decoder::Auto,
            scaler: "bicubic",
            hdr_output: false,
            peak_nits: None,
        };
        player
            .configure(target)
            .expect("apply the automatic decoder");
        let mut switched_at = None;
        // Use a video-only fixture so the smoke test is independent of the audio device.
        player.open(&clip).expect("open the test video");
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let playback = player.snapshot();
            if playback.status == Status::Ready && playback.has_video && playback.position > 0.25 {
                if switched_at.is_none() {
                    eprintln!(
                        "Automatic playback · decoder {:?}, known {}",
                        playback.decoder, playback.decoder_known
                    );
                    target.decoder = openplayer_playback::Decoder::Sw;
                    player
                        .configure(target)
                        .expect("switch to software while playing");
                    switched_at = Some(playback.position);
                }
                if playback.position > switched_at.unwrap() + 0.1
                    && playback.decoder_known
                    && playback.decoder.is_none()
                {
                    let child = unsafe { GetWindow(HWND(parent as *mut _), GW_CHILD) }
                        .expect("libmpv should create a child window");
                    assert!(!child.0.is_null());
                    let png = std::env::temp_dir()
                        .join(format!("OpenPlayer-é-{}.png", std::process::id()));
                    player.screenshot(&png).expect("capture a video frame");
                    let image = std::fs::read(&png).expect("read the screenshot");
                    std::fs::remove_file(png).unwrap();
                    assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"));
                    player.stop().unwrap();
                    return;
                }
            }
            assert_ne!(playback.status, Status::Error, "{playback:?}");
            assert!(Instant::now() < deadline, "{playback:?}");
            thread::sleep(Duration::from_millis(10));
        }
    });

    // Like the Tauri UI thread, the owner must service Win32 window messages
    // while other threads make synchronous libmpv calls.
    let deadline = Instant::now() + Duration::from_secs(20);
    while !playback.is_finished() {
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            let _ = unsafe { TranslateMessage(&message) };
            unsafe { DispatchMessageW(&message) };
        }
        assert!(Instant::now() < deadline, "D3D11 playback did not finish");
        thread::sleep(Duration::from_millis(10));
    }
    playback.join().expect("D3D11 playback smoke test");
}

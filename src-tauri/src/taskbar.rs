use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "windows")]
use std::sync::atomic::{AtomicIsize, AtomicU32};

use tauri::AppHandle;

pub const ICON_SIZE: usize = 32;

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const BTN_PREV: u32 = 1001;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const BTN_PLAY_PAUSE: u32 = 1002;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const BTN_NEXT: u32 = 1003;

#[derive(Default)]
pub struct TaskbarHandle {
    playing: AtomicBool,
    #[cfg(target_os = "windows")]
    hwnd_raw: AtomicIsize,
    #[cfg(target_os = "windows")]
    update_state_msg: AtomicU32,
}

impl TaskbarHandle {
    pub fn new() -> Self {
        Self {
            playing: AtomicBool::new(false),
            #[cfg(target_os = "windows")]
            hwnd_raw: AtomicIsize::new(0),
            #[cfg(target_os = "windows")]
            update_state_msg: AtomicU32::new(0),
        }
    }

    pub fn attach(&self, app: AppHandle, window: &tauri::WebviewWindow) {
        #[cfg(target_os = "windows")]
        imp::attach(self, app, window);

        #[cfg(not(target_os = "windows"))]
        {
            let _ = (app, window);
        }
    }

    pub fn set_playing(&self, playing: bool) {
        if self.playing.swap(playing, Ordering::Relaxed) == playing {
            return;
        }
        #[cfg(target_os = "windows")]
        imp::post_playing_state(self, playing);
    }
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn encode_tooltip(text: &str) -> [u16; 260] {
    let mut buf = [0u16; 260];
    for (dst, unit) in buf[..259].iter_mut().zip(text.encode_utf16()) {
        *dst = unit;
    }
    buf
}

fn new_rgba_canvas() -> Vec<u8> {
    vec![0u8; ICON_SIZE * ICON_SIZE * 4]
}

fn set_pixel_alpha(buf: &mut [u8], x: usize, y: usize, alpha: u8) {
    if x >= ICON_SIZE || y >= ICON_SIZE {
        return;
    }
    let idx = (y * ICON_SIZE + x) * 4;
    if alpha > buf[idx + 3] {
        buf[idx] = 255;
        buf[idx + 1] = 255;
        buf[idx + 2] = 255;
        buf[idx + 3] = alpha;
    }
}

fn fill_rect(buf: &mut [u8], x0: usize, y0: usize, x1: usize, y1: usize) {
    for y in y0..y1.min(ICON_SIZE) {
        for x in x0..x1.min(ICON_SIZE) {
            set_pixel_alpha(buf, x, y, 255);
        }
    }
}

fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

fn point_in_triangle(px: f32, py: f32, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> bool {
    let e0 = edge_fn(p0.0, p0.1, p1.0, p1.1, px, py);
    let e1 = edge_fn(p1.0, p1.1, p2.0, p2.1, px, py);
    let e2 = edge_fn(p2.0, p2.1, p0.0, p0.1, px, py);
    (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0)
}

fn fill_triangle(buf: &mut [u8], p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) {
    const SAMPLES: usize = 4;
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let mut hits = 0u32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let px = x as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
                    if point_in_triangle(px, py, p0, p1, p2) {
                        hits += 1;
                    }
                }
            }
            if hits > 0 {
                let alpha = ((hits * 255) / (SAMPLES * SAMPLES) as u32) as u8;
                set_pixel_alpha(buf, x, y, alpha);
            }
        }
    }
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn render_prev_icon() -> Vec<u8> {
    let mut buf = new_rgba_canvas();
    fill_rect(&mut buf, 6, 7, 10, 25);
    fill_triangle(&mut buf, (25.0, 7.0), (11.0, 16.0), (25.0, 25.0));
    buf
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn render_play_icon() -> Vec<u8> {
    let mut buf = new_rgba_canvas();
    fill_triangle(&mut buf, (9.0, 6.0), (25.0, 16.0), (9.0, 26.0));
    buf
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn render_pause_icon() -> Vec<u8> {
    let mut buf = new_rgba_canvas();
    fill_rect(&mut buf, 8, 7, 13, 25);
    fill_rect(&mut buf, 19, 7, 24, 25);
    buf
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn render_next_icon() -> Vec<u8> {
    let mut buf = new_rgba_canvas();
    fill_triangle(&mut buf, (7.0, 7.0), (21.0, 16.0), (7.0, 25.0));
    fill_rect(&mut buf, 22, 7, 26, 25);
    buf
}

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;

    use tauri::AppHandle;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        DefSubclassProc, ITaskbarList3, RemoveWindowSubclass, SetWindowSubclass, TaskbarList,
        THBF_ENABLED, THBN_CLICKED, THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconIndirect, DestroyIcon, PostMessageW, RegisterWindowMessageW, HICON, ICONINFO,
        WM_COMMAND, WM_NCDESTROY,
    };

    use super::{
        encode_tooltip, render_next_icon, render_pause_icon, render_play_icon, render_prev_icon,
        TaskbarHandle, BTN_NEXT, BTN_PLAY_PAUSE, BTN_PREV, ICON_SIZE,
    };
    use crate::MediaAction;

    const SUBCLASS_ID: usize = 0x4B4D_5442;

    struct SubclassState {
        app: AppHandle,
        taskbar_created_msg: u32,
        update_state_msg: u32,
        taskbar: Option<ITaskbarList3>,
        buttons_added: bool,
        playing: bool,
        icon_prev: HICON,
        icon_play: HICON,
        icon_pause: HICON,
        icon_next: HICON,
    }

    impl Drop for SubclassState {
        fn drop(&mut self) {
            for icon in [self.icon_prev, self.icon_play, self.icon_pause, self.icon_next] {
                if !icon.is_invalid() {
                    // SAFETY: each icon handle was created by CreateIconIndirect and owned here.
                    unsafe {
                        let _ = DestroyIcon(icon);
                    }
                }
            }
        }
    }

    fn create_hicon_from_rgba(
        rgba: &[u8],
        width: i32,
        height: i32,
    ) -> windows::core::Result<HICON> {
        let mut bgra = rgba.to_vec();
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
        }

        let mask_row_bytes = ((width + 15) / 16) * 2;
        let mask_bits = vec![0u8; (mask_row_bytes * height) as usize];

        // SAFETY: buffers match width/height/bpp; both temporary GDI bitmaps are deleted below.
        unsafe {
            let hbm_color = CreateBitmap(width, height, 1, 32, Some(bgra.as_ptr().cast()));
            let hbm_mask = CreateBitmap(width, height, 1, 1, Some(mask_bits.as_ptr().cast()));
            let info = ICONINFO {
                fIcon: true.into(),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: hbm_mask,
                hbmColor: hbm_color,
            };
            let res = CreateIconIndirect(&info);
            if !hbm_color.is_invalid() {
                let _ = DeleteObject(hbm_color.into());
            }
            if !hbm_mask.is_invalid() {
                let _ = DeleteObject(hbm_mask.into());
            }
            res
        }
    }

    fn build_buttons(state: &SubclassState) -> [THUMBBUTTON; 3] {
        let (play_icon, play_tip) = if state.playing {
            (state.icon_pause, "Pause")
        } else {
            (state.icon_play, "Play")
        };

        let mask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
        [
            THUMBBUTTON {
                dwMask: mask,
                iId: BTN_PREV,
                iBitmap: 0,
                hIcon: state.icon_prev,
                szTip: encode_tooltip("Previous track"),
                dwFlags: THBF_ENABLED,
            },
            THUMBBUTTON {
                dwMask: mask,
                iId: BTN_PLAY_PAUSE,
                iBitmap: 0,
                hIcon: play_icon,
                szTip: encode_tooltip(play_tip),
                dwFlags: THBF_ENABLED,
            },
            THUMBBUTTON {
                dwMask: mask,
                iId: BTN_NEXT,
                iBitmap: 0,
                hIcon: state.icon_next,
                szTip: encode_tooltip("Next track"),
                dwFlags: THBF_ENABLED,
            },
        ]
    }

    fn ensure_or_update_buttons(hwnd: HWND, state: &mut SubclassState) {
        if state.taskbar.is_none() {
            // SAFETY: COM apartment initialized on UI thread; TaskbarList is a standard Shell COM class.
            let created: windows::core::Result<ITaskbarList3> = unsafe {
                let tb: ITaskbarList3 =
                    CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
                tb.HrInit()?;
                Ok(tb)
            };
            match created {
                Ok(tb) => state.taskbar = Some(tb),
                Err(e) => {
                    tracing::debug!(error = %e, "ITaskbarList3 initialization deferred");
                    return;
                }
            }
        }

        let Some(tb) = state.taskbar.as_ref() else {
            return;
        };
        let buttons = build_buttons(state);

        // SAFETY: hwnd is a valid window owned by this UI thread and buttons is a valid 3-item slice.
        let res = unsafe {
            if !state.buttons_added {
                let add_res = tb.ThumbBarAddButtons(hwnd, &buttons);
                if add_res.is_ok() {
                    state.buttons_added = true;
                }
                add_res
            } else {
                tb.ThumbBarUpdateButtons(hwnd, &buttons)
            }
        };

        if let Err(e) = res {
            tracing::debug!(error = %e, "failed to update taskbar thumbnail buttons");
        }
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _uid: usize,
        ref_data: usize,
    ) -> LRESULT {
        if ref_data != 0 {
            if msg == WM_NCDESTROY {
                // SAFETY: ref_data points to the Box<SubclassState> leaked on attach; freed once here.
                unsafe {
                    let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
                    drop(Box::from_raw(ref_data as *mut SubclassState));
                    return DefSubclassProc(hwnd, msg, wparam, lparam);
                }
            }

            // SAFETY: subclass_proc runs exclusively on the window's UI thread before WM_NCDESTROY.
            let state = unsafe { &mut *(ref_data as *mut SubclassState) };

            if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
                state.buttons_added = false;
                ensure_or_update_buttons(hwnd, state);
            } else if state.update_state_msg != 0 && msg == state.update_state_msg {
                state.playing = wparam.0 != 0;
                ensure_or_update_buttons(hwnd, state);
            } else if msg == WM_COMMAND {
                let hiword = ((wparam.0 >> 16) & 0xffff) as u32;
                let loword = (wparam.0 & 0xffff) as u32;
                if hiword == THBN_CLICKED {
                    match loword {
                        BTN_PREV => crate::dispatch_media_action(&state.app, MediaAction::Previous),
                        BTN_PLAY_PAUSE => {
                            crate::dispatch_media_action(&state.app, MediaAction::PlayPause);
                        }
                        BTN_NEXT => crate::dispatch_media_action(&state.app, MediaAction::Next),
                        _ => {}
                    }
                }
            }
        }

        // SAFETY: forwards all messages to the next window procedure in the subclass chain.
        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    pub fn attach(handle: &TaskbarHandle, app: AppHandle, window: &tauri::WebviewWindow) {
        let Ok(raw_hwnd) = window.hwnd() else {
            tracing::warn!("failed to obtain HWND for taskbar thumbnail toolbar");
            return;
        };
        let hwnd_raw = raw_hwnd.0 as isize;
        let hwnd = HWND(hwnd_raw as *mut c_void);

        // SAFETY: static wide string literals registered via Win32 RegisterWindowMessageW.
        let (taskbar_created_msg, update_state_msg) = unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            (
                RegisterWindowMessageW(w!("TaskbarButtonCreated")),
                RegisterWindowMessageW(w!("KMusicTaskbarPlaybackState")),
            )
        };

        let size = ICON_SIZE as i32;
        let Ok(icon_prev) = create_hicon_from_rgba(&render_prev_icon(), size, size) else {
            tracing::warn!("failed to create previous taskbar icon");
            return;
        };
        let Ok(icon_play) = create_hicon_from_rgba(&render_play_icon(), size, size) else {
            // SAFETY: icon_prev was created above and must be freed on early return.
            unsafe {
                let _ = DestroyIcon(icon_prev);
            }
            tracing::warn!("failed to create play taskbar icon");
            return;
        };
        let Ok(icon_pause) = create_hicon_from_rgba(&render_pause_icon(), size, size) else {
            // SAFETY: free already-created icons on early return.
            unsafe {
                let _ = DestroyIcon(icon_prev);
                let _ = DestroyIcon(icon_play);
            }
            tracing::warn!("failed to create pause taskbar icon");
            return;
        };
        let Ok(icon_next) = create_hicon_from_rgba(&render_next_icon(), size, size) else {
            // SAFETY: free already-created icons on early return.
            unsafe {
                let _ = DestroyIcon(icon_prev);
                let _ = DestroyIcon(icon_play);
                let _ = DestroyIcon(icon_pause);
            }
            tracing::warn!("failed to create next taskbar icon");
            return;
        };

        let mut boxed = Box::new(SubclassState {
            app,
            taskbar_created_msg,
            update_state_msg,
            taskbar: None,
            buttons_added: false,
            playing: handle.playing.load(Ordering::Relaxed),
            icon_prev,
            icon_play,
            icon_pause,
            icon_next,
        });

        ensure_or_update_buttons(hwnd, &mut boxed);

        let raw_ptr = Box::into_raw(boxed);
        // SAFETY: hwnd is valid on the UI thread; raw_ptr is reclaimed on WM_NCDESTROY or failure below.
        let installed =
            unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, raw_ptr as usize) };
        if !installed.as_bool() {
            // SAFETY: SetWindowSubclass failed so subclass_proc will never receive raw_ptr.
            unsafe {
                drop(Box::from_raw(raw_ptr));
            }
            tracing::warn!("failed to install taskbar thumbnail subclass");
            return;
        }

        handle.update_state_msg.store(update_state_msg, Ordering::Relaxed);
        handle.hwnd_raw.store(hwnd_raw, Ordering::Relaxed);
    }

    pub fn post_playing_state(handle: &TaskbarHandle, playing: bool) {
        let hwnd_raw = handle.hwnd_raw.load(Ordering::Relaxed);
        let msg = handle.update_state_msg.load(Ordering::Relaxed);
        if hwnd_raw == 0 || msg == 0 {
            return;
        }
        let hwnd = HWND(hwnd_raw as *mut c_void);
        // SAFETY: hwnd was registered before storing and custom message carries only a bool flag.
        unsafe {
            let _ = PostMessageW(Some(hwnd), msg, WPARAM(usize::from(playing)), LPARAM(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_tooltip_truncates_and_null_terminates() {
        let short = encode_tooltip("Play");
        assert_eq!(short.len(), 260);
        assert_eq!(&short[..4], &[b'P' as u16, b'l' as u16, b'a' as u16, b'y' as u16]);
        assert_eq!(short[4], 0);

        let long_text = "x".repeat(400);
        let truncated = encode_tooltip(&long_text);
        assert_eq!(truncated.len(), 260);
        assert!(truncated[..259].iter().all(|&c| c == b'x' as u16));
        assert_eq!(truncated[259], 0);
    }

    #[test]
    fn procedural_icons_have_expected_size_and_visible_pixels() {
        let prev = render_prev_icon();
        let play = render_play_icon();
        let pause = render_pause_icon();
        let next = render_next_icon();

        let expected_len = ICON_SIZE * ICON_SIZE * 4;
        for icon in [&prev, &play, &pause, &next] {
            assert_eq!(icon.len(), expected_len);
            let opaque_count = icon.chunks_exact(4).filter(|px| px[3] > 0).count();
            assert!(opaque_count > 20, "expected visible icon pixels");
        }
        assert_ne!(play, pause);
        assert_ne!(prev, next);
    }
}

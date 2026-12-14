//! On-demand full-screen capture. Only ever called from a thread the caller spawns after
//! the user explicitly attaches a screenshot to a chat message — never on a timer, never
//! in the background, and nothing here runs until that happens.

use windows::Win32::{
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    },
    UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN},
};

/// Captures the primary display, downsizes it to `max_width` (keeps the upload small and
/// cheap) and returns PNG bytes.
pub fn capture_png(max_width: u32) -> Result<Vec<u8>, String> {
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    if w <= 0 || h <= 0 {
        return Err("Could not read the screen size.".into());
    }

    let raw = unsafe { capture_bgra(w, h) }?;

    let mut rgb = Vec::with_capacity(raw.len() / 4 * 3);
    for px in raw.chunks_exact(4) {
        rgb.push(px[2]);
        rgb.push(px[1]);
        rgb.push(px[0]);
    }
    let img = image::RgbImage::from_raw(w as u32, h as u32, rgb).ok_or("Unexpected pixel buffer size.")?;

    let scale = (max_width as f32 / w as f32).min(1.0);
    let out_img = if scale < 0.999 {
        image::imageops::resize(
            &img,
            ((w as f32) * scale).round().max(1.0) as u32,
            ((h as f32) * scale).round().max(1.0) as u32,
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };

    let mut out = Vec::new();
    out_img
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|e| format!("Couldn't encode the screenshot: {e}"))?;
    Ok(out)
}

/// Raw top-down BGRA pixels for the primary display, `w * h * 4` bytes.
unsafe fn capture_bgra(w: i32, h: i32) -> Result<Vec<u8>, String> {
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("Could not access the screen.".into());
        }
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        let old = SelectObject(mem_dc, bmp.into());

        let blit_ok = BitBlt(mem_dc, 0, 0, w, h, Some(screen_dc), 0, 0, SRCCOPY).is_ok();

        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        let mut result = Err("Screen capture failed.".to_string());
        if blit_ok {
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // negative = top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0 as u32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let rows = GetDIBits(mem_dc, bmp, 0, h as u32, Some(buf.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS);
            result = if rows > 0 { Ok(buf) } else { Err("Could not read the captured pixels.".into()) };
        }

        SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);

        result
    }
}

//! Screen capture.
//! Captures the primary monitor and encodes frames as JPEG bytes for streaming.

use std::io::Cursor;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone, Debug)]
pub struct ScreenCapture {
    inner: Arc<RwLock<CaptureInner>>,
    last_frame: Arc<RwLock<Option<Vec<u8>>>>,
}

#[derive(Debug)]
struct CaptureInner {
    width: u32,
    height: u32,
    seq: u64,
}

impl ScreenCapture {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        #[cfg(windows)]
        {
            let (w, h) = primary_monitor_size();
            Ok(Self {
                inner: Arc::new(RwLock::new(CaptureInner {
                    width: w,
                    height: h,
                    seq: 0,
                })),
                last_frame: Arc::new(RwLock::new(None)),
            })
        }
        #[cfg(not(windows))]
        {
            Ok(Self {
                inner: Arc::new(RwLock::new(CaptureInner {
                    width: 1920,
                    height: 1080,
                    seq: 0,
                })),
                last_frame: Arc::new(RwLock::new(None)),
            })
        }
    }

    pub fn width(&self) -> u32 {
        self.inner
            .try_read()
            .map(|r| r.width)
            .unwrap_or(1920)
    }

    pub fn height(&self) -> u32 {
        self.inner
            .try_read()
            .map(|r| r.height)
            .unwrap_or(1080)
    }

    /// Capture one frame, return (bytes, width, height, seq).
    pub fn capture_frame(&self) -> Result<(Vec<u8>, u32, u32, u64), Box<dyn std::error::Error>> {
        let mut inner = self.inner.try_write()?;
        let (w, h) = (inner.width, inner.height);
        inner.seq += 1;
        let seq = inner.seq;

        let rgba = capture_primary_monitor_rgba(w, h)?;
        let mut buf = Vec::new();
        let img = image::RgbaImage::from_raw(w, h, rgba).ok_or("failed to build image")?;
        img.write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Jpeg)?;

        let _ = self
            .last_frame
            .try_write()
            .map(|mut f| *f = Some(buf.clone()));

        Ok((buf, w, h, seq))
    }

    pub fn last_frame(&self) -> Option<Vec<u8>> {
        self.last_frame
            .try_read()
            .ok()
            .and_then(|f| f.clone())
    }
}

#[cfg(windows)]
fn primary_monitor_size() -> (u32, u32) {
    unsafe {
        let hdc = windows::Win32::Graphics::Gdi::GetDC(
            windows::Win32::Foundation::HWND::default(),
        );
        let w = windows::Win32::Graphics::Gdi::GetDeviceCaps(
            hdc,
            windows::Win32::Graphics::Gdi::HORZRES,
        );
        let h = windows::Win32::Graphics::Gdi::GetDeviceCaps(
            hdc,
            windows::Win32::Graphics::Gdi::VERTRES,
        );
        windows::Win32::Graphics::Gdi::ReleaseDC(
            windows::Win32::Foundation::HWND::default(),
            hdc,
        );
        (w as u32, h as u32)
    }
}

#[cfg(windows)]
fn capture_primary_monitor_rgba(w: u32, h: u32) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    unsafe {
        use windows::Win32::Foundation::*;
        use windows::Win32::Graphics::Gdi::*;

        let hdc_screen = GetDC(HWND::default());
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        let hbm = CreateCompatibleBitmap(hdc_screen, w as i32, h as i32);
        let old: HGDIOBJ = SelectObject(hdc_mem, hbm);

        let bitblt_ok = BitBlt(
            hdc_mem,
            0,
            0,
            w as i32,
            h as i32,
            hdc_screen,
            0,
            0,
            SRCCOPY,
        );
        if bitblt_ok.is_err() {
            return Err("BitBlt failed".into());
        }

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w as i32;
        bmi.bmiHeader.biHeight = -(h as i32); // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0 as u32;

        let mut buf = vec![0u8; (w * h * 4) as usize];
        let dibits_ok = GetDIBits(
            hdc_mem,
            hbm,
            0,
            h as u32,
            Some(buf.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        if dibits_ok == 0 {
            return Err("GetDIBits failed".into());
        }

        SelectObject(hdc_mem, old);
        DeleteObject(hbm);
        DeleteDC(hdc_mem);
        ReleaseDC(HWND::default(), hdc_screen);

        Ok(buf)
    }
}

#[cfg(not(windows))]
fn capture_primary_monitor_rgba(_w: u32, _h: u32) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Err("screen capture only supported on Windows".into())
}

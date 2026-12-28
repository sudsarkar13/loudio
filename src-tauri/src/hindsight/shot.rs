//! A picture of Loudio's own window, by the web view that draws it. It needs no
//! permission to record the screen, as nothing but Loudio's page can be in it.

use std::time::Duration;

use anyhow::{Context, Result};
use tauri::{webview::PlatformWebview, WebviewWindow};
use tokio::sync::oneshot;

/// A web view that is not drawn may never answer.
const LONGEST: Duration = Duration::from_secs(5);

type Tell = oneshot::Sender<Result<Vec<u8>>>;

/// As a PNG, in the size of the screen's own points or finer.
pub async fn take(window: &WebviewWindow) -> Result<Vec<u8>> {
    let (tell, told) = oneshot::channel();
    window.with_webview(move |page| shoot(&page, tell))?;
    tokio::time::timeout(LONGEST, told).await.context("Loudio's window gave no picture")?.context("Loudio's window gave no picture")?
}

/// The picture on the clipboard, as a PNG. WebKitGTK does not tell the page of
/// one that is pasted; the other systems' web views do.
#[cfg(target_os = "linux")]
pub async fn pasted(app: &tauri::AppHandle) -> Result<Option<Vec<u8>>> {
    let (tell, told) = oneshot::channel();
    app.run_on_main_thread(move || {
        gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).request_image(move |_, picture| {
            let _ = tell.send(picture.map(|picture| picture.save_to_bufferv("png", &[])).transpose());
        });
    })?;
    let png = tokio::time::timeout(LONGEST, told).await.context("The clipboard gave no picture")?;
    Ok(png.context("The clipboard gave no picture")??)
}

#[cfg(not(target_os = "linux"))]
pub async fn pasted(_app: &tauri::AppHandle) -> Result<Option<Vec<u8>>> {
    Ok(None)
}

#[cfg(target_os = "macos")]
fn shoot(page: &PlatformWebview, tell: Tell) {
    use objc2::{class, msg_send, runtime::AnyObject};

    let tell = std::cell::Cell::new(Some(tell));
    let done = block2::RcBlock::new(move |picture: *mut AnyObject, _error: *mut AnyObject| {
        let Some(tell) = tell.take() else { return };
        // SAFETY: WebKit hands over an NSImage or nil on the main thread, and it
        // lives for the length of this call.
        let _ = tell.send(unsafe { png(picture) }.context("The picture of the window could not be read"));
    });
    // SAFETY: `inner` is this window's WKWebView, on the main thread. Without a
    // configuration, it takes the part that is seen.
    unsafe {
        let view: *mut AnyObject = page.inner().cast();
        let nothing: *mut AnyObject = std::ptr::null_mut();
        let _: () = msg_send![view, takeSnapshotWithConfiguration: nothing, completionHandler: &*done];
    }

    unsafe fn png(picture: *mut AnyObject) -> Option<Vec<u8>> {
        /// `NSBitmapImageFileTypePNG`.
        const PNG: usize = 4;
        if picture.is_null() {
            return None;
        }
        let tiff: *mut AnyObject = msg_send![picture, TIFFRepresentation];
        let drawn: *mut AnyObject = msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff];
        if drawn.is_null() {
            return None;
        }
        let options: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
        let data: *mut AnyObject = msg_send![drawn, representationUsingType: PNG, properties: options];
        if data.is_null() {
            return None;
        }
        let bytes: *const std::ffi::c_void = msg_send![data, bytes];
        let length: usize = msg_send![data, length];
        (!bytes.is_null() && length > 0).then(|| std::slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec())
    }
}

#[cfg(target_os = "linux")]
fn shoot(page: &PlatformWebview, tell: Tell) {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};

    page.inner().snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, None::<&gtk::gio::Cancellable>, move |drawn| {
        let png = drawn.context("The window gave no picture").and_then(|surface| {
            let surface = gtk::cairo::ImageSurface::try_from(surface).ok().context("The picture of the window could not be read")?;
            let picture = gtk::gdk::pixbuf_get_from_surface(&surface, 0, 0, surface.width(), surface.height()).context("The picture of the window could not be read")?;
            Ok(picture.save_to_bufferv("png", &[])?)
        });
        let _ = tell.send(png);
    });
}

#[cfg(windows)]
fn shoot(page: &PlatformWebview, tell: Tell) {
    use webview2_com::{CapturePreviewCompletedHandler, Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG};
    use windows::Win32::{
        System::Com::{IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET},
        UI::Shell::SHCreateMemStream,
    };

    fn read(stream: &IStream) -> windows::core::Result<Vec<u8>> {
        // SAFETY: the stream is this function's own, and `bytes` is as long as it says.
        unsafe {
            let mut about = STATSTG::default();
            stream.Stat(&mut about, STATFLAG_NONAME)?;
            stream.Seek(0, STREAM_SEEK_SET, None)?;
            let mut bytes = vec![0u8; about.cbSize as usize];
            let mut length = 0;
            stream.Read(bytes.as_mut_ptr().cast(), bytes.len() as u32, Some(&mut length)).ok()?;
            bytes.truncate(length as usize);
            Ok(bytes)
        }
    }

    // SAFETY: the web view is this window's, on its own thread.
    let asked = unsafe {
        page.controller().CoreWebView2().and_then(|view| {
            let stream = SHCreateMemStream(None).ok_or_else(windows::core::Error::from_win32)?;
            let drawn = stream.clone();
            let done = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                let _ = tell.send(result.and_then(|()| read(&drawn)).context("The picture of the window could not be read"));
                Ok(())
            }));
            view.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &done)
        })
    };
    if let Err(error) = asked {
        // `tell` is dropped with the handler, so the caller hears of it.
        eprintln!("Loudio's window could not be drawn: {error}");
    }
}

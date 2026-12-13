//! Where the browser is in Loudio's window on Linux. The window has one web
//! view in a box; an overlay takes the box's place, with Loudio's page under it
//! and the browser over it, moved by its margins. Main thread only.

use anyhow::{anyhow, Result};
use gtk::{glib::Cast, prelude::*};
use tauri::WebviewWindow;

pub struct Place {
    overlay: gtk::Overlay,
    holder: gtk::Box,
}

impl Place {
    pub fn make(window: &WebviewWindow) -> Result<Self> {
        // On the main thread this runs at once, not later.
        let (tell, told) = std::sync::mpsc::channel();
        window.with_webview(move |page| {
            let _ = tell.send(overlay_over(page.inner().upcast_ref()).map(Found));
        })?;
        let overlay = told
            .recv_timeout(std::time::Duration::from_secs(2))
            .map_err(|_| anyhow!("Loudio's window did not answer"))?
            .ok_or_else(|| anyhow!("Loudio's window has no room for the browser"))?
            .0;
        let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
        holder.set_halign(gtk::Align::Start);
        holder.set_valign(gtk::Align::Start);
        // Shown and hidden by `show` alone.
        holder.set_no_show_all(true);
        overlay.add_overlay(&holder);
        Ok(Self { overlay, holder })
    }

    pub fn holder(&self) -> &gtk::Box {
        &self.holder
    }

    pub fn put(&self, x: f64, y: f64, width: f64, height: f64) {
        self.holder.set_margin_start(x.max(0.0) as i32);
        self.holder.set_margin_top(y.max(0.0) as i32);
        self.holder.set_size_request(width.max(1.0) as i32, height.max(1.0) as i32);
    }

    pub fn show(&self, is_shown: bool) {
        self.holder.set_visible(is_shown);
    }

    pub fn leave(&self) {
        self.overlay.remove(&self.holder);
    }
}

/// Carries a widget out of the closure. Both ends are the main thread.
struct Found(gtk::Overlay);
// SAFETY: made and received on the main thread; only the channel's types ask.
unsafe impl Send for Found {}

/// The overlay the page is in, made the first time.
fn overlay_over(page: &gtk::Widget) -> Option<gtk::Overlay> {
    let parent = page.parent()?;
    if let Some(overlay) = parent.downcast_ref::<gtk::Overlay>() {
        return Some(overlay.clone());
    }
    let parent = parent.downcast::<gtk::Box>().ok()?;
    let window = parent.parent()?.downcast::<gtk::Window>().ok()?;
    let overlay = gtk::Overlay::new();
    parent.remove(page);
    overlay.add(page);
    // In the box's place and not in the box: at each click the window library
    // takes the page's grandparent for the window, and ends the app if it is not.
    window.remove(&parent);
    window.add(&overlay);
    overlay.show();
    page.show();
    Some(overlay)
}

//! macOS: the text field in use, read through the Accessibility access dictation
//! already has.

use std::{ffi::c_void, sync::Mutex};

use core_foundation::{
    base::{CFGetTypeID, CFRelease, CFTypeRef, TCFType},
    string::{CFString, CFStringGetTypeID, CFStringRef},
};

use super::{
    bar,
    learn::{AroundCursor, AFTER_UNITS, BEFORE_UNITS},
};

type AxElement = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateSystemWide() -> AxElement;
    fn AXUIElementCreateApplication(pid: i32) -> AxElement;
    fn AXUIElementSetAttributeValue(element: AxElement, attribute: CFStringRef, value: CFTypeRef) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: AxElement,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
}

/// An accessibility element this module owns a reference to.
pub struct Element(AxElement);

// SAFETY: AXUIElement references may be used from any thread.
unsafe impl Send for Element {}

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: created or copied with a +1 count, released once here.
        unsafe { CFRelease(self.0 as CFTypeRef) };
    }
}

fn copy_attribute(element: AxElement, name: &str) -> Option<CFTypeRef> {
    let attribute = CFString::new(name);
    let mut value: CFTypeRef = std::ptr::null();
    // SAFETY: a valid element and attribute; the result is owned by the caller.
    let status = unsafe {
        AXUIElementCopyAttributeValue(element, attribute.as_concrete_TypeRef(), &mut value)
    };
    (status == 0 && !value.is_null()).then_some(value)
}

fn string_attribute(element: AxElement, name: &str) -> Option<String> {
    let value = copy_attribute(element, name)?;
    // SAFETY: the type is checked before the value is used as a string, and
    // ownership of the copied value passes to the wrapper or is released.
    unsafe {
        if CFGetTypeID(value) == CFStringGetTypeID() {
            Some(CFString::wrap_under_create_rule(value as CFStringRef).to_string())
        } else {
            CFRelease(value);
            None
        }
    }
}

/// Apps already asked to open up their text to accessibility.
static WOKEN: Mutex<Vec<i32>> = Mutex::new(Vec::new());

/// Electron apps (Claude, Slack, Obsidian, VS Code) only describe their text
/// fields to accessibility once something asks, so Loudio could not see the
/// text before the cursor in them: no space after a full stop. This asks the
/// app in front, once; apps that do not know the request ignore it. Called
/// when dictation starts, which gives the app time to build its description.
pub fn wake_front_app() {
    use core_foundation::boolean::CFBoolean;

    let pid = bar::frontmost_app() as i32;
    if pid <= 0 || pid == std::process::id() as i32 {
        return;
    }
    let Ok(mut woken) = WOKEN.lock() else {
        return;
    };
    if woken.contains(&pid) {
        return;
    }
    woken.push(pid);
    // SAFETY: an application element made with a +1 count, given a CFBoolean,
    // and released.
    unsafe {
        let app = AXUIElementCreateApplication(pid);
        if app.is_null() {
            return;
        }
        let attribute = CFString::new("AXManualAccessibility");
        AXUIElementSetAttributeValue(
            app,
            attribute.as_concrete_TypeRef(),
            CFBoolean::true_value().as_CFTypeRef(),
        );
        CFRelease(app);
    }
}

/// The field in use.
pub fn focused() -> Option<Element> {
    // SAFETY: the system-wide element is created with a +1 count and released
    // after use; the focused element is copied with its own +1 count.
    unsafe {
        let system = AXUIElementCreateSystemWide();
        if system.is_null() {
            return None;
        }
        let focused = copy_attribute(system, "AXFocusedUIElement");
        CFRelease(system as CFTypeRef);
        focused.map(|value| Element(value as AxElement))
    }
}

#[repr(C)]
struct CfRange {
    location: isize,
    length: isize,
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXValueGetValue(value: CFTypeRef, the_type: u32, out: *mut c_void) -> bool;
    fn AXValueCreate(the_type: u32, value: *const c_void) -> CFTypeRef;
}

/// `kAXValueCFRangeType`.
const AX_RANGE: u32 = 4;

impl Element {
    /// Whether it is a password field.
    pub fn is_secret(&self) -> bool {
        [string_attribute(self.0, "AXRole"), string_attribute(self.0, "AXSubrole")]
            .iter()
            .flatten()
            .any(|role| role == "AXSecureTextField")
    }

    /// All of its text.
    pub fn text(&self) -> Option<String> {
        string_attribute(self.0, "AXValue")
    }

    pub fn selected_text(&self) -> Option<String> {
        string_attribute(self.0, "AXSelectedText")
    }

    /// Selects `length` UTF-16 units from `location`. Whether the app took it is
    /// for the caller to check.
    pub fn select(&self, location: usize, length: usize) -> bool {
        let range = CfRange { location: location as isize, length: length as isize };
        // SAFETY: an AXValue made from a CFRange with a +1 count, handed to the
        // field, and released.
        unsafe {
            let value = AXValueCreate(AX_RANGE, (&range as *const CfRange).cast());
            if value.is_null() {
                return false;
            }
            let attribute = CFString::new("AXSelectedTextRange");
            let status = AXUIElementSetAttributeValue(self.0, attribute.as_concrete_TypeRef(), value);
            CFRelease(value);
            status == 0
        }
    }

    pub fn around_cursor(&self) -> Option<AroundCursor> {
        let range_value = copy_attribute(self.0, "AXSelectedTextRange")?;
        let mut range = CfRange { location: 0, length: 0 };
        // SAFETY: the value is an AXValue holding a CFRange, read into one, and
        // released once read.
        let read = unsafe {
            let read = AXValueGetValue(range_value, AX_RANGE, (&mut range as *mut CfRange).cast());
            CFRelease(range_value);
            read
        };
        if !read || range.location < 0 || range.length < 0 {
            return None;
        }
        let text = self.text()?;
        // Positions count UTF-16 units. A character cut in half at the far edge
        // decodes to a replacement mark, which nothing here looks at.
        let units: Vec<u16> = text.encode_utf16().collect();
        let cursor = (range.location as usize).min(units.len());
        let selection_end = (cursor + range.length as usize).min(units.len());
        Some(AroundCursor {
            before: String::from_utf16_lossy(&units[cursor.saturating_sub(BEFORE_UNITS)..cursor]),
            after: String::from_utf16_lossy(
                &units[selection_end..(selection_end + AFTER_UNITS).min(units.len())],
            ),
            selecting: range.length > 0,
        })
    }
}

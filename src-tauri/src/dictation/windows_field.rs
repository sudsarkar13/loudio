//! Windows: the text field in use, read through UI Automation, which is what
//! screen readers use.

use windows::{
    core::Interface,
    Win32::{
        System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED},
        UI::Accessibility::{
            CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationTextPattern,
            IUIAutomationTextRange, IUIAutomationValuePattern, TextPatternRangeEndpoint_End,
            TextPatternRangeEndpoint_Start, TextUnit_Character, UIA_TextPatternId, UIA_ValuePatternId,
        },
    },
};

use super::learn::{AroundCursor, AFTER_UNITS, BEFORE_UNITS};

/// An app that does not answer must not hold a dictation up.
const ANSWER_WITHIN_MS: u32 = 1_500;
/// A longer text is not read whole: a book open in Word, a terminal's history.
const MOST_UNITS: i32 = 200_000;

thread_local! {
    static AUTOMATION: Option<IUIAutomation> = automation().ok();
}

fn automation() -> windows::core::Result<IUIAutomation> {
    // SAFETY: COM is started on this thread first. If the thread has it
    // already, in either way, that does as well.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        if let Ok(patient) = automation.cast::<IUIAutomation2>() {
            let _ = patient.SetConnectionTimeout(ANSWER_WITHIN_MS);
            let _ = patient.SetTransactionTimeout(ANSWER_WITHIN_MS);
        }
        Ok(automation)
    }
}

/// The field in use. It stays on the thread that asked for it.
pub struct Element(IUIAutomationElement);

pub fn focused() -> Option<Element> {
    AUTOMATION.with(|automation| {
        // SAFETY: a call on a live object.
        unsafe { automation.as_ref()?.GetFocusedElement() }.ok().map(Element)
    })
}

/// Browsers and apps made from one describe their text only once something asks,
/// so they are asked as dictation starts, which gives them time.
pub fn wake_front_app() {
    if let Some(field) = focused() {
        let _ = field.text_pattern();
    }
}

/// Line ends as Loudio writes them: Windows has two of its own.
fn plain(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn text_of(range: &IUIAutomationTextRange, most: i32) -> Option<String> {
    // SAFETY: a call on a live object.
    unsafe { range.GetText(most) }.ok().map(|text| plain(&text.to_string()))
}

// SAFETY, for every call below: plain calls on live objects, each answered by
// the app the field is in, or given up on after `ANSWER_WITHIN_MS`.
impl Element {
    fn text_pattern(&self) -> Option<IUIAutomationTextPattern> {
        unsafe { self.0.GetCurrentPatternAs(UIA_TextPatternId) }.ok()
    }

    /// Whether it is a password field.
    pub fn is_secret(&self) -> bool {
        unsafe { self.0.CurrentIsPassword() }.is_ok_and(|secret| secret.as_bool())
    }

    /// All of its text, unless that is very long.
    pub fn text(&self) -> Option<String> {
        if let Some(pattern) = self.text_pattern() {
            let text = text_of(&unsafe { pattern.DocumentRange() }.ok()?, MOST_UNITS)?;
            return (text.encode_utf16().count() < MOST_UNITS as usize).then_some(text);
        }
        let value: IUIAutomationValuePattern =
            unsafe { self.0.GetCurrentPatternAs(UIA_ValuePatternId) }.ok()?;
        unsafe { value.CurrentValue() }.ok().map(|text| plain(&text.to_string()))
    }

    /// What is selected, or where the cursor is.
    fn selection(&self) -> Option<IUIAutomationTextRange> {
        unsafe {
            let ranges = self.text_pattern()?.GetSelection().ok()?;
            if ranges.Length().ok()? == 0 {
                return None;
            }
            ranges.GetElement(0).ok()
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        text_of(&self.selection()?, MOST_UNITS)
    }

    /// Selects `length` UTF-16 units from `location`. Whether the app took it is
    /// for the caller to check.
    pub fn select(&self, location: usize, length: usize) -> bool {
        self.try_select(location, length).is_some()
    }

    fn try_select(&self, location: usize, length: usize) -> Option<()> {
        unsafe {
            let range = self.text_pattern()?.DocumentRange().ok()?;
            range
                .MoveEndpointByRange(TextPatternRangeEndpoint_End, &range, TextPatternRangeEndpoint_Start)
                .ok()?;
            range
                .MoveEndpointByUnit(TextPatternRangeEndpoint_End, TextUnit_Character, (location + length) as i32)
                .ok()?;
            range
                .MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, location as i32)
                .ok()?;
            range.Select().ok()
        }
    }

    pub fn around_cursor(&self) -> Option<AroundCursor> {
        let selection = self.selection()?;
        unsafe {
            let before = selection.Clone().ok()?;
            before
                .MoveEndpointByRange(TextPatternRangeEndpoint_End, &selection, TextPatternRangeEndpoint_Start)
                .ok()?;
            before
                .MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -(BEFORE_UNITS as i32))
                .ok()?;
            let after = selection.Clone().ok()?;
            after
                .MoveEndpointByRange(TextPatternRangeEndpoint_Start, &selection, TextPatternRangeEndpoint_End)
                .ok()?;
            after
                .MoveEndpointByUnit(TextPatternRangeEndpoint_End, TextUnit_Character, AFTER_UNITS as i32)
                .ok()?;
            Some(AroundCursor {
                before: text_of(&before, -1)?,
                after: text_of(&after, -1)?,
                selecting: text_of(&selection, 1).is_some_and(|text| !text.is_empty()),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn line_ends_are_made_the_same() {
        assert_eq!(plain("one\r\ntwo\rthree\nfour"), "one\ntwo\nthree\nfour");
    }
}

//! Reading and using the client's page through UI Automation, the interface for screen readers.
//!
//! Every call goes to the client and waits for its answer. All of this belongs on a thread that can
//! be left behind when the client is stuck.

use std::sync::{Mutex, OnceLock, PoisonError};

use windows::Win32::Foundation::RECT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CO_MTA_USAGE_COOKIE, CoCreateInstance, CoIncrementMTAUsage,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationCondition, IUIAutomationElement,
    IUIAutomationInvokePattern, IUIAutomationTreeWalker, IUIAutomationValuePattern,
    PropertyConditionFlags_IgnoreCase, TreeScope_Descendants, UIA_BoundingRectanglePropertyId,
    UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_EditControlTypeId,
    UIA_InvokePatternId, UIA_IsEnabledPropertyId, UIA_IsInvokePatternAvailablePropertyId,
    UIA_IsPasswordPropertyId, UIA_NamePropertyId, UIA_PATTERN_ID, UIA_PROPERTY_ID,
    UIA_TextControlTypeId, UIA_ValuePatternId,
};
use windows::core::{BOOL, BSTR, Interface, Result as WindowsResult};
use zeroize::{Zeroize as _, Zeroizing};

use super::window::Window;
use crate::arrow::Bounds;

/// The search depth for the text of an element.
const MAX_TEXT_DEPTH: u32 = 4;

/// The largest number of elements to look at for one text.
const MAX_TEXT_ELEMENTS: u32 = 64;

/// The way into the pages of other programs.
///
/// It stays on the thread that made it.
pub(super) struct Automation {
    automation: IUIAutomation,

    /// Walks everything on a page, including what is left out for screen readers.
    walker: IUIAutomationTreeWalker,
}

impl Automation {
    pub(super) fn new() -> WindowsResult<Self> {
        /// Windows fails when several threads start UI Automation at the same moment.
        static STARTING: Mutex<()> = Mutex::new(());

        let _span = tracing::info_span!("start UI Automation").entered();
        let _starting = STARTING.lock().unwrap_or_else(PoisonError::into_inner);
        join_multithreaded_apartment()?;

        // SAFETY: This thread is in the apartment that was opened above.
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;

            let walker = automation.RawViewWalker()?;

            Ok(Self { automation, walker })
        }
    }

    /// The page inside a window.
    pub(super) fn page_of(&self, window: Window) -> Option<Element> {
        // SAFETY: Fails for a window that is gone.
        unsafe { self.automation.ElementFromHandle(window.handle()) }
            .ok()
            .map(Element)
    }

    /// Finds an element by its name, in upper or lower case.
    pub(super) fn find_named(&self, page: &Element, name: &str) -> Option<Element> {
        find(page, &self.has_name(name).ok()?)
    }

    /// Finds an element of one kind by its name.
    pub(super) fn find_named_of(
        &self,
        page: &Element,
        name: &str,
        kind: UIA_CONTROLTYPE_ID,
    ) -> Option<Element> {
        let condition = self.both(&self.has_name(name).ok()?, &self.is_of(kind).ok()?);
        find(page, &condition.ok()?)
    }

    pub(super) fn find_of(&self, page: &Element, kind: UIA_CONTROLTYPE_ID) -> Option<Element> {
        find(page, &self.is_of(kind).ok()?)
    }

    /// Finds the first text field that hides what is typed into it, or the first that doesn't.
    pub(super) fn find_field(&self, page: &Element, is_password: bool) -> Option<Element> {
        let hides_text = self.has(UIA_IsPasswordPropertyId, &VARIANT::from(is_password));
        let condition = self.both(&self.is_of(UIA_EditControlTypeId).ok()?, &hides_text.ok()?);

        find(page, &condition.ok()?)
    }

    /// Every button on the page. All that is asked about them comes in one answer.
    pub(super) fn buttons(&self, page: &Element) -> Vec<Button> {
        self.read_buttons(page)
            .inspect_err(|error| tracing::debug!(%error, "could not read the buttons"))
            .unwrap_or_default()
    }

    fn read_buttons(&self, page: &Element) -> WindowsResult<Vec<Button>> {
        const ASKED: [UIA_PROPERTY_ID; 4] = [
            UIA_NamePropertyId,
            UIA_IsEnabledPropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsInvokePatternAvailablePropertyId,
        ];

        let _span = tracing::info_span!("read the buttons").entered();

        // SAFETY: Plain calls into objects that live as long as `self` and `page`.
        unsafe {
            let request = self.automation.CreateCacheRequest()?;
            for property in ASKED {
                request.AddProperty(property)?;
            }

            let is_button = self.is_of(UIA_ButtonControlTypeId)?;
            let found = page
                .0
                .FindAllBuildCache(TreeScope_Descendants, &is_button, &request)?;

            (0..found.Length()?)
                .map(|index| Button::from_cache(found.GetElement(index)?))
                .collect()
        }
    }

    /// The text inside an element, without the text `ignored`. The client keeps some of its text
    /// away from searches, such as the reason of an error, so this walks through everything.
    pub(super) fn text_inside(&self, element: &Element, ignored: &str) -> String {
        let _span = tracing::info_span!("read the text of an element").entered();

        let mut text = FoundText {
            ignored,
            text: String::new(),
            visited: 0,
        };

        self.collect_text(&element.0, 0, &mut text);
        if text.text.is_empty() {
            text.add(&element.0);
        }

        text.text
    }

    fn collect_text(&self, parent: &IUIAutomationElement, depth: u32, text: &mut FoundText<'_>) {
        if depth > MAX_TEXT_DEPTH {
            return;
        }

        // SAFETY: Plain calls into objects that live long enough. A missing element is an error.
        let mut next = unsafe { self.walker.GetFirstChildElement(parent) };
        while let Ok(child) = next
            && text.visited < MAX_TEXT_ELEMENTS
        {
            text.visited += 1;

            // SAFETY: As above.
            if unsafe { child.CurrentControlType() } == Ok(UIA_TextControlTypeId) {
                text.add(&child);
            }

            self.collect_text(&child, depth + 1, text);

            // SAFETY: As above.
            next = unsafe { self.walker.GetNextSiblingElement(&child) };
        }
    }

    fn has_name(&self, name: &str) -> WindowsResult<IUIAutomationCondition> {
        // SAFETY: The value is copied before the call returns.
        unsafe {
            self.automation.CreatePropertyConditionEx(
                UIA_NamePropertyId,
                &VARIANT::from(name),
                PropertyConditionFlags_IgnoreCase,
            )
        }
    }

    fn is_of(&self, kind: UIA_CONTROLTYPE_ID) -> WindowsResult<IUIAutomationCondition> {
        self.has(UIA_ControlTypePropertyId, &VARIANT::from(kind.0))
    }

    fn has(
        &self,
        property: UIA_PROPERTY_ID,
        value: &VARIANT,
    ) -> WindowsResult<IUIAutomationCondition> {
        // SAFETY: The value is copied before the call returns.
        unsafe { self.automation.CreatePropertyCondition(property, value) }
    }

    fn both(
        &self,
        one: &IUIAutomationCondition,
        other: &IUIAutomationCondition,
    ) -> WindowsResult<IUIAutomationCondition> {
        // SAFETY: The new condition keeps the two alive itself.
        unsafe { self.automation.CreateAndCondition(one, other) }
    }
}

/// Text that is being put together from several elements.
struct FoundText<'a> {
    ignored: &'a str,
    text: String,
    visited: u32,
}

impl FoundText<'_> {
    fn add(&mut self, element: &IUIAutomationElement) {
        // SAFETY: A plain call into an object that lives long enough.
        let Ok(name) = (unsafe { element.CurrentName() }) else {
            return;
        };

        let name = name.display().to_string();
        if name.is_empty() || name == self.ignored || self.text.contains(&name) {
            return;
        }

        if !self.text.is_empty() {
            self.text.push(' ');
        }

        self.text.push_str(&name);
    }
}

/// An element on a page.
#[derive(Clone)]
pub(super) struct Element(IUIAutomationElement);

/// The first element of `page` that meets the condition.
fn find(page: &Element, condition: &IUIAutomationCondition) -> Option<Element> {
    let _span = tracing::info_span!("search the page").entered();

    // SAFETY: Both live long enough. Finding nothing is an error.
    unsafe { page.0.FindFirst(TreeScope_Descendants, condition) }
        .ok()
        .map(Element)
}

impl Element {
    /// Replaces the text of a field. Not every field allows that.
    pub(super) fn set_text(&self, text: &str) -> WindowsResult<()> {
        let _span = tracing::info_span!("fill in a field").entered();

        // This may be a password, so both copies of it are wiped. The first never has to grow,
        // which would leave another one behind.
        let mut units = Zeroizing::new(Vec::with_capacity(text.len()));
        units.extend(text.encode_utf16());
        let mut copy = BSTR::from_wide(&units);

        // SAFETY: The text is alive until the field has taken it.
        let result = unsafe {
            self.pattern::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .and_then(|field| field.SetValue(&copy))
        };

        wipe(&mut copy);
        result
    }

    /// Presses a button. That needs neither the mouse nor the keyboard.
    pub(super) fn press(&self) -> WindowsResult<()> {
        let _span = tracing::info_span!("press a button").entered();

        // SAFETY: A plain call into an object that lives long enough.
        unsafe {
            self.pattern::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?
                .Invoke()
        }
    }

    pub(super) fn focus(&self) -> WindowsResult<()> {
        let _span = tracing::info_span!("focus an element").entered();

        // SAFETY: A plain call into an object that lives long enough.
        unsafe { self.0.SetFocus() }
    }

    pub(super) fn has_focus(&self) -> bool {
        // SAFETY: A plain call into an object that lives long enough.
        unsafe { self.0.CurrentHasKeyboardFocus() }.is_ok_and(BOOL::as_bool)
    }

    pub(super) fn is_enabled(&self) -> bool {
        // SAFETY: A plain call into an object that lives long enough.
        unsafe { self.0.CurrentIsEnabled() }.is_ok_and(BOOL::as_bool)
    }

    pub(super) fn bounds(&self) -> Option<Bounds> {
        // SAFETY: A plain call into an object that lives long enough.
        unsafe { self.0.CurrentBoundingRectangle() }
            .ok()
            .map(bounds_of)
    }

    fn pattern<T: Interface>(&self, id: UIA_PATTERN_ID) -> WindowsResult<T> {
        // SAFETY: The callers ask for the interface that belongs to the pattern.
        unsafe { self.0.GetCurrentPatternAs(id) }
    }
}

/// A button, and what was known about it when the page was read.
pub(super) struct Button {
    pub(super) element: Element,
    pub(super) name: String,
    pub(super) bounds: Bounds,
    pub(super) is_enabled: bool,

    /// Whether it can be pressed without the mouse.
    pub(super) is_invokable: bool,
}

impl Button {
    fn from_cache(element: IUIAutomationElement) -> WindowsResult<Self> {
        // SAFETY: The element was read together with these properties.
        let button = unsafe {
            Self {
                name: element
                    .CachedName()
                    .unwrap_or_default()
                    .display()
                    .to_string(),
                bounds: bounds_of(element.CachedBoundingRectangle().unwrap_or_default()),
                is_enabled: element.CachedIsEnabled()?.as_bool(),
                is_invokable: element
                    .GetCachedPropertyValue(UIA_IsInvokePatternAvailablePropertyId)
                    .and_then(|value| bool::try_from(&value))
                    .unwrap_or_default(),
                element: Element(element),
            }
        };

        Ok(button)
    }
}

/// Opens the apartment that UI Automation needs for the whole program, and keeps it open. Threads
/// that never chose an apartment of their own are in this one.
fn join_multithreaded_apartment() -> WindowsResult<()> {
    static APARTMENT: OnceLock<WindowsResult<Cookie>> = OnceLock::new();

    /// Would close the apartment, which never happens.
    struct Cookie(#[expect(dead_code, reason = "only kept")] CO_MTA_USAGE_COOKIE);

    // SAFETY: The cookie is a number that nothing uses again.
    unsafe impl Send for Cookie {}
    // SAFETY: As above.
    unsafe impl Sync for Cookie {}

    APARTMENT
        // SAFETY: Takes nothing, and the cookie is never given back.
        .get_or_init(|| unsafe { CoIncrementMTAUsage() }.map(Cookie))
        .as_ref()
        .map(|_| ())
        .map_err(Clone::clone)
}

fn bounds_of(rect: RECT) -> Bounds {
    Bounds {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

/// Overwrites a text before its memory is used for something else.
fn wipe(text: &mut BSTR) {
    let length = text.len();
    let start = text.as_ptr().cast_mut();

    if length > 0 {
        // SAFETY: The text owns this memory, and nothing else refers to it.
        unsafe { std::slice::from_raw_parts_mut(start, length) }.zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wiped_text_is_gone() {
        let mut text = BSTR::from("a password");
        wipe(&mut text);
        assert!(text.iter().all(|&unit| unit == 0));

        wipe(&mut BSTR::new());
    }

    #[test]
    fn ui_automation_starts_on_several_threads() {
        let threads = [(); 3].map(|()| std::thread::spawn(|| Automation::new().map(|_| ())));

        for thread in threads {
            assert_eq!(thread.join().expect("the thread doesn't panic"), Ok(()));
        }
    }
}

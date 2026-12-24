//! The interface that macOS offers to screen readers, which shows what is in another program's
//! window.

#![expect(
    unsafe_code,
    reason = "the accessibility interface is made of C functions"
)]

use std::ptr::{self, NonNull};

use objc2_application_services::{
    AXCopyMultipleAttributeOptions, AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions,
    AXUIElement, kAXTrustedCheckOptionPrompt,
};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType, ConcreteType,
};

use crate::client::CancelToken;
use crate::form::{Kind, Node};

const CHILDREN: &str = "AXChildren";
const DESCRIPTION: &str = "AXDescription";
const ENABLED: &str = "AXEnabled";
const FOCUSED: &str = "AXFocused";
const FOCUSED_WINDOW: &str = "AXFocusedWindow";
const PLACEHOLDER: &str = "AXPlaceholderValue";
const ROLE: &str = "AXRole";
const SUBROLE: &str = "AXSubrole";
const TITLE: &str = "AXTitle";
const VALUE: &str = "AXValue";
const WINDOWS: &str = "AXWindows";

const PRESS: &str = "AXPress";

/// Ask a program that is built on Chromium to describe its page, which it otherwise doesn't.
const WAKE_UP_CHROMIUM: [&str; 2] = ["AXManualAccessibility", "AXEnhancedUserInterface"];

/// The time a busy client gets for one answer, in seconds.
const ANSWER_PATIENCE: f32 = 0.75;

/// The largest number of elements to look at on a page.
const MAX_ELEMENTS: usize = 6000;

/// Whether this program may use the interface.
pub(super) fn is_permitted() -> bool {
    // SAFETY: Takes nothing and returns a yes or no.
    unsafe { AXIsProcessTrusted() }
}

/// Whether this program may use the interface. If not, macOS asks the user about it.
pub(super) fn ask_for_permission() -> bool {
    // SAFETY: The key is a constant of the system, and the options are of the documented kind.
    unsafe {
        let options =
            CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(true)]);

        AXIsProcessTrustedWithOptions(Some(options.as_opaque()))
    }
}

/// The contents of a window. Both lists are in the order of the page and belong together.
#[derive(Default)]
pub(super) struct Page {
    pub(super) elements: Vec<Element>,
    pub(super) nodes: Vec<Node>,
}

/// A program, or something in one of its windows.
#[derive(Clone)]
pub(super) struct Element(CFRetained<AXUIElement>);

impl Element {
    pub(super) fn of_application(process: libc::pid_t) -> Self {
        // SAFETY: Works with any number. A process that is gone just never answers.
        let application = unsafe { AXUIElement::new_application(process) };
        // SAFETY: A plain call into an object that lives long enough.
        unsafe { application.set_messaging_timeout(ANSWER_PATIENCE) };

        let application = Self(application);
        WAKE_UP_CHROMIUM
            .into_iter()
            .any(|attribute| application.set(attribute, CFBoolean::new(true)));

        application
    }

    /// The program's window in front, or else its first one.
    pub(super) fn window(&self) -> Option<Self> {
        self.get(FOCUSED_WINDOW).map(Self).or_else(|| {
            let windows: CFRetained<CFArray> = self.get(WINDOWS)?;
            elements_in(&windows).into_iter().next()
        })
    }

    /// Reads everything in the element. A cancel ends that early.
    pub(super) fn read(&self, cancel: &CancelToken) -> Page {
        let mut page = Page::default();
        let mut waiting = vec![self.clone()];

        while let Some(element) = waiting.pop() {
            if page.nodes.len() >= MAX_ELEMENTS || cancel.is_cancelled() {
                break;
            }

            let (node, children) = element.describe();
            waiting.extend(children.into_iter().rev());

            page.nodes.push(node);
            page.elements.push(element);
        }

        page
    }

    /// Asks for all that matters about the element at once, since every question goes to the
    /// client and back.
    fn describe(&self) -> (Node, Vec<Self>) {
        const WANTED: [&str; 7] = [
            ROLE,
            SUBROLE,
            TITLE,
            DESCRIPTION,
            VALUE,
            PLACEHOLDER,
            CHILDREN,
        ];

        let wanted = CFArray::from_retained_objects(&WANTED.map(CFString::from_static_str));
        let mut answers = ptr::null();
        // SAFETY: The list holds texts, and `answers` is written before the call returns.
        let result = unsafe {
            self.0.copy_multiple_attribute_values(
                wanted.as_opaque(),
                AXCopyMultipleAttributeOptions::empty(),
                NonNull::from(&mut answers),
            )
        };

        // SAFETY: The list is new and belongs to the caller, and it can hold anything.
        let answers = unsafe { owned::<CFArray>(result, answers).map(|list| any_values(list)) };
        let Some(answers) = answers.filter(|answers| answers.len() == WANTED.len()) else {
            return (Node::default(), Vec::new());
        };

        // What the element doesn't have is there as an error instead of a text.
        let text = |place: usize| {
            answers[place]
                .downcast_ref::<CFString>()
                .map_or_default(ToString::to_string)
        };

        let node = Node {
            kind: kind_of(&text(0), &text(1)),
            title: text(2),
            description: text(3),
            value: text(4),
            placeholder: text(5),
        };

        let children = answers[6].downcast_ref::<CFArray>();

        (node, children.map_or_default(elements_in))
    }

    /// Whether the element can be used. One that doesn't say counts as enabled.
    pub(super) fn is_enabled(&self) -> bool {
        self.get::<CFBoolean>(ENABLED)
            .is_none_or(|is_enabled| is_enabled.as_bool())
    }

    pub(super) fn has_focus(&self) -> bool {
        self.get::<CFBoolean>(FOCUSED)
            .is_some_and(|has_focus| has_focus.as_bool())
    }

    pub(super) fn focus(&self) {
        self.set(FOCUSED, CFBoolean::new(true));
    }

    /// Replaces the text of a field. Returns whether the field allows that.
    pub(super) fn set_text(&self, text: &str) -> bool {
        self.set(VALUE, &CFString::from_str(text))
    }

    /// Presses a button. Returns whether the client took that.
    pub(super) fn press(&self) -> bool {
        // SAFETY: Both live long enough.
        let result = unsafe { self.0.perform_action(&CFString::from_static_str(PRESS)) };
        result == AXError::Success
    }

    fn get<T: ConcreteType>(&self, attribute: &'static str) -> Option<CFRetained<T>> {
        let mut value = ptr::null();
        // SAFETY: `value` is written before the call returns.
        let result = unsafe {
            self.0.copy_attribute_value(
                &CFString::from_static_str(attribute),
                NonNull::from(&mut value),
            )
        };

        // SAFETY: The value is new and belongs to the caller.
        unsafe { owned::<CFType>(result, value) }?.downcast().ok()
    }

    fn set(&self, attribute: &'static str, value: &CFType) -> bool {
        // SAFETY: Both live long enough. A value of the wrong kind is an error.
        let result = unsafe {
            self.0
                .set_attribute_value(&CFString::from_static_str(attribute), value)
        };

        result == AXError::Success
    }
}

fn kind_of(role: &str, subrole: &str) -> Kind {
    match (role, subrole) {
        ("AXButton", _) => Kind::Button,
        ("AXTextField", "AXSecureTextField") => Kind::SecretField,
        ("AXTextField", _) => Kind::TextField,
        ("AXHelpTag", _) => Kind::Tooltip,
        _ => Kind::Other,
    }
}

fn elements_in(list: &CFArray) -> Vec<Element> {
    // SAFETY: Lists of the interface hold objects, whose kind is checked here.
    unsafe { any_values(CFRetained::retain(NonNull::from(list))) }
        .into_iter()
        .filter_map(|value| value.downcast().ok())
        .map(Element)
        .collect()
}

/// The items of a list.
///
/// # Safety
///
/// The list has to hold objects, which is so for every list of the interface.
unsafe fn any_values(list: CFRetained<CFArray>) -> Vec<CFRetained<CFType>> {
    // SAFETY: The caller promises it.
    unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(list) }.to_vec()
}

/// Takes over what a call has returned.
///
/// # Safety
///
/// `value` has to be null or an object that belongs to the caller.
unsafe fn owned<T: objc2_core_foundation::Type>(
    result: AXError,
    value: *const T,
) -> Option<CFRetained<T>> {
    let value = NonNull::new(value.cast_mut()).filter(|_| result == AXError::Success)?;
    // SAFETY: The caller promises it.
    Some(unsafe { CFRetained::from_raw(value) })
}

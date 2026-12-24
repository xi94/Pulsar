//! The icon in the menu bar of macOS, with the system's own menu under it.

#![expect(
    unsafe_code,
    reason = "AppKit takes the object that a menu item reports to as a bare pointer"
)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{AnyThread as _, DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class};
use objc2::{msg_send, sel};
use objc2_app_kit::{
    NSImage, NSMenu, NSMenuItem, NSSquareStatusItemLength, NSStatusBar, NSStatusItem,
};
use objc2_foundation::{NSData, NSInteger, NSObject, NSSize, NSString, ns_string};

use super::{TrayEvent, TrayIcon, TrayMenuItem, refused};
use crate::Result;
use crate::platform::Waker;

/// The size of pictures in the menu bar and its menus, in points.
const ICON_SIZE: f64 = 18.0;
const MENU_ICON_SIZE: f64 = 16.0;

/// The chosen menu items, shared with the object that the menu reports to.
#[derive(Debug)]
struct Choices {
    events: RefCell<VecDeque<TrayEvent>>,
    waker: Waker,
}

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this one has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Rc<Choices>]
    #[derive(Debug)]
    struct MenuTarget;

    // SAFETY: The protocol has no rules of its own.
    unsafe impl NSObjectProtocol for MenuTarget {}

    impl MenuTarget {
        // SAFETY: An action takes the item that was chosen and gives nothing back.
        #[unsafe(method(choose:))]
        fn choose(&self, item: &NSMenuItem) {
            let choices = self.ivars();
            if let Ok(id) = u32::try_from(item.tag()) {
                choices.events.borrow_mut().push_back(TrayEvent::MenuItem(id));
                choices.waker.wake();
            }
        }
    }
);

impl MenuTarget {
    fn new(main_thread: MainThreadMarker, choices: Rc<Choices>) -> Retained<Self> {
        let target = Self::alloc(main_thread).set_ivars(choices);

        // SAFETY: Every NSObject is set up with this method.
        unsafe { msg_send![super(target), init] }
    }
}

/// The icon, for as long as this is alive.
#[derive(Debug)]
pub(super) struct SystemTray {
    item: Retained<NSStatusItem>,
    target: Retained<MenuTarget>,
    choices: Rc<Choices>,
    main_thread: MainThreadMarker,
}

impl SystemTray {
    pub(super) fn show(icon: &TrayIcon, waker: Waker) -> Result<Self> {
        let main_thread = MainThreadMarker::new()
            .ok_or_else(|| refused("the menu bar only works on the main thread"))?;

        let choices = Rc::new(Choices {
            events: RefCell::default(),
            waker,
        });

        let bar = NSStatusBar::systemStatusBar();
        let mut tray = Self {
            item: bar.statusItemWithLength(NSSquareStatusItemLength),
            target: MenuTarget::new(main_thread, Rc::clone(&choices)),
            choices,
            main_thread,
        };

        tray.change(icon)?;

        Ok(tray)
    }

    pub(super) fn change(&mut self, icon: &TrayIcon) -> Result<()> {
        let button = self
            .item
            .button(self.main_thread)
            .ok_or_else(|| refused("the menu bar gave the icon no button"))?;

        // The menu bar draws a template in its own colour, light or dark.
        let image =
            picture(icon.png, ICON_SIZE).ok_or_else(|| refused("the icon is not a picture"))?;

        image.setTemplate(true);

        button.setImage(Some(&image));
        button.setAppearsDisabled(icon.is_dimmed);
        button.setToolTip(Some(&NSString::from_str(&icon.tooltip)));

        Ok(())
    }

    pub(super) fn is_visible(&self) -> bool {
        self.item.isVisible()
    }

    pub(super) fn set_menu(&self, items: &[TrayMenuItem]) {
        self.item.setMenu(Some(&self.menu_of(items)));
    }

    fn menu_of(&self, items: &[TrayMenuItem]) -> Retained<NSMenu> {
        let menu = NSMenu::new(self.main_thread);
        menu.setAutoenablesItems(false);

        for item in items {
            menu.addItem(&self.menu_item(item));
        }

        menu
    }

    fn menu_item(&self, item: &TrayMenuItem) -> Retained<NSMenuItem> {
        match item {
            TrayMenuItem::Action { id, label } => {
                let entry = self.labelled_item(label);
                entry.setTag(*id as NSInteger);

                let target: &AnyObject = &self.target;
                // SAFETY: The target has the action and lives as long as the menu it is in.
                unsafe {
                    entry.setTarget(Some(target));
                    entry.setAction(Some(sel!(choose:)));
                }

                entry
            }
            TrayMenuItem::Note(label) => {
                let entry = self.labelled_item(label);
                entry.setEnabled(false);
                entry
            }
            TrayMenuItem::Separator => NSMenuItem::separatorItem(self.main_thread),
            TrayMenuItem::Submenu {
                label,
                icon_png,
                items,
            } => {
                let entry = self.labelled_item(label);
                let image = icon_png.and_then(|png| picture(png, MENU_ICON_SIZE));

                entry.setImage(image.as_deref());
                entry.setSubmenu(Some(&self.menu_of(items)));
                entry
            }
        }
    }

    fn labelled_item(&self, label: &str) -> Retained<NSMenuItem> {
        // SAFETY: An item without an action needs no target.
        unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(self.main_thread),
                &NSString::from_str(label),
                None,
                ns_string!(""),
            )
        }
    }

    pub(super) fn take_event(&self) -> Option<TrayEvent> {
        self.choices.events.borrow_mut().pop_front()
    }
}

impl Drop for SystemTray {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}

fn picture(png: &[u8], size: f64) -> Option<Retained<NSImage>> {
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(png))?;
    image.setSize(NSSize::new(size, size));

    Some(image)
}

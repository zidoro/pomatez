//! Catches clicks on the menu bar icon through the status item's own button.
//!
//! tray-icon listens for clicks with a view it lays over the status item
//! button. On this Mac (macOS 27) that view never received them, so
//! `TrayIconEvent::Click` never arrived and the panel could not open. Here we
//! take that view off and give the button a target and action instead: the
//! plain AppKit way, which does not depend on mouse events reaching a subview.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSEventMask, NSScreen, NSStatusItem};
use tauri::{LogicalPosition, LogicalSize, Rect};

type OnClick = Box<dyn Fn(Rect)>;

pub struct Ivars {
    status_item: Retained<NSStatusItem>,
    on_click: OnClick,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PomodoroLoversStatusClick"]
    #[ivars = Ivars]
    struct ClickTarget;

    impl ClickTarget {
        #[unsafe(method(statusItemClicked:))]
        fn clicked(&self, _sender: Option<&AnyObject>) {
            if let Some(rect) = icon_rect(&self.ivars().status_item, MainThreadMarker::from(self)) {
                (self.ivars().on_click)(rect);
            }
        }
    }
);

/// The icon's place on screen, top-left origin, in points.
fn icon_rect(item: &NSStatusItem, mtm: MainThreadMarker) -> Option<Rect> {
    let button = item.button(mtm)?;
    let window = button.window()?;
    let frame = window.frame();
    // AppKit counts y up from the bottom of the primary screen.
    let primary_height = NSScreen::screens(mtm)
        .firstObject()
        .map(|s| s.frame().size.height)
        .unwrap_or(frame.origin.y + frame.size.height);
    Some(Rect {
        position: LogicalPosition::new(
            frame.origin.x,
            primary_height - frame.origin.y - frame.size.height,
        )
        .into(),
        size: LogicalSize::new(frame.size.width, frame.size.height).into(),
    })
}

/// Must run on the main thread.
pub fn attach(item: Retained<NSStatusItem>, on_click: OnClick) {
    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!("tray_click::attach called off the main thread");
        return;
    };
    let Some(button) = item.button(mtm) else {
        return;
    };

    // Take tray-icon's overlay off so it can't swallow the click.
    for view in button.subviews().iter() {
        if view.class().name().to_str() == Ok("TaoTrayTarget") {
            view.removeFromSuperview();
        }
    }

    let target = ClickTarget::alloc(mtm).set_ivars(Ivars {
        status_item: item.clone(),
        on_click,
    });
    let target: Retained<ClickTarget> = unsafe { msg_send![super(target), init] };

    unsafe {
        button.setTarget(Some(&target));
        button.setAction(Some(sel!(statusItemClicked:)));
        button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
    }

    // The button holds its target weakly: keep ours for the app's lifetime.
    std::mem::forget(target);
}

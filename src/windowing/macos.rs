//! Small AppKit bridge for functionality not exposed by GPUI 0.2.2.
//! Called only from the GPUI main thread with the live borrowed native view.
use gpui::Window;
use objc::{class, msg_send, runtime::Object, sel, sel_impl};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub fn pointer_display(cx: &gpui::App) -> Option<std::rc::Rc<dyn gpui::PlatformDisplay>> {
    use core_graphics::{
        event::CGEvent,
        event_source::{CGEventSource, CGEventSourceStateID},
    };
    // Read the current pointer position only; no synthetic event is posted.
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
    let location = CGEvent::new(source).ok()?.location();
    let point = gpui::point(gpui::px(location.x as f32), gpui::px(location.y as f32));
    cx.displays()
        .into_iter()
        .find(|display| display.bounds().contains(&point))
}

fn native_window(window: &Window) -> *mut Object {
    let handle = HasWindowHandle::window_handle(window).expect("live AppKit window handle");
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        unreachable!("macOS window must use AppKit")
    };
    let view = handle.ns_view.as_ptr().cast::<Object>();
    // SAFETY: GPUI owns this NSView and its NSWindow for the duration of the
    // borrowed Window. No native objects are retained or accessed off-thread.
    unsafe { msg_send![view, window] }
}

pub fn hide_system_buttons(window: &Window) {
    let native = native_window(window);
    // SAFETY: standardWindowButton: takes NSWindowButton (NSUInteger), and
    // setHidden: takes Objective-C BOOL. A missing button accepts messages to nil.
    unsafe {
        for kind in 0..3_usize {
            let button: *mut Object = msg_send![native, standardWindowButton: kind];
            let _: () = msg_send![button, setHidden: objc::runtime::YES];
        }
    }
}

pub fn start_move(window: &Window) {
    let native = native_window(window);
    // SAFETY: invoked synchronously inside a real header mouse-down handler.
    // AppKit uses the current NSEvent and owns the drag loop and screen changes.
    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let event: *mut Object = msg_send![app, currentEvent];
        if !event.is_null() {
            let _: () = msg_send![native, performWindowDragWithEvent: event];
        }
    }
}

#[cfg(debug_assertions)]
pub fn system_buttons_hidden(window: &Window) -> bool {
    let native = native_window(window);
    // SAFETY: same borrowed native window and NSWindowButton values as above.
    unsafe {
        (0..3_usize).all(|kind| {
            let button: *mut Object = msg_send![native, standardWindowButton: kind];
            button.is_null() || {
                let hidden: objc::runtime::BOOL = msg_send![button, isHidden];
                hidden == objc::runtime::YES
            }
        })
    }
}

#[cfg(debug_assertions)]
pub fn is_minimized(window: &Window) -> bool {
    let native = native_window(window);
    // SAFETY: isMiniaturized is an NSWindow BOOL getter on the main thread.
    unsafe {
        let minimized: objc::runtime::BOOL = msg_send![native, isMiniaturized];
        minimized == objc::runtime::YES
    }
}

#[cfg(debug_assertions)]
pub fn restore_minimized(window: &Window) {
    let native = native_window(window);
    // SAFETY: deminiaturize: accepts nil as its sender and operates on this window only.
    unsafe {
        let _: () = msg_send![native, deminiaturize: std::ptr::null_mut::<Object>()];
    }
}

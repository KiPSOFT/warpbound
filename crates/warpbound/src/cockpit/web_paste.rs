use egui::{Context, Event, Id, RawInput};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::{ClipboardEvent, KeyboardEvent};

// The canvas normally cancels the browser's default keyboard actions. Let the
// browser produce a trusted paste event instead of polling clipboard contents.
pub(super) struct WebPaste(Rc<RefCell<Option<(Id, String)>>>);

impl WebPaste {
    pub fn install(ctx: &Context) -> Self {
        let document = web_sys::window().unwrap().document().unwrap();
        let pending = Rc::new(RefCell::new(None));
        let target = pending.clone();
        let focus = ctx.clone();
        let shortcut = Closure::<dyn FnMut(KeyboardEvent)>::new(move |e: KeyboardEvent| {
            if focus.wants_keyboard_input()
                && (((e.ctrl_key() || e.meta_key()) && e.key().eq_ignore_ascii_case("v"))
                    || (e.shift_key() && e.key() == "Insert"))
            {
                e.stop_propagation();
            }
        });
        let ctx = ctx.clone();
        let paste = Closure::<dyn FnMut(ClipboardEvent)>::new(move |e: ClipboardEvent| {
            if !ctx.wants_keyboard_input() {
                return;
            }
            let Some(id) = ctx.memory(|m| m.focused()) else {
                return;
            };
            let Some(value) = e
                .clipboard_data()
                .and_then(|d| d.get_data("text/plain").ok())
            else {
                return;
            };
            e.prevent_default();
            if !value.is_empty() {
                *target.borrow_mut() = Some((id, value));
                ctx.request_repaint();
            }
        });
        // One cockpit is installed for the lifetime of the WebGPU document.
        document
            .add_event_listener_with_callback_and_bool(
                "keydown",
                shortcut.as_ref().unchecked_ref(),
                true,
            )
            .unwrap();
        document
            .add_event_listener_with_callback("paste", paste.as_ref().unchecked_ref())
            .unwrap();
        shortcut.forget();
        paste.forget();
        Self(pending)
    }
    pub fn drain(&self, ctx: &Context, mut input: RawInput) -> RawInput {
        if let Some((id, text)) = self.0.borrow_mut().take() {
            if ctx.memory(|m| m.has_focus(id)) {
                input.events.insert(0, Event::Paste(text));
            }
        }
        input
    }
}

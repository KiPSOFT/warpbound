use egui::{Context, Event, Id, Key, Modifiers, RawInput};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::{ClipboardEvent, HtmlElement, HtmlInputElement, KeyboardEvent};

// The canvas normally cancels the browser's default keyboard actions. Let the
// browser produce a trusted paste event instead of polling clipboard contents,
// and bridge a hidden offscreen <input> so mobile browsers open their soft keyboard.
pub(super) struct WebPaste {
    paste: Rc<RefCell<Option<(Id, String)>>>,
    mobile_events: Rc<RefCell<Vec<Event>>>,
    mobile_input: Option<HtmlInputElement>,
    canvas: Option<HtmlElement>,
    wants_kbd: Cell<bool>,
    touch_ui: Rc<Cell<bool>>,
}

impl WebPaste {
    pub fn install(ctx: &Context) -> Self {
        let document = web_sys::window().unwrap().document().unwrap();
        let pending = Rc::new(RefCell::new(None));
        let target = pending.clone();
        let mobile_events = Rc::new(RefCell::new(Vec::new()));
        let touch_ui = Rc::new(Cell::new(false));
        let focus = ctx.clone();
        let shortcut = Closure::<dyn FnMut(KeyboardEvent)>::new(move |e: KeyboardEvent| {
            if focus.wants_keyboard_input()
                && (((e.ctrl_key() || e.meta_key()) && e.key().eq_ignore_ascii_case("v"))
                    || (e.shift_key() && e.key() == "Insert"))
            {
                e.stop_propagation();
            }
        });
        let paste_ctx = ctx.clone();
        let paste = Closure::<dyn FnMut(ClipboardEvent)>::new(move |e: ClipboardEvent| {
            if !paste_ctx.wants_keyboard_input() {
                return;
            }
            let Some(id) = paste_ctx.memory(|m| m.focused()) else {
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
                paste_ctx.request_repaint();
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

        let mobile_input = document
            .get_element_by_id("warpbound-mobile-input")
            .and_then(|el| el.dyn_into::<HtmlInputElement>().ok());
        let canvas = document
            .get_element_by_id("game")
            .and_then(|el| el.dyn_into::<HtmlElement>().ok());

        if let Some(ref input_el) = mobile_input {
            const SENTINEL: &str = "\u{200B}";
            let input_ref = input_el.clone();
            let ev_ref = mobile_events.clone();
            let ctx_ref = ctx.clone();
            let on_input = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
                let val = input_ref.value();
                if !val.starts_with(SENTINEL) {
                    ev_ref.borrow_mut().push(Event::Key {
                        key: Key::Backspace,
                        physical_key: Some(Key::Backspace),
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    });
                }
                let rest = val.trim_start_matches('\u{200B}');
                if !rest.is_empty() {
                    ev_ref.borrow_mut().push(Event::Text(rest.to_owned()));
                }
                input_ref.set_value(SENTINEL);
                ctx_ref.request_repaint();
            });
            let _ = input_el.add_event_listener_with_callback(
                "input",
                on_input.as_ref().unchecked_ref(),
            );
            on_input.forget();

            let ev_ref = mobile_events.clone();
            let ctx_ref = ctx.clone();
            let on_keydown = Closure::<dyn FnMut(KeyboardEvent)>::new(move |e: KeyboardEvent| {
                e.stop_propagation();
                let key = match e.key().as_str() {
                    "Backspace" => Some(Key::Backspace),
                    "Enter" => Some(Key::Enter),
                    "Escape" => Some(Key::Escape),
                    _ => None,
                };
                if let Some(key) = key {
                    e.prevent_default();
                    ev_ref.borrow_mut().push(Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed: true,
                        repeat: e.repeat(),
                        modifiers: Modifiers::NONE,
                    });
                    ctx_ref.request_repaint();
                }
            });
            let _ = input_el.add_event_listener_with_callback(
                "keydown",
                on_keydown.as_ref().unchecked_ref(),
            );
            on_keydown.forget();

            if let Some(ref canvas_el) = canvas {
                let input_ref = input_el.clone();
                let ctx_ref = ctx.clone();
                let touch_ref = touch_ui.clone();
                let on_touchend = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
                    if touch_ref.get() && ctx_ref.wants_keyboard_input() {
                        if input_ref.value().is_empty() {
                            input_ref.set_value("\u{200B}");
                        }
                        let _ = input_ref.focus();
                    }
                });
                let _ = canvas_el.add_event_listener_with_callback(
                    "touchend",
                    on_touchend.as_ref().unchecked_ref(),
                );
                on_touchend.forget();
            }
        }

        Self {
            paste: pending,
            mobile_events,
            mobile_input,
            canvas,
            wants_kbd: Cell::new(false),
            touch_ui,
        }
    }

    pub fn drain(&self, ctx: &Context, mut input: RawInput) -> RawInput {
        if let Some((id, text)) = self.paste.borrow_mut().take() {
            if ctx.memory(|m| m.has_focus(id)) {
                input.events.insert(0, Event::Paste(text));
            }
        }
        let mut drained = self.mobile_events.borrow_mut();
        if !drained.is_empty() {
            input.events.extend(drained.drain(..));
        }
        if self.touch_ui.get() && self.wants_kbd.get() {
            input.focused = true;
        }
        input
    }

    pub fn sync_mobile_keyboard(&self, ctx: &Context, touch_ui: bool) {
        self.touch_ui.set(touch_ui);
        let wants = touch_ui && ctx.wants_keyboard_input();
        let prev = self.wants_kbd.replace(wants);
        let Some(ref input_el) = self.mobile_input else {
            return;
        };
        if wants && !prev {
            input_el.set_value("\u{200B}");
            let _ = input_el.focus();
        } else if !wants && prev {
            input_el.set_value("");
            let _ = input_el.blur();
            if let Some(ref canvas) = self.canvas {
                let _ = canvas.focus();
            }
        }
    }
}

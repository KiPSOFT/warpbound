use std::cell::RefCell;
use yorunge_core::Simulation;

thread_local! {
    static SIM: RefCell<Simulation> = RefCell::new(Simulation::new());
    static OUT_BUF: RefCell<Vec<u8>> = RefCell::new(Vec::new());
}

fn write_out(s: String) -> *const u8 {
    OUT_BUF.with(|buf| {
        let mut b = buf.borrow_mut();
        b.clear();
        b.extend_from_slice(s.as_bytes());
        b.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::with_capacity(len);
    let ptr = v.as_mut_ptr();
    std::mem::forget(v);
    ptr
}

#[no_mangle]
pub extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        unsafe {
            let _ = Vec::from_raw_parts(ptr, 0, len);
        }
    }
}

#[no_mangle]
pub extern "C" fn out_len() -> usize {
    OUT_BUF.with(|buf| buf.borrow().len())
}

#[no_mangle]
pub extern "C" fn init() {
    SIM.with(|s| {
        *s.borrow_mut() = Simulation::new();
    });
}

#[no_mangle]
pub extern "C" fn set_input(thrust_fwd: f64, strafe_right: f64, yaw: f64, pitch: f64, roll: f64) {
    SIM.with(|s| {
        s.borrow_mut()
            .set_input(thrust_fwd, strafe_right, yaw, pitch, roll);
    });
}

#[no_mangle]
pub extern "C" fn set_mining(active: i32) {
    SIM.with(|s| {
        s.borrow_mut().set_mining(active != 0);
    });
}

#[no_mangle]
pub extern "C" fn set_boost(active: i32) {
    SIM.with(|s| {
        s.borrow_mut().set_boost(active != 0);
    });
}

#[no_mangle]
pub extern "C" fn step(dt: f64) {
    SIM.with(|s| {
        s.borrow_mut().step(dt);
    });
}

#[no_mangle]
pub extern "C" fn get_render_frame_json() -> *const u8 {
    let json = SIM.with(|s| s.borrow().render_frame_json());
    write_out(json)
}

#[no_mangle]
pub extern "C" fn get_state_json() -> *const u8 {
    let json = SIM.with(|s| s.borrow().state_json());
    write_out(json)
}

#[no_mangle]
pub extern "C" fn handle_command(ptr: *const u8, len: usize) -> *const u8 {
    let input = unsafe {
        let slice = std::slice::from_raw_parts(ptr, len);
        std::str::from_utf8(slice).unwrap_or("{}")
    };
    let resp = SIM.with(|s| s.borrow_mut().handle_command_json(input));
    write_out(resp)
}

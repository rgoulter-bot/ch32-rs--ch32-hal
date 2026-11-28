//! STUB: the keyboard/ dir (keyboard.h, keyboard_matrix.h) and libsmartkeymap
//! (smart_keymap.h) are out of scope. Same names as the C, no-op bodies.
#![allow(non_snake_case, non_camel_case_types, dead_code)]

pub const KEYMAP_HID_REPORT_CONSUMER_LEN: usize = 4;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KeymapHidReportMouse {
    pub pressed_buttons: u8,
    pub x: i8,
    pub y: i8,
    pub vertical_scroll: i8,
    pub horizontal_scroll: i8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KeymapHidReport {
    pub keyboard: [u8; 8],
    pub custom: [u8; 6],
    pub consumer: [u8; KEYMAP_HID_REPORT_CONSUMER_LEN],
    pub mouse: KeymapHidReportMouse,
}

// STUB: keyboard_init
pub unsafe fn keyboard_init() {}

// STUB: keyboard_matrix_scan
pub unsafe fn keyboard_matrix_scan() {}

// STUB: keymap_init
pub unsafe fn keymap_init() {}

// STUB: keymap_tick leaves the report untouched (all-zero from hid_report init).
pub unsafe fn keymap_tick(_report: *mut KeymapHidReport) {}

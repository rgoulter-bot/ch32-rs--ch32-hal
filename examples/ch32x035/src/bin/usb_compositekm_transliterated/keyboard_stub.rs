//! STUB: the keyboard/ dir (keyboard.h, keyboard_matrix.h) is out of scope.
//! Same names as the C, no-op bodies. Keymap types/calls come from the real
//! linked lib (crate::smart_keymap).
#![allow(non_snake_case, non_camel_case_types, dead_code)]

pub use crate::smart_keymap::{
    KeymapHidMouseReport, KeymapHidReport, KeymapInputEvent, KEYMAP_HID_REPORT_CONSUMER_LEN,
};

// STUB: keyboard_init
pub unsafe fn keyboard_init() {}

// STUB: keyboard_matrix_scan
pub unsafe fn keyboard_matrix_scan() {}

pub unsafe fn keymap_init() {
    crate::smart_keymap::keymap_init();
}

pub unsafe fn keymap_tick(report: *mut KeymapHidReport) {
    crate::smart_keymap::keymap_tick(report);
}

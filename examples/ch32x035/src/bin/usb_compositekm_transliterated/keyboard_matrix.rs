//! keyboard_matrix.c: debounced matrix scan feeding the keymap.
#![allow(non_snake_case, non_camel_case_types)]

use core::ptr::addr_of_mut;

use crate::generated::*;
use crate::smart_keymap::*;

// C: keyboard_matrix.h: keyboard_matrix_coordinate_t
#[repr(C)]
#[derive(Copy, Clone)]
pub struct KeyboardMatrixCoordinate {
    pub row: u8,
    pub column: u8,
}

// C: keyboard_matrix.c: keyboard_matrix_init / keyboard_matrix_scan_raw /
// keyboard_matrix_is_sw_1_1_pressed are defined in the matrix implementation
// selected by KEYBOARD_MATRIX_IMPL_ROW_TO_COL.
pub unsafe fn keyboard_matrix_init() {
    if KEYBOARD_MATRIX_IMPL_ROW_TO_COL {
        crate::matrix_row_to_col::keyboard_matrix_init();
    } else {
        crate::matrix_col_to_row::keyboard_matrix_init();
    }
}

pub unsafe fn keyboard_matrix_scan_raw(scan_buf: *mut bool) {
    if KEYBOARD_MATRIX_IMPL_ROW_TO_COL {
        crate::matrix_row_to_col::keyboard_matrix_scan_raw(scan_buf);
    } else {
        crate::matrix_col_to_row::keyboard_matrix_scan_raw(scan_buf);
    }
}

pub unsafe fn keyboard_matrix_is_sw_1_1_pressed() -> bool {
    if KEYBOARD_MATRIX_IMPL_ROW_TO_COL {
        crate::matrix_row_to_col::keyboard_matrix_is_sw_1_1_pressed()
    } else {
        crate::matrix_col_to_row::keyboard_matrix_is_sw_1_1_pressed()
    }
}

// C: keyboard_matrix.c: key_state_changed
pub unsafe fn key_state_changed(index: u32, new_state: bool) {
    // C initializes `.event_type = 0` (KeymapEventPress) then assigns.
    let mut ev = KeymapInputEvent {
        event_type: KeymapInputEventType::KeymapEventPress,
        value: index as u16,
    };
    if new_state {
        ev.event_type = KeymapInputEventType::KeymapEventPress;
    } else {
        ev.event_type = KeymapInputEventType::KeymapEventRelease;
    }
    keymap_register_input_event(ev);

    // C: `#ifdef KEYBOARD_SPLIT keyboard_split_write(ev);`
    // (Off for this board: generated::KEYBOARD_SPLIT_ENABLED == false.)
    if KEYBOARD_SPLIT_ENABLED {
        crate::keyboard_split_tx_dma::keyboard_split_write(ev);
    }
}

// C: keyboard_matrix.c: keyboard_matrix_scan (function statics lifted out)
static mut debounced_state: [bool; KEYBOARD_MATRIX_KEY_COUNT] = [false; KEYBOARD_MATRIX_KEY_COUNT];
static mut previous_raw_scan: [bool; KEYBOARD_MATRIX_KEY_COUNT] = [false; KEYBOARD_MATRIX_KEY_COUNT];
static mut current_raw_scan: [bool; KEYBOARD_MATRIX_KEY_COUNT] = [false; KEYBOARD_MATRIX_KEY_COUNT];
static mut debounce_counter: [u8; KEYBOARD_MATRIX_KEY_COUNT] = [0; KEYBOARD_MATRIX_KEY_COUNT];

pub unsafe fn keyboard_matrix_scan() {
    keyboard_matrix_scan_raw(addr_of_mut!(current_raw_scan) as *mut bool);

    for i in 0u32..KEYBOARD_MATRIX_KEY_COUNT as u32 {
        let i = i as usize;
        if current_raw_scan[i] == debounced_state[i] {
            debounce_counter[i] = 0;
        } else {
            if current_raw_scan[i] != previous_raw_scan[i] {
                debounce_counter[i] = 0;
            } else {
                debounce_counter[i] += 1;
            }

            if debounce_counter[i] >= 5 {
                key_state_changed(i as u32, current_raw_scan[i]);
                debounced_state[i] = current_raw_scan[i];
            }
        }

        previous_raw_scan[i] = current_raw_scan[i];
    }
}

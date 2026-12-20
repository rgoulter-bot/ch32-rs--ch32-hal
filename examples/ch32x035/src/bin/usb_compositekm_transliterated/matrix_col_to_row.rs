//! matrix/col_to_row.c: COLS as input (pull-up), ROWS as output (driven low).
//! Inactive for this board (KEYBOARD_MATRIX_IMPL_ROW_TO_COL is set); kept to
//! mirror the C, which compiles both matrix files with one active via #ifdef.
#![allow(non_snake_case)]

use crate::generated::*;
use crate::keyboard_gpio::*;
use crate::keyboard_matrix::KeyboardMatrixCoordinate;
use crate::sdk::*;

// C: col_to_row.c: init_column
pub unsafe fn init_column(col: KeyboardGpio) {
    keyboard_gpio_configure_ipu(col);
}

// C: col_to_row.c: init_row
pub unsafe fn init_row(row: KeyboardGpio) {
    keyboard_gpio_configure_output(row);
}

// C: col_to_row.c: keyboard_matrix_init
// NOTE: this implementation is for diode's cathodes(-) which face ROWS.
//  i.e. that current flows from COLUMNS to ROWS.
// This implementation configures COLS as Input (Pull Up),
// and ROWS as Output (set low when scanned).
pub unsafe fn keyboard_matrix_init() {
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_GPIOA, ENABLE);
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_GPIOB, ENABLE);
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_GPIOC, ENABLE);

    // Rows
    for i in 0u8..KEYBOARD_MATRIX_ROW_COUNT as u8 {
        init_row(keyboard_matrix_rows[i as usize]);
        keyboard_gpio_set(keyboard_matrix_rows[i as usize]);
    }

    // Cols
    for i in 0u8..KEYBOARD_MATRIX_COL_COUNT as u8 {
        init_column(keyboard_matrix_cols[i as usize]);
    }
}

// C: col_to_row.c: keyboard_matrix_scan_column_for_row
pub unsafe fn keyboard_matrix_scan_column_for_row(
    index: KeyboardMatrixCoordinate,
    scan_buf: *mut bool,
) {
    let row_index = index.row;
    let column_index = index.column;
    let col = keyboard_matrix_cols[column_index as usize];

    let keymap_index = keymap_indices[row_index as usize][column_index as usize];
    if keymap_index >= 0 {
        *scan_buf.add(keymap_index as usize) = keyboard_gpio_is_reset(col);
    }
}

// C: col_to_row.c: keyboard_matrix_scan_row
pub unsafe fn keyboard_matrix_scan_row(row_index: u8, scan_buf: *mut bool) {
    let row = keyboard_matrix_rows[row_index as usize];

    keyboard_gpio_reset(row);
    Delay_Us(5);

    for column_index in 0u8..KEYBOARD_MATRIX_COL_COUNT as u8 {
        let index = KeyboardMatrixCoordinate {
            row: row_index,
            column: column_index,
        };
        keyboard_matrix_scan_column_for_row(index, scan_buf);
    }

    keyboard_gpio_set(row);
}

// C: col_to_row.c: keyboard_matrix_scan_raw
pub unsafe fn keyboard_matrix_scan_raw(scan_buf: *mut bool) {
    for row_index in 0u8..KEYBOARD_MATRIX_ROW_COUNT as u8 {
        keyboard_matrix_scan_row(row_index, scan_buf);
    }
}

// C: col_to_row.c: keyboard_matrix_is_sw_1_1_pressed
pub unsafe fn keyboard_matrix_is_sw_1_1_pressed() -> bool {
    let col = keyboard_matrix_cols[0];
    let row = keyboard_matrix_rows[0];
    keyboard_gpio_reset(row);
    Delay_Us(5);
    keyboard_gpio_is_reset(col)
}

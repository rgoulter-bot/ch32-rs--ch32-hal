//! keyboard.c: top-level keyboard init.
#![allow(non_snake_case)]

use crate::generated::*;
use crate::sdk::*;
use crate::smart_keymap::*;

// C: keyboard.c: keyboard_reset_to_bootloader
// (`extern "C"` so it can be registered as a `KeymapCallbackFn`.)
pub unsafe extern "C" fn keyboard_reset_to_bootloader() {
    SystemReset_StartMode(Start_Mode_BOOT);
    NVIC_SystemReset();
}

// C: keyboard.c: keyboard_init
pub unsafe fn keyboard_init() {
    crate::keyboard_matrix::keyboard_matrix_init();

    if crate::keyboard_matrix::keyboard_matrix_is_sw_1_1_pressed() {
        keyboard_reset_to_bootloader();
    }

    keymap_register_callback(KEYMAP_CALLBACK_BOOTLOADER, Some(keyboard_reset_to_bootloader));

    // C: `#ifdef KEYBOARD_DISABLE_SWD`
    if KEYBOARD_DISABLE_SWD {
        // Disable SWD
        RCC_APB2PeriphClockCmd(RCC_APB2Periph_AFIO, ENABLE);
        GPIO_PinRemapConfig(GPIO_Remap_SWJ_Disable, ENABLE);
    }

    // C: `#ifdef KEYBOARD_LED_ENABLED`
    if KEYBOARD_LED_ENABLED {
        crate::keyboard_led::keyboard_led_init();
    }

    // C: `#ifdef KEYBOARD_SPLIT`
    if KEYBOARD_SPLIT_ENABLED {
        crate::keyboard_split::keyboard_split_init();
    }
}

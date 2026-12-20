//! keyboard_led.c: board LED blink. Enabled for this board
//! (KEYBOARD_LED_ENABLED); the `#ifdef KEYBOARD_LED_ENABLED` gating is
//! expressed via that const at the call sites.
#![allow(non_snake_case)]

use crate::generated::*;
use crate::sdk::*;

// C: keyboard_led.c: keyboard_led_timer, keyboard_led_state
static mut keyboard_led_timer: u16 = 0;
static mut keyboard_led_state: u8 = 0;

// C: keyboard_led.c: keyboard_led_init
pub unsafe fn keyboard_led_init() {
    let gpio_init_structure = GPIO_InitTypeDef {
        GPIO_Pin: KEYBOARD_LED_PIN,
        GPIO_Speed: GPIO_Speed_50MHz,
        GPIO_Mode: GPIO_Mode_Out_PP,
    };
    GPIO_Init(KEYBOARD_LED_PORT, &gpio_init_structure);
}

// C: keyboard_led.c: keyboard_led_tick
pub unsafe fn keyboard_led_tick() {
    // Toggle the LED every 1000 ticks
    keyboard_led_timer += 1;
    if keyboard_led_timer > 1000 {
        keyboard_led_timer = 0;
        keyboard_led_state = 1 - keyboard_led_state;

        GPIO_WriteBit(KEYBOARD_LED_PORT, KEYBOARD_LED_PIN, keyboard_led_state);
    }
}

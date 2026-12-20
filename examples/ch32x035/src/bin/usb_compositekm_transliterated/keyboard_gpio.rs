//! keyboard_gpio.c: port/pin wrapper over the SDK GPIO functions.
#![allow(non_snake_case, non_camel_case_types)]

use ch32_hal::pac;
use ch32_hal::pac::{GPIOA, GPIOB, GPIOC};

use crate::sdk::*;

// C: keyboard_gpio.h: keyboard_gpio_t
#[repr(C)]
#[derive(Copy, Clone)]
pub struct KeyboardGpio {
    pub port: u8,
    pub pin: u8,
}

// C: keyboard_gpio.c: GPIO_PORTS
pub static GPIO_PORTS: [pac::gpio::Gpio; 3] = [GPIOA, GPIOB, GPIOC];

// C: keyboard_gpio.c: ch32x_gpio_t
pub struct Ch32xGpio {
    pub port: pac::gpio::Gpio,
    pub pin: u32,
}

// C: keyboard_gpio.c: to_ch32x_gpio
pub unsafe fn to_ch32x_gpio(gpio_source: KeyboardGpio) -> Ch32xGpio {
    Ch32xGpio {
        port: GPIO_PORTS[gpio_source.port as usize],
        pin: 1 << gpio_source.pin,
    }
}

// C: keyboard_gpio.c: keyboard_gpio_configure_ipu
pub unsafe fn keyboard_gpio_configure_ipu(gpio_source: KeyboardGpio) {
    let gpio = to_ch32x_gpio(gpio_source);
    let gpio_init_value = GPIO_InitTypeDef {
        GPIO_Pin: gpio.pin,
        GPIO_Mode: GPIO_Mode_IPU,
        GPIO_Speed: GPIO_Speed_50MHz,
    };
    GPIO_Init(gpio.port, &gpio_init_value);
}

// C: keyboard_gpio.c: keyboard_gpio_configure_output
pub unsafe fn keyboard_gpio_configure_output(gpio_source: KeyboardGpio) {
    let gpio = to_ch32x_gpio(gpio_source);
    let gpio_init_value = GPIO_InitTypeDef {
        GPIO_Pin: gpio.pin,
        GPIO_Mode: GPIO_Mode_Out_PP,
        GPIO_Speed: GPIO_Speed_50MHz,
    };
    GPIO_Init(gpio.port, &gpio_init_value);
}

// C: keyboard_gpio.c: keyboard_gpio_set
pub unsafe fn keyboard_gpio_set(gpio_source: KeyboardGpio) {
    let gpio = to_ch32x_gpio(gpio_source);
    GPIO_SetBits(gpio.port, gpio.pin);
}

// C: keyboard_gpio.c: keyboard_gpio_reset
pub unsafe fn keyboard_gpio_reset(gpio_source: KeyboardGpio) {
    let gpio = to_ch32x_gpio(gpio_source);
    GPIO_ResetBits(gpio.port, gpio.pin);
}

// C: keyboard_gpio.c: keyboard_gpio_is_set
// (Unused by the call graph, as in the C build; kept to mirror the file.)
#[allow(dead_code)]
pub unsafe fn keyboard_gpio_is_set(gpio_source: KeyboardGpio) -> bool {
    let gpio = to_ch32x_gpio(gpio_source);
    GPIO_ReadInputDataBit(gpio.port, gpio.pin) == Bit_SET
}

// C: keyboard_gpio.c: keyboard_gpio_is_reset
pub unsafe fn keyboard_gpio_is_reset(gpio_source: KeyboardGpio) -> bool {
    let gpio = to_ch32x_gpio(gpio_source);
    GPIO_ReadInputDataBit(gpio.port, gpio.pin) == Bit_RESET
}

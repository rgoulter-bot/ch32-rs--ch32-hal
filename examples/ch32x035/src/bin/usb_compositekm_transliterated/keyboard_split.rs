//! keyboard_split.c: split-keyboard USART link.
//!
//! Disabled for this board (generated::KEYBOARD_SPLIT_ENABLED == false): the C
//! build generates no keyboard_split.h here, so there is no USART/DMA/pin
//! assignment to transliterate against. The portable logic is real; every
//! register touch is marked `// STUB:`.
#![allow(non_snake_case)]

use crate::keyboard_split_rx_dma::keyboard_split_init_rx;
use crate::keyboard_split_tx_dma::keyboard_split_init_tx;

// C: keyboard_split.c: keyboard_split_init
pub unsafe fn keyboard_split_init() {
    // STUB: KEYBOARD_SPLIT_USART_RCC_APB_CLOCKCMD + GPIO config for TX (AF_PP)
    // and RX (IN_FLOATING) + USART_Init (115200 8N1) + USART_Cmd(ENABLE).
    // Needs the generated KEYBOARD_SPLIT_* consts (no split section in the
    // ch32x-48 board config, and the nickel defaults would clash with matrix
    // rows A2/A3).
    keyboard_split_init_rx();
    keyboard_split_init_tx();
}

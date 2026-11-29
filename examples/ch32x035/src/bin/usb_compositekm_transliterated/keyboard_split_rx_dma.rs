//! keyboard_split_rx_dma.c: split-keyboard USART RX over DMA.
#![allow(non_snake_case)]

use core::ptr::addr_of_mut;

use crate::smart_keymap::*;

// C: keyboard_split_rx_dma.c: RX_BUFFER_SIZE
pub const RX_BUFFER_SIZE: usize = 16;

// C: keyboard_split_rx_dma.c: msg_buffer
static mut msg_buffer: [u8; MESSAGE_BUFFER_LEN] = [0; MESSAGE_BUFFER_LEN];

// C: keyboard_split_rx_dma.c: rx_buffers
pub struct RxBuffers {
    pub current_buffer: u8,
    pub rx_buffer: [[u8; RX_BUFFER_SIZE]; 2],
}
static mut rx_buffers: RxBuffers = RxBuffers {
    current_buffer: 0,
    rx_buffer: [[0; RX_BUFFER_SIZE]; 2],
};

// C: keyboard_split_rx_dma.c: keymap_split_receive_bytes
// (Only reachable from the split IRQ handlers, which have no vector while
// split is disabled.)
#[allow(dead_code)]
pub unsafe fn keymap_split_receive_bytes(buf: *mut u8, len: u16) {
    let mut ev = KeymapInputEvent {
        event_type: KeymapInputEventType::KeymapEventPress,
        value: 0,
    };
    for i in 0u16..len {
        let recv_byte = *buf.add(i as usize);
        let received_event = keymap_message_buffer_receive_byte(
            (&raw mut msg_buffer) as *mut _,
            recv_byte,
            &raw mut ev,
        );

        if received_event {
            keymap_register_input_event(ev);
        }
    }
}

// C: keyboard_split_rx_dma.c: KEYBOARD_SPLIT_USART_IRQ_HANDLER
// (No interrupt vector while split is disabled.)
#[allow(dead_code)]
pub unsafe fn keyboard_split_usart_irq_handler() {
    // STUB: gated on `USART_GetITStatus(KEYBOARD_SPLIT_USART, USART_IT_IDLE)`.
    // STUB: rx_len from `(RX_BUFFER_SIZE - KEYBOARD_SPLIT_RX_DMA->CNTR)`.
    let rx_len: u16 = 0;
    let old_buffer = rx_buffers.current_buffer;

    // C: `rx_buffers.current_buffer = !old_buffer;` (`!` is logical not)
    rx_buffers.current_buffer = (old_buffer == 0) as u8;

    // STUB: DMA_Cmd(DISABLE); DMA_SetCurrDataCounter(RX_BUFFER_SIZE);
    // MADDR switch to rx_buffer[current]; DMA_Cmd(ENABLE);
    // USART_ReceiveData (clear IDLE flag).

    // Process received data
    keymap_split_receive_bytes(
        addr_of_mut!(rx_buffers.rx_buffer[old_buffer as usize]) as *mut u8,
        rx_len,
    );
}

// C: keyboard_split_rx_dma.c: KEYBOARD_SPLIT_RX_DMA_IRQ_HANDLER
// (No interrupt vector while split is disabled.)
#[allow(dead_code)]
pub unsafe fn keyboard_split_rx_dma_irq_handler() {
    // STUB: gated on `DMA_GetITStatus(KEYBOARD_SPLIT_RX_TC_FLAG)`.
    let rx_len: u16 = RX_BUFFER_SIZE as u16;
    let old_buffer = rx_buffers.current_buffer;

    // C: `rx_buffers.current_buffer = !old_buffer;` (`!` is logical not)
    rx_buffers.current_buffer = (old_buffer == 0) as u8;

    // STUB: DMA_Cmd(DISABLE); DMA_SetCurrDataCounter(RX_BUFFER_SIZE);
    // MADDR switch to rx_buffer[current]; DMA_Cmd(ENABLE).

    // Process received data
    keymap_split_receive_bytes(
        addr_of_mut!(rx_buffers.rx_buffer[old_buffer as usize]) as *mut u8,
        rx_len,
    );

    // STUB: DMA_ClearITPendingBit(KEYBOARD_SPLIT_RX_TC_FLAG).
}

// C: keyboard_split_rx_dma.c: keyboard_split_init_rx
pub unsafe fn keyboard_split_init_rx() {
    // STUB: RCC_AHBPeriphClockCmd(DMA1) + DMA_DeInit/Init/ITConfig for USART RX
    // + NVIC for the RX DMA channel + USART_ITConfig(IDLE) + NVIC for the
    // USART + DMA_Cmd(ENABLE) + USART_DMACmd(Rx, ENABLE).
    // Needs the generated KEYBOARD_SPLIT_* consts (absent: split disabled).
}

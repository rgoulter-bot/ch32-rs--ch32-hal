//! keyboard_split_tx_dma.c: split-keyboard USART TX over DMA.
#![allow(non_snake_case)]

use core::ptr::addr_of_mut;

use crate::sdk::{__disable_irq, __enable_irq};
use crate::smart_keymap::*;

// C: keyboard_split_tx_dma.c: TX_QUEUE_SIZE (must be a power of 2)
pub const TX_QUEUE_SIZE: usize = 16;

// C: keyboard_split_tx_dma.c: tx_event_queue / tx_queue_head / tx_queue_tail
static mut tx_event_queue: [KeymapInputEvent; TX_QUEUE_SIZE] = [KeymapInputEvent {
    event_type: KeymapInputEventType::KeymapEventPress,
    value: 0,
}; TX_QUEUE_SIZE];
static mut tx_queue_head: u8 = 0; // Index to write next event
static mut tx_queue_tail: u8 = 0; // Index to read next event for TX

// C: keyboard_split_tx_dma.c: transmit_dma_buffer
static mut transmit_dma_buffer: [u32; MESSAGE_BUFFER_LEN / 4] = [0; MESSAGE_BUFFER_LEN / 4];

// C: keyboard_split_tx_dma.c: uart_tx_busy
static mut uart_tx_busy: bool = false;

// C: keyboard_split_tx_dma.c: KEYBOARD_SPLIT_TX_DMA_IRQ_HANDLER
// (No interrupt vector while split is disabled.)
#[allow(dead_code)]
pub unsafe fn keyboard_split_tx_dma_irq_handler() {
    // STUB: gated on `DMA_GetITStatus(KEYBOARD_SPLIT_TX_TC_FLAG)`.
    // STUB: DMA_ClearITPendingBit(KEYBOARD_SPLIT_TX_TC_FLAG).

    // Check if there are more events in the queue
    if tx_queue_head != tx_queue_tail {
        // Dequeue the next event
        let event_to_send = tx_event_queue[tx_queue_tail as usize];
        tx_queue_tail = (tx_queue_tail + 1) & (TX_QUEUE_SIZE as u8 - 1);

        keymap_serialize_event(
            addr_of_mut!(transmit_dma_buffer) as *mut u8,
            event_to_send,
        );

        // STUB: DMA_Cmd(DISABLE); DMA_SetCurrDataCounter(MESSAGE_BUFFER_LEN);
        // DMA_Cmd(ENABLE).

        uart_tx_busy = true;
    } else {
        uart_tx_busy = false;
    }
}

// C: keyboard_split_tx_dma.c: keyboard_split_init_tx
pub unsafe fn keyboard_split_init_tx() {
    // STUB: RCC_AHBPeriphClockCmd(DMA1) + DMA_DeInit/Init for USART TX
    // + DMA_ITConfig(TX TC) + NVIC for the TX DMA channel
    // + USART_DMACmd(Tx, ENABLE).
    // Needs the generated KEYBOARD_SPLIT_* consts (absent: split disabled).
}

// C: keyboard_split_tx_dma.c: keyboard_split_write
pub unsafe fn keyboard_split_write(ev: KeymapInputEvent) -> i32 {
    let next_head = (tx_queue_head + 1) & (TX_QUEUE_SIZE as u8 - 1);

    // Check if the queue is full
    if next_head == tx_queue_tail {
        // Queue is full, drop the event (or handle error differently)
        crate::printf!(
            "WARN: TX Queue Full! Dropping event {{t={}, v={}}}\r\n",
            ev.event_type as u32,
            ev.value
        );
        return -1;
    }

    // Add the event to the queue
    tx_event_queue[tx_queue_head as usize] = ev;
    tx_queue_head = next_head; // Move head index

    // --- Critical Section Start ---
    __disable_irq();

    // If UART TX was idle, start the transmission process
    if !uart_tx_busy {
        if tx_queue_head != tx_queue_tail {
            uart_tx_busy = true; // Mark as busy *before* starting DMA

            // Dequeue the next event
            let event_to_send = tx_event_queue[tx_queue_tail as usize];
            tx_queue_tail = (tx_queue_tail + 1) & (TX_QUEUE_SIZE as u8 - 1);

            // Serialize the event into the DMA buffer
            keymap_serialize_event(
                addr_of_mut!(transmit_dma_buffer) as *mut u8,
                event_to_send,
            );

            // STUB: DMA_Cmd(DISABLE); DMA_SetCurrDataCounter(MESSAGE_BUFFER_LEN);
            // KEYBOARD_SPLIT_TX_DMA->MADDR = transmit_dma_buffer;
            // DMA_Cmd(ENABLE).
        }
    }

    // --- Critical Section End ---
    __enable_irq();

    0
}

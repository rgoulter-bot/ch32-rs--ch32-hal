//! ch32x035_it.c: exception handlers. The C `__attribute__((interrupt()))`
//! symbols are bound through qingke-rt's handler names.
#![allow(non_snake_case)]

use crate::ch32x035_usbfs_device::USBFS_IRQHandler;
use crate::usbd_composite_km::TIM3_IRQHandler;

pub unsafe fn NMI_Handler() {
    loop {}
}

pub unsafe fn HardFault_Handler() {
    loop {}
}

// qingke-rt vector bindings for the C IRQ_Handler names.
#[qingke_rt::interrupt]
fn NonMaskableInt() {
    unsafe { NMI_Handler() }
}

#[qingke_rt::interrupt]
fn TIM3() {
    unsafe { TIM3_IRQHandler() }
}

#[qingke_rt::interrupt]
fn USBFS() {
    unsafe { USBFS_IRQHandler() }
}

// qingke-rt routes all synchronous exceptions to this symbol; it stands in
// for the C HardFault_Handler.
#[unsafe(no_mangle)]
extern "C" fn ExceptionHandler() {
    unsafe { HardFault_Handler() }
}

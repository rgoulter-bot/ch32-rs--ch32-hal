//! system_ch32x035.c: SystemInit / SystemCoreClockUpdate, with
//! SetSysClockTo48_HSI (the only variant selected in the C source) done by
//! ch32_hal::rcc::init.
#![allow(non_snake_case, non_upper_case_globals, dead_code)]

use core::ptr::{addr_of_mut, write_volatile};

use ch32_hal::pac::rcc::vals::{Hpre, Mco};
use ch32_hal::pac::RCC;
use ch32_hal::rcc;

pub const HSI_VALUE: u32 = 48_000_000;

pub static mut SystemCoreClock: u32 = HSI_VALUE;

pub unsafe fn SystemInit() {
    RCC.ctlr().modify(|w| w.set_hsion(true));
    // The SDK's `|= 0x50` then `&= 0xF8FF_FF5F` only touch HPRE (bits 4..7,
    // left as 0b0101 = DIV6) and MCO (bits 24..26, cleared); one write gives the same result.
    RCC.cfgr0().modify(|w| {
        w.set_hpre(Hpre::DIV6);
        w.set_mco(Mco::NOCLK);
    });
    // HSION, flash latency 2, then HPRE = DIV1; also fills rcc::clocks().
    rcc::init(rcc::Config::SYSCLK_FREQ_48MHZ_HSI);
}

pub unsafe fn SystemCoreClockUpdate() {
    write_volatile(addr_of_mut!(SystemCoreClock), rcc::clocks().hclk.0);
}

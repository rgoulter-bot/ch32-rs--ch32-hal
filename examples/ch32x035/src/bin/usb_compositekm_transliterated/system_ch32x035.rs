//! system_ch32x035.c: SystemInit / SystemCoreClockUpdate / SetSysClockTo48_HSI.
//! (SYSCLK_FREQ_48MHz_HSI variant, the only one selected in the C source.)
#![allow(non_snake_case, non_upper_case_globals, dead_code)]

use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};

use ch32_hal::pac::{FLASH, RCC};
use ch32_hal::pac::{flash::regs::Actlr, rcc::regs::{Cfgr0, Ctlr}};

pub const HSI_VALUE: u32 = 48_000_000;
const RCC_HPRE: u32 = 0x0000_00F0;
const RCC_HPRE_DIV1: u32 = 0x0000_0000;
const FLASH_ACTLR_LATENCY: u32 = 0x0000_0003;
const FLASH_ACTLR_LATENCY_2: u32 = 0x0000_0002;

pub static mut SystemCoreClock: u32 = HSI_VALUE;

pub static AHBPrescTable: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 1, 2, 3, 4, 5, 6, 7, 8];

pub unsafe fn SystemInit() {
    RCC.ctlr().write_value(Ctlr(RCC.ctlr().read().0 | 0x0000_0001));
    RCC.cfgr0().write_value(Cfgr0(RCC.cfgr0().read().0 | 0x0000_0050));
    RCC.cfgr0().write_value(Cfgr0(RCC.cfgr0().read().0 & 0xF8FF_FF5F));
    SetSysClock();
}

pub unsafe fn SystemCoreClockUpdate() {
    write_volatile(addr_of_mut!(SystemCoreClock), HSI_VALUE);
    let tmp = AHBPrescTable[((RCC.cfgr0().read().0 & RCC_HPRE) >> 4) as usize] as u32;

    if ((RCC.cfgr0().read().0 & RCC_HPRE) >> 4) < 8 {
        let v = read_volatile(addr_of!(SystemCoreClock)) / tmp;
        write_volatile(addr_of_mut!(SystemCoreClock), v);
    } else {
        let v = read_volatile(addr_of!(SystemCoreClock)) >> tmp;
        write_volatile(addr_of_mut!(SystemCoreClock), v);
    }
}

unsafe fn SetSysClock() {
    SetSysClockTo48_HSI();
}

unsafe fn SetSysClockTo48_HSI() {
    /* Flash 2 wait state */
    FLASH.actlr().write_value(Actlr(FLASH.actlr().read().0 & !FLASH_ACTLR_LATENCY));
    FLASH.actlr().write_value(Actlr(FLASH.actlr().read().0 | FLASH_ACTLR_LATENCY_2));

    /* HCLK = SYSCLK = APB1 */
    RCC.cfgr0().write_value(Cfgr0(RCC.cfgr0().read().0 & 0xFFFF_FF0F));
    RCC.cfgr0().write_value(Cfgr0(RCC.cfgr0().read().0 | RCC_HPRE_DIV1));
}

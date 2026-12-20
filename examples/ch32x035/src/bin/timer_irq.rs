#![no_std]
#![no_main]
#![feature(type_alias_impl_trait)]
#![feature(impl_trait_in_assoc_type)]

use ch32_hal as hal;
use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer};
use hal::gpio::{Level, Output};
use hal::pac::{Interrupt, RCC, TIM3};
use hal::peripherals::PB12;
use hal::{println, Peri};
use qingke_rt::interrupt;

static TIMER_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

#[interrupt]
fn TIM3() {
    TIM3.intfr().write_value(hal::pac::timer::regs::Intfr(!1));
    TIMER_SIGNAL.signal(());
}

#[embassy_executor::task]
async fn blink(pin: Peri<'static, PB12>) {
    let mut led = Output::new(pin, Level::Low, Default::default());

    loop {
        TIMER_SIGNAL.wait().await;
        led.toggle();
    }
}

#[embassy_executor::main(entry = "qingke_rt::entry")]
async fn main(spawner: Spawner) -> ! {
    hal::debug::SDIPrint::enable();
    let p = hal::init(Default::default());

    // GPIO
    spawner.spawn(blink(p.PB12).unwrap());

    // Setup TIM3 for 2Hz update frequency
    // 1. Enable TIM3 clock
    // NOTE: This is for ch32x0 series. Other series might have different RCC registers.
    RCC.apb1pcenr().modify(|w| w.set_tim3en(true));

    // 2. Set prescaler and auto-reload for 2 Hz
    // System clock is 48MHz by default.
    // 48_000_000 / (47999 + 1) / (499 + 1) = 2 Hz => 0.5s period
    let regs = TIM3;
    regs.psc().write_value(47999);
    regs.atrlr().write_value(499);
    regs.swevgr().write(|w| w.set_ug(true));
    regs.intfr().write_value(hal::pac::timer::regs::Intfr(!1));

    // 3. Enable update interrupt
    regs.dmaintenr().modify(|w| w.set_uie(true));

    // 4. Enable TIM3 interrupt in PFIC
    unsafe {
        qingke::pfic::enable_interrupt(Interrupt::TIM3 as u8);
    }

    // 5. Enable timer
    regs.ctlr1().modify(|w| w.set_cen(true));

    // The executor will sleep when no tasks are ready to run.
    // We can just loop here to keep main alive.
    loop {
        Timer::after(Duration::from_secs(60)).await;
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    println!("panic: {:?}", _info);
    loop {}
}

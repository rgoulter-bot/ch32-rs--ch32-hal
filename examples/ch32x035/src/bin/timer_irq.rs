#![no_std]
#![no_main]
#![feature(type_alias_impl_trait)]
#![feature(impl_trait_in_assoc_type)]

use ch32_hal as hal;
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, Timer};
use hal::{
    gpio::{AnyPin, Level, Output, Pin},
    println,
};
use qingke_rt::interrupt;

static TIMER_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

#[interrupt]
fn TIM3() {
    // Signal the blinker task
    TIMER_SIGNAL.signal(());
    // Clear the interrupt flag
    unsafe {
        let regs = hal::pac::Peripherals::steal().TIM3.regs_gp16();
        regs.statr().modify(|w| w.set_uif(false));
    }
}

#[embassy_executor::task]
async fn blink(pin: AnyPin) {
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
    spawner.spawn(blink(p.PB12.degrade())).unwrap();

    // Setup TIM3 for 2Hz update frequency
    // 1. Enable TIM3 clock
    // NOTE: This is for ch32x0 series. Other series might have different RCC registers.
    unsafe {
        let rcc = &*hal::pac::RCC::ptr();
        rcc.apb1pcenr().modify(|w| w.set_tim3en(true));
    }

    let tim3 = p.TIM3;

    // 2. Set prescaler and auto-reload for 2 Hz
    // System clock is 48MHz by default.
    // 48_000_000 / (47999 + 1) / (499 + 1) = 2 Hz => 0.5s period
    let regs = tim3.regs_gp16();
    regs.psc().write(|w| w.set_psc(47999));
    regs.arr().write(|w| w.set_arr(499));

    // 3. Enable update interrupt
    regs.dier().modify(|w| w.set_uie(true));

    // 4. Enable TIM3 interrupt in PFIC
    unsafe {
        qingke::pfic::PFIC::unmask(hal::pac::Interrupt::TIM3);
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

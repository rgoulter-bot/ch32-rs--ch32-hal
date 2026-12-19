//! Transliteration of main.c (CH32X035 USB composite keyboard + mouse).
#![no_std]
#![no_main]
#![allow(non_snake_case, non_upper_case_globals)]

use core::ptr::{addr_of, addr_of_mut, copy_nonoverlapping, read_volatile};

use ch32_hal as _;
use panic_halt as _;

#[macro_use]
mod sdk;
mod report_policy;
mod transfer;
use report_policy::ReportPolicy;
mod ch32x035_it;
mod ch32x035_usbfs_device;
mod debounce;
mod generated;
mod keyboard;
mod keyboard_gpio;
mod keyboard_led;
mod keyboard_matrix;
mod keyboard_split;
mod keyboard_split_rx_dma;
mod keyboard_split_tx_dma;
mod matrix_col_to_row;
mod matrix_coordinate;
mod matrix_row_to_col;
mod smart_keymap;
mod system_ch32x035;
mod usb_desc;
mod usbd_composite_km;

use ch32x035_usbfs_device::*;
use sdk::*;
use system_ch32x035::*;
use usbd_composite_km::*;


struct ReportSender<const N: usize> {
    submitted: [u8; N],
    endpoint: u8,
    transfer: transfer::Transfer,
    policy: ReportPolicy,
}

impl<const N: usize> ReportSender<N> {
    fn new(endpoint: u8, policy: ReportPolicy) -> Self {
        Self { submitted: [0; N], endpoint, policy, transfer: transfer::Transfer::default() }
    }

    // Buffers are shared with TIM3. Keep volatile comparisons and avoid
    // borrowing the underlying arrays across an interrupt.
    unsafe fn poll(
        &mut self,
        current: *mut [u8; N],
        previous: *mut [u8; N],
    ) {
        // Snapshot, arm and acknowledge one endpoint without USBFS or TIM3
        // interrupting the foreground halfway through the operation.
        critical_section::with(|_| {
            if read_volatile(addr_of!(USBFS_DevEnumStatus)) == 0 {
                return;
            }
            let source = current;
            let current = current.cast::<u8>();
            let previous = previous.cast::<u8>();
            if !self.transfer.needs_poll(|| self.policy.should_send(memcmp(current, previous, N) != 0, || {
                memcmp(current, [0; N].as_ptr(), N) != 0
            }))
            {
                return;
            }
            let endpoint = self.endpoint;
            if self.transfer.poll(
                || {
                    self.submitted = read_volatile(source);
                    USBFS_Endp_DataUp(endpoint, self.submitted.as_mut_ptr(), N as u16, DEF_UEP_CPY_LOAD) == 0
                },
                || read_volatile(addr_of!(USBFS_Endp_Busy[endpoint as usize])) != 0,
            ) {
                // Preserve the existing foreground/TIM3 handoff. Busy-clear alone
                // cannot distinguish bus reset from normal completion.
                copy_nonoverlapping(self.submitted.as_ptr(), previous, N);
            }
        });
    }
}

// The C startup code calls SystemInit() before main().
#[qingke_rt::entry]
fn entry() -> ! {
    unsafe {
        SystemInit();
        main()
    }
}

unsafe fn main() -> ! {
    NVIC_PriorityGroupConfig(NVIC_PriorityGroup_1);
    SystemCoreClockUpdate();
    Delay_Init();
    USART_Printf_Init(115200);
    printf!("SystemClk:{}\r\n", read_volatile(addr_of!(SystemCoreClock)));
    printf!("ChipID:{:08x}\r\n", DBGMCU_GetCHIPID());

    /* Initialize GPIO for keyboard scan */
    KB_Scan_Init();
    KB_Sleep_Wakeup_Cfg();
    printf!("KB Scan Init OK!\r\n");

    /* Initialize timer for Keyboard and mouse scan timing */
    TIM3_Init(47999, 0);
    printf!("TIM3 Init OK!\r\n");

    /* Usb Init */
    USBFS_RCC_Init();
    USBFS_Device_Init(ENABLE, PWR_VDD_SupplyVoltage());
    USB_Sleep_Wakeup_CFG();
    let mut kb = ReportSender::new(DEF_UEP1, ReportPolicy::OnChange);
    let mut mouse = ReportSender::new(DEF_UEP2, ReportPolicy::RepeatNonzero);
    let mut consumer = ReportSender::new(DEF_UEP3, ReportPolicy::OnChange);
    loop {
        if read_volatile(addr_of!(USBFS_DevEnumStatus)) != 0 {
            kb.poll(addr_of_mut!(CURRENT.keyboard), addr_of_mut!(ACKNOWLEDGED.keyboard));
            mouse.poll(addr_of_mut!(CURRENT.mouse), addr_of_mut!(ACKNOWLEDGED.mouse));
            consumer.poll(addr_of_mut!(CURRENT.consumer), addr_of_mut!(ACKNOWLEDGED.consumer));

            /* Handle keyboard lighting */
            KB_LED_Handle();
        }
    }
}

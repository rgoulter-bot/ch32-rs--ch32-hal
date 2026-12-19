//! Transliteration of main.c (CH32X035 USB composite keyboard + mouse).
#![no_std]
#![no_main]
#![allow(non_snake_case, non_upper_case_globals)]

use core::ptr::{addr_of, addr_of_mut, copy_nonoverlapping, read_volatile};

use ch32_hal as _;
use panic_halt as _;

#[macro_use]
mod sdk;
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
use smart_keymap::KEYMAP_HID_REPORT_CONSUMER_LEN;
use system_ch32x035::*;
use usbd_composite_km::*;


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
    let mut sending_kb = false;
    let mut sending_mouse = false;
    let mut sending_consumer = false;
    loop {
        if read_volatile(addr_of!(USBFS_DevEnumStatus)) != 0 {
            let kb = addr_of_mut!(KB_Data_Pack) as *mut u8;
            let prev_kb = addr_of_mut!(PREV_KB_Data_Pack) as *mut u8;
            let mouse = addr_of_mut!(Mouse_Data_Pack) as *mut u8;
            let prev_mouse = addr_of_mut!(PREV_Mouse_Data_Pack) as *mut u8;
            let consumer = addr_of_mut!(Consumer_Data_Pack) as *mut u8;
            let prev_consumer = addr_of_mut!(PREV_Consumer_Data_Pack) as *mut u8;
            let zero_mouse: [u8; 4] = [0x00, 0x00, 0x00, 0x00];

            if memcmp(kb, prev_kb, 8) != 0 {
                if !sending_kb {
                    USBFS_Endp_DataUp(DEF_UEP1, kb, 8, DEF_UEP_CPY_LOAD);
                    sending_kb = true;
                } else if read_volatile(addr_of!(USBFS_Endp_Busy[DEF_UEP1 as usize])) == 0 {
                    copy_nonoverlapping(kb, prev_kb, 8);
                    sending_kb = false;
                }
            }

            if memcmp(mouse, prev_mouse, 4) != 0 || memcmp(mouse, zero_mouse.as_ptr(), 4) != 0 {
                if !sending_mouse {
                    USBFS_Endp_DataUp(DEF_UEP2, mouse, 4, DEF_UEP_CPY_LOAD);
                    sending_mouse = true;
                } else if read_volatile(addr_of!(USBFS_Endp_Busy[DEF_UEP2 as usize])) == 0 {
                    copy_nonoverlapping(mouse, prev_mouse, 4);
                    sending_mouse = false;
                }
            }

            if memcmp(consumer, prev_consumer, KEYMAP_HID_REPORT_CONSUMER_LEN) != 0 {
                if !sending_consumer {
                    USBFS_Endp_DataUp(
                        DEF_UEP3,
                        consumer,
                        KEYMAP_HID_REPORT_CONSUMER_LEN as u16,
                        DEF_UEP_CPY_LOAD,
                    );
                    sending_consumer = true;
                } else if read_volatile(addr_of!(USBFS_Endp_Busy[DEF_UEP3 as usize])) == 0 {
                    copy_nonoverlapping(consumer, prev_consumer, KEYMAP_HID_REPORT_CONSUMER_LEN);
                    sending_consumer = false;
                }
            }

            /* Handle keyboard lighting */
            KB_LED_Handle();
        }
    }
}

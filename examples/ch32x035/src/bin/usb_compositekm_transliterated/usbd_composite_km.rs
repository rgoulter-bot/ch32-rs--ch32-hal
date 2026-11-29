//! usbd_composite_km.c: USB keyboard and mouse processing.
#![allow(non_snake_case, non_upper_case_globals, dead_code)]

use core::ptr::{addr_of, addr_of_mut, copy_nonoverlapping, read_volatile, write_volatile};

use crate::ch32x035_usbfs_device::*;
use crate::printf;
use crate::smart_keymap::{
    KeymapHidMouseReport, KeymapHidReport, KEYMAP_HID_REPORT_CONSUMER_LEN,
};
use crate::sdk::*;
use crate::system_ch32x035::*;

/* Global Variable Definition */

/* Keyboard */
pub static mut KB_Scan_Done: u8 = 0x00;
pub static mut KB_Scan_Result: u16 = 1 << 0 | 1 << 1 | 1 << 3 | 1 << 11;
pub static mut KB_Scan_Last_Result: u16 = 1 << 0 | 1 << 1 | 1 << 3 | 1 << 11;
pub static mut hid_report: KeymapHidReport = KeymapHidReport {
    keyboard: [0; 8],
    custom: [0; 6],
    consumer: [0; KEYMAP_HID_REPORT_CONSUMER_LEN],
    mouse: KeymapHidMouseReport {
        pressed_buttons: 0,
        x: 0,
        y: 0,
        vertical_scroll: 0,
        horizontal_scroll: 0,
    },
};
pub static mut KB_Data_Pack: [u8; 8] = [0x00; 8];
pub static mut PREV_KB_Data_Pack: [u8; 8] = [0x00; 8];
pub static mut Consumer_Data_Pack: [u8; KEYMAP_HID_REPORT_CONSUMER_LEN] = [0x00; KEYMAP_HID_REPORT_CONSUMER_LEN];
pub static mut PREV_Consumer_Data_Pack: [u8; KEYMAP_HID_REPORT_CONSUMER_LEN] =
    [0x00; KEYMAP_HID_REPORT_CONSUMER_LEN];
pub static mut Mouse_Data_Pack: [u8; 4] = [0x00; 4];
pub static mut PREV_Mouse_Data_Pack: [u8; 4] = [0x00; 4];
pub static mut KB_LED_Last_Status: u8 = 0x00;
pub static mut KB_LED_Cur_Status: u8 = 0x00;

/* memcmp(), as used by the C */
pub unsafe fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    let mut i = 0;
    while i < n {
        let (x, y) = (read_volatile(a.add(i)), read_volatile(b.add(i)));
        if x != y {
            return x as i32 - y as i32;
        }
        i += 1;
    }
    0
}

/*********************************************************************
 * @fn      TIM3_Init
 */
pub unsafe fn TIM3_Init(arr: u16, psc: u16) {
    let mut TIM_TimeBaseStructure = TIM_TimeBaseInitTypeDef {
        TIM_Prescaler: 0,
        TIM_CounterMode: 0,
        TIM_Period: 0,
        TIM_ClockDivision: 0,
    };
    let mut NVIC_InitStructure = NVIC_InitTypeDef {
        NVIC_IRQChannel: 0,
        NVIC_IRQChannelPreemptionPriority: 0,
        NVIC_IRQChannelSubPriority: 0,
        NVIC_IRQChannelCmd: false,
    };

    /* Enable Timer3 Clock */
    RCC_APB1PeriphClockCmd(RCC_APB1Periph_TIM3, ENABLE);

    /* Initialize Timer3 */
    TIM_TimeBaseStructure.TIM_Period = arr;
    TIM_TimeBaseStructure.TIM_Prescaler = psc;
    TIM_TimeBaseStructure.TIM_ClockDivision = TIM_CKD_DIV1;
    TIM_TimeBaseStructure.TIM_CounterMode = TIM_CounterMode_Up;
    TIM_TimeBaseInit_TIM3(&TIM_TimeBaseStructure);

    TIM_ITConfig_TIM3(TIM_IT_Update, ENABLE);

    NVIC_InitStructure.NVIC_IRQChannel = TIM3_IRQn;
    NVIC_InitStructure.NVIC_IRQChannelPreemptionPriority = 1;
    NVIC_InitStructure.NVIC_IRQChannelSubPriority = 2;
    NVIC_InitStructure.NVIC_IRQChannelCmd = ENABLE;
    NVIC_Init(&NVIC_InitStructure);

    /* Enable Timer3 */
    TIM_Cmd_TIM3(ENABLE);
}

/*********************************************************************
 * @fn      TIM3_IRQHandler
 */
pub unsafe fn TIM3_IRQHandler() {
    if TIM_GetITStatus_TIM3(TIM_IT_Update) {
        /* Handle keyboard scan */
        KB_Scan();

        /* Handle keyboard scan data */
        KB_Scan_Handle();

        // C: `#ifdef KEYBOARD_LED_ENABLED keyboard_led_tick();` (enabled here)
        if crate::generated::KEYBOARD_LED_ENABLED {
            crate::keyboard_led::keyboard_led_tick();
        }

        if memcmp(addr_of!(KB_Data_Pack) as *const u8, addr_of!(PREV_KB_Data_Pack) as *const u8, 8) == 0
            && memcmp(
                addr_of!(Consumer_Data_Pack) as *const u8,
                addr_of!(PREV_Consumer_Data_Pack) as *const u8,
                KEYMAP_HID_REPORT_CONSUMER_LEN,
            ) == 0
            && memcmp(addr_of!(Mouse_Data_Pack) as *const u8, addr_of!(PREV_Mouse_Data_Pack) as *const u8, 4) == 0
        {
            crate::smart_keymap::keymap_tick(addr_of_mut!(hid_report));
            copy_nonoverlapping(
                addr_of!(hid_report.keyboard) as *const u8,
                addr_of_mut!(KB_Data_Pack) as *mut u8,
                8,
            );
            copy_nonoverlapping(
                addr_of!(hid_report.consumer) as *const u8,
                addr_of_mut!(Consumer_Data_Pack) as *mut u8,
                KEYMAP_HID_REPORT_CONSUMER_LEN,
            );
            Mouse_Data_Pack[0] = hid_report.mouse.pressed_buttons;
            Mouse_Data_Pack[1] = hid_report.mouse.x as u8;
            Mouse_Data_Pack[2] = hid_report.mouse.y as u8;
            Mouse_Data_Pack[3] = hid_report.mouse.vertical_scroll as u8;
        }

        /* Clear interrupt flag */
        TIM_ClearITPendingBit_TIM3(TIM_IT_Update);
    }
}

/*********************************************************************
 * @fn      KB_Scan_Init
 */
pub unsafe fn KB_Scan_Init() {
    crate::keyboard::keyboard_init();

    crate::smart_keymap::keymap_init();
}

/*********************************************************************
 * @fn      KB_Sleep_Wakeup_Cfg
 */
pub unsafe fn KB_Sleep_Wakeup_Cfg() {
    let mut EXTI_InitStructure = EXTI_InitTypeDef {
        EXTI_Line: 0,
        EXTI_Mode: 0,
        EXTI_Trigger: 0,
        EXTI_LineCmd: false,
    };

    /* Enable GPIOB clock */
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_AFIO, ENABLE);

    GPIO_EXTILineConfig(GPIO_PortSourceGPIOB, GPIO_PinSource0);
    EXTI_InitStructure.EXTI_Line = EXTI_Line0;
    EXTI_InitStructure.EXTI_Mode = EXTI_Mode_Event;
    EXTI_InitStructure.EXTI_Trigger = EXTI_Trigger_Falling;
    EXTI_InitStructure.EXTI_LineCmd = ENABLE;
    EXTI_Init(&EXTI_InitStructure);

    GPIO_EXTILineConfig(GPIO_PortSourceGPIOB, GPIO_PinSource1);
    EXTI_InitStructure.EXTI_Line = EXTI_Line1;
    EXTI_InitStructure.EXTI_Mode = EXTI_Mode_Event;
    EXTI_InitStructure.EXTI_Trigger = EXTI_Trigger_Falling;
    EXTI_InitStructure.EXTI_LineCmd = ENABLE;
    EXTI_Init(&EXTI_InitStructure);

    GPIO_EXTILineConfig(GPIO_PortSourceGPIOB, GPIO_PinSource3);
    EXTI_InitStructure.EXTI_Line = EXTI_Line3;
    EXTI_InitStructure.EXTI_Mode = EXTI_Mode_Event;
    EXTI_InitStructure.EXTI_Trigger = EXTI_Trigger_Falling;
    EXTI_InitStructure.EXTI_LineCmd = ENABLE;
    EXTI_Init(&EXTI_InitStructure);

    GPIO_EXTILineConfig(GPIO_PortSourceGPIOB, GPIO_PinSource11);
    EXTI_InitStructure.EXTI_Line = EXTI_Line11;
    EXTI_InitStructure.EXTI_Mode = EXTI_Mode_Event;
    EXTI_InitStructure.EXTI_Trigger = EXTI_Trigger_Falling;
    EXTI_InitStructure.EXTI_LineCmd = ENABLE;
    EXTI_Init(&EXTI_InitStructure);

    // EXTI->INTENR |= MR0 | MR1 | MR3 | MR11
    let intenr = ch32_hal::pac::EXTI.intenr();
    intenr.write_value(ch32_hal::pac::exti::regs::Intenr(
        intenr.read().0 | EXTI_INTENR_MR0 | EXTI_INTENR_MR1 | EXTI_INTENR_MR3 | EXTI_INTENR_MR11,
    ));
}

/*********************************************************************
 * @fn      KB_Scan
 */
pub unsafe fn KB_Scan() {
    crate::keyboard_matrix::keyboard_matrix_scan();
    write_volatile(addr_of_mut!(KB_Scan_Done), 1);
}

/*********************************************************************
 * @fn      KB_Scan_Handle
 */
pub unsafe fn KB_Scan_Handle() {}

/*********************************************************************
 * @fn      KB_LED_Handle
 */
pub unsafe fn KB_LED_Handle() {
    let cur = read_volatile(addr_of!(KB_LED_Cur_Status));
    let last = read_volatile(addr_of!(KB_LED_Last_Status));
    if cur != last {
        if (cur & 0x01) != (last & 0x01) {
            if cur & 0x01 != 0 {
                printf!("Turn on the NUM LED\r\n");
            } else {
                printf!("Turn off the NUM LED\r\n");
            }
        }
        if (cur & 0x02) != (last & 0x02) {
            if cur & 0x02 != 0 {
                printf!("Turn on the CAPS LED\r\n");
            } else {
                printf!("Turn off the CAPS LED\r\n");
            }
        }
        if (cur & 0x04) != (last & 0x04) {
            if cur & 0x04 != 0 {
                printf!("Turn on the SCROLL LED\r\n");
            } else {
                printf!("Turn off the SCROLL LED\r\n");
            }
        }
        write_volatile(addr_of_mut!(KB_LED_Last_Status), cur);
    }
}

/*********************************************************************
 * @fn      USB_Sleep_Wakeup_CFG
 */
pub unsafe fn USB_Sleep_Wakeup_CFG() {
    let mut EXTI_InitStructure = EXTI_InitTypeDef {
        EXTI_Line: 0,
        EXTI_Mode: 0,
        EXTI_Trigger: 0,
        EXTI_LineCmd: false,
    };

    EXTI_InitStructure.EXTI_Line = EXTI_Line28;
    EXTI_InitStructure.EXTI_Mode = EXTI_Mode_Event;
    EXTI_InitStructure.EXTI_Trigger = EXTI_Trigger_Rising;
    EXTI_InitStructure.EXTI_LineCmd = ENABLE;
    EXTI_Init(&EXTI_InitStructure);
}

/*********************************************************************
 * @fn      MCU_Sleep_Wakeup_Operate
 */
pub unsafe fn MCU_Sleep_Wakeup_Operate() {
    printf!("Sleep\r\n");
    __disable_irq();
    EXTI_ClearFlag(EXTI_Line0 | EXTI_Line1 | EXTI_Line3 | EXTI_Line11);
    EXTI_ClearFlag(EXTI_Line4 | EXTI_Line5 | EXTI_Line6 | EXTI_Line7);

    PWR_EnterSTOPMode(PWR_STOPEntry_WFE);
    SystemInit();
    SystemCoreClockUpdate();
    USBFS_RCC_Init();

    if EXTI_GetFlagStatus(EXTI_Line0 | EXTI_Line1 | EXTI_Line3 | EXTI_Line11) {
        EXTI_ClearFlag(EXTI_Line0 | EXTI_Line1 | EXTI_Line3 | EXTI_Line11);
        USBFS_Send_Resume();
    } else if EXTI_GetFlagStatus(EXTI_Line4 | EXTI_Line5 | EXTI_Line6 | EXTI_Line7) {
        EXTI_ClearFlag(EXTI_Line4 | EXTI_Line5 | EXTI_Line6 | EXTI_Line7);
        USBFS_Send_Resume();
    }
    __enable_irq();
    printf!("Wake\r\n");
}

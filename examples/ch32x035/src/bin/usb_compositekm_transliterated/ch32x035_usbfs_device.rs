//! ch32x035_usbfs_device.c / .h: USBFS device driver and interrupt handler.
//! USBFSD->X register accesses go through the PAC (`pac::usb::Usbd` over the
//! USBFS base). The PAC models UEPn_TX_LEN / UEPn_CTRL_H as 8-bit registers
//! while the C struct has them as 16-bit; DataUp keeps the C 16-bit pointer
//! casts, the rest use the PAC's 8-bit accessors.
#![allow(non_snake_case, non_upper_case_globals, dead_code)]

use core::ptr::{addr_of, addr_of_mut, copy_nonoverlapping, read_volatile, write_volatile};

use ch32_hal::pac;
use ch32_hal::pac::usb::regs::{
    UepCtrl, UepDma, UepMod, UdevCtrl, UsbBaseCtrl, UsbDevAd, UsbIntEn, UsbIntFg,
};
use ch32_hal::pac::usb::Usbd;
use ch32_hal::pac::{AFIO, GPIOC, USBFS};

use crate::sdk::*;
use crate::usb_desc::*;
use crate::usbd_composite_km::{KB_LED_Cur_Status, MCU_Sleep_Wakeup_Operate};

/* Macro Definition */
pub const DEF_UEP_IN: u8 = 0x80;
pub const DEF_UEP_OUT: u8 = 0x00;
pub const DEF_UEP_BUSY: u8 = 0x01;
pub const DEF_UEP_FREE: u8 = 0x00;
pub const DEF_UEP_NUM: usize = 0x08;
pub const DEF_UEP0: u8 = 0x00;
pub const DEF_UEP1: u8 = 0x01;
pub const DEF_UEP2: u8 = 0x02;
pub const DEF_UEP3: u8 = 0x03;
pub const DEF_UEP4: u8 = 0x04;
pub const DEF_UEP5: u8 = 0x05;
pub const DEF_UEP6: u8 = 0x06;
pub const DEF_UEP7: u8 = 0x07;

pub const USBFSD_UEP_RX_EN: u8 = 0x08;
pub const USBFSD_UEP_TX_EN: u8 = 0x04;
pub const USBFSD_UEP_BUF_MOD: u8 = 0x01;
pub const DEF_UEP_DMA_LOAD: u8 = 0;
pub const DEF_UEP_CPY_LOAD: u8 = 1;

pub const USB_IOEN: u32 = 0x0000_0080;
pub const USB_PHY_V33: u32 = 0x0000_0040;
pub const UDP_PUE_MASK: u32 = 0x0000_000C;
pub const UDP_PUE_DISABLE: u32 = 0x0000_0000;
pub const UDP_PUE_35UA: u32 = 0x0000_0004;
pub const UDP_PUE_10K: u32 = 0x0000_0008;
pub const UDP_PUE_1K5: u32 = 0x0000_000C;
pub const UDM_PUE_MASK: u32 = 0x0000_0003;
pub const UDM_PUE_DISABLE: u32 = 0x0000_0000;
pub const UDM_PUE_35UA: u32 = 0x0000_0001;
pub const UDM_PUE_10K: u32 = 0x0000_0002;
pub const UDM_PUE_1K5: u32 = 0x0000_0003;

/* ch32x035_usb.h USBFS bits */
const USBFS_UC_DEV_PU_EN: u8 = 0x20;
const USBFS_UC_INT_BUSY: u8 = 0x08;
const USBFS_UC_RESET_SIE: u8 = 0x04;
const USBFS_UC_CLR_ALL: u8 = 0x02;
const USBFS_UC_DMA_EN: u8 = 0x01;
const USBFS_UIE_SUSPEND: u8 = 0x04;
const USBFS_UIE_TRANSFER: u8 = 0x02;
const USBFS_UIE_BUS_RST: u8 = 0x01;
const USBFS_UDA_GP_BIT: u8 = 0x80;
const USBFS_UMS_SUSPEND: u8 = 0x04;
const USBFS_UIF_SUSPEND: u8 = 0x04;
const USBFS_UIF_TRANSFER: u8 = 0x02;
const USBFS_UIF_BUS_RST: u8 = 0x01;
const USBFS_UIS_TOG_OK: u8 = 0x40;
const USBFS_UIS_TOKEN_MASK: u8 = 0x30;
const USBFS_UIS_TOKEN_OUT: u8 = 0x00;
const USBFS_UIS_TOKEN_SOF: u8 = 0x10;
const USBFS_UIS_TOKEN_IN: u8 = 0x20;
const USBFS_UIS_TOKEN_SETUP: u8 = 0x30;
const USBFS_UIS_ENDP_MASK: u8 = 0x0F;
const USBFS_UD_PD_DIS: u8 = 0x80;
const USBFS_UD_PORT_EN: u8 = 0x01;
const USBFS_UEP1_TX_EN: u8 = 0x40;
const USBFS_UEP2_TX_EN: u8 = 0x04;
const USBFS_UEP3_TX_EN: u8 = 0x40;
const USBFS_UEP_T_TOG: u8 = 1 << 6;
const USBFS_UEP_T_RES_MASK: u8 = 3 << 0;
const USBFS_UEP_T_RES_ACK: u8 = 0 << 1;
const USBFS_UEP_T_RES_NAK: u8 = 1 << 1;
const USBFS_UEP_T_RES_STALL: u8 = 3 << 0;
const USBFS_UEP_R_TOG: u8 = 1 << 7;
const USBFS_UEP_R_RES_ACK: u8 = 0 << 3;
const USBFS_UEP_R_RES_NAK: u8 = 1 << 3;
const USBFS_UEP_R_RES_STALL: u8 = 3 << 2;

/* Variable Definition */
pub static mut pUSBFS_Descr: *const u8 = core::ptr::null();

pub static mut USBFS_SetupReqCode: u8 = 0;
pub static mut USBFS_SetupReqType: u8 = 0;
pub static mut USBFS_SetupReqValue: u16 = 0;
pub static mut USBFS_SetupReqIndex: u16 = 0;
pub static mut USBFS_SetupReqLen: u16 = 0;

pub static mut USBFS_DevConfig: u8 = 0;
pub static mut USBFS_DevAddr: u8 = 0;
pub static mut USBFS_DevSleepStatus: u8 = 0;
pub static mut USBFS_DevEnumStatus: u8 = 0;

pub static mut USBFS_HidIdle: [u8; 3] = [0; 3];
pub static mut USBFS_HidProtocol: [u8; 3] = [0; 3];

#[repr(C, align(4))]
pub struct Aligned4<const N: usize>(pub [u8; N]);

pub static mut USBFS_EP0_Buf: Aligned4<DEF_USBD_UEP0_SIZE> = Aligned4([0; DEF_USBD_UEP0_SIZE]);
pub static mut USBFS_EP1_Buf: Aligned4<DEF_USB_EP1_FS_SIZE> = Aligned4([0; DEF_USB_EP1_FS_SIZE]);
pub static mut USBFS_EP2_Buf: Aligned4<DEF_USB_EP2_FS_SIZE> = Aligned4([0; DEF_USB_EP2_FS_SIZE]);
pub static mut USBFS_EP3_Buf: Aligned4<DEF_USB_EP3_FS_SIZE> = Aligned4([0; DEF_USB_EP3_FS_SIZE]);

pub static mut USBFS_Endp_Busy: [u8; DEF_UEP_NUM] = [0; DEF_UEP_NUM];

/* USBFSD-> accessors */
unsafe fn usbfsd() -> Usbd {
    Usbd::from_ptr(USBFS.as_ptr())
}

unsafe fn ep0_buf() -> *mut u8 {
    addr_of_mut!(USBFS_EP0_Buf) as *mut u8
}

unsafe fn uep_ctrl_h_rd(n: usize) -> u8 {
    usbfsd().uep01234_ctrl(n).read().0
}

unsafe fn uep_ctrl_h_wr(n: usize, v: u8) {
    usbfsd().uep01234_ctrl(n).write_value(UepCtrl(v));
}

unsafe fn uep_tx_len_wr(n: usize, v: u16) {
    write_volatile(usbfsd().as_ptr().cast::<u8>().add(0x20 + n * 4).cast::<u16>(), v);
}

/* Interrupt Service Routine: wired to the PAC `USBFS` vector in main.rs */

/*********************************************************************
 * @fn      USBFS_RCC_Init
 */
pub unsafe fn USBFS_RCC_Init() {
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_AFIO, ENABLE);
    RCC_AHBPeriphClockCmd(RCC_AHBPeriph_USBFS, ENABLE);
}

/*********************************************************************
 * @fn      USBFS_Device_Endp_Init
 */
pub unsafe fn USBFS_Device_Endp_Init() {
    let d = usbfsd();
    d.uep4_1_mod().write_value(UepMod(USBFS_UEP1_TX_EN));
    d.uep2_3_mod().write_value(UepMod(USBFS_UEP2_TX_EN | USBFS_UEP3_TX_EN));

    d.uep0123_dma(0).write_value(UepDma(addr_of_mut!(USBFS_EP0_Buf) as usize as u32));
    d.uep0123_dma(1).write_value(UepDma(addr_of_mut!(USBFS_EP1_Buf) as usize as u32));
    d.uep0123_dma(2).write_value(UepDma(addr_of_mut!(USBFS_EP2_Buf) as usize as u32));
    d.uep0123_dma(3).write_value(UepDma(addr_of_mut!(USBFS_EP3_Buf) as usize as u32));

    uep_ctrl_h_wr(0, USBFS_UEP_R_RES_ACK | USBFS_UEP_T_RES_NAK);
    uep_ctrl_h_wr(1, USBFS_UEP_T_RES_NAK);
    uep_ctrl_h_wr(2, USBFS_UEP_T_RES_NAK);
    uep_ctrl_h_wr(3, USBFS_UEP_T_RES_NAK);

    /* Clear End-points Busy Status */
    let mut i: u8 = 0;
    while (i as usize) < DEF_UEP_NUM {
        write_volatile(addr_of_mut!(USBFS_Endp_Busy[i as usize]), 0);
        i += 1;
    }
}

/*********************************************************************
 * @fn      GPIO_USB_INIT
 */
pub unsafe fn GPIO_USB_INIT() {
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_GPIOC, ENABLE);

    GPIO_Init_GPIOC(&GPIO_InitTypeDef {
        GPIO_Pin: GPIO_Pin_16,
        GPIO_Speed: 0,
        GPIO_Mode: GPIO_Mode_IN_FLOATING,
    });

    GPIO_Init_GPIOC(&GPIO_InitTypeDef {
        GPIO_Pin: GPIO_Pin_17,
        GPIO_Speed: 0,
        GPIO_Mode: GPIO_Mode_IPU,
    });
}

unsafe fn afio_ctlr_rd() -> u32 {
    AFIO.ctlr().read().0
}

unsafe fn afio_ctlr_wr(v: u32) {
    AFIO.ctlr().write_value(pac::afio::regs::Ctlr(v));
}

/*********************************************************************
 * @fn      USBFS_Device_Init
 */
pub unsafe fn USBFS_Device_Init(sta: FunctionalState, VDD_Voltage: PWR_VDD) {
    let d = usbfsd();
    if sta {
        GPIO_USB_INIT();

        if VDD_Voltage == PWR_VDD_5V {
            afio_ctlr_wr(
                (afio_ctlr_rd() & !(UDP_PUE_MASK | UDM_PUE_MASK | USB_PHY_V33))
                    | UDP_PUE_10K
                    | USB_IOEN,
            );
        } else {
            afio_ctlr_wr(
                (afio_ctlr_rd() & !(UDP_PUE_MASK | UDM_PUE_MASK))
                    | USB_PHY_V33
                    | UDP_PUE_1K5
                    | USB_IOEN,
            );
        }

        d.ctrl().write_value(UsbBaseCtrl(0x00));
        USBFS_Device_Endp_Init();

        d.dev_ad().write_value(UsbDevAd(0x00));
        d.ctrl()
            .write_value(UsbBaseCtrl(USBFS_UC_DEV_PU_EN | USBFS_UC_INT_BUSY | USBFS_UC_DMA_EN));
        d.int_fg().write_value(UsbIntFg(0xff));
        d.udev_ctrl().write_value(UdevCtrl(USBFS_UD_PD_DIS | USBFS_UD_PORT_EN));
        d.int_en()
            .write_value(UsbIntEn(USBFS_UIE_SUSPEND | USBFS_UIE_BUS_RST | USBFS_UIE_TRANSFER));

        NVIC_EnableIRQ(USBFS_IRQn);
    } else {
        afio_ctlr_wr(afio_ctlr_rd() & !(UDP_PUE_MASK | UDM_PUE_MASK | USB_IOEN));
        d.ctrl().write_value(UsbBaseCtrl(USBFS_UC_RESET_SIE | USBFS_UC_CLR_ALL));
        Delay_Us(10);
        d.ctrl().write_value(UsbBaseCtrl(0x00));
        NVIC_DisableIRQ(USBFS_IRQn);
    }
}

/*********************************************************************
 * @fn      USBFS_Endp_DataUp
 */
pub unsafe fn USBFS_Endp_DataUp(endp: u8, pbuf: *mut u8, len: u16, mod_: u8) -> u8 {
    let mut endp_mode: u8;
    let mut buf_load_offset: u8;
    let mut uep_tx_len: *mut u16 = core::ptr::null_mut();
    let mut uep_ctrl: *mut u16 = core::ptr::null_mut();
    let mut uep_dma: *mut u8 = core::ptr::null_mut();
    let d = usbfsd();
    let base = d.as_ptr().cast::<u8>();

    match endp {
        1 => {
            uep_tx_len = base.add(0x24).cast();
            uep_ctrl = base.add(0x26).cast();
            uep_dma = base.add(0x14);
        }
        2 => {
            uep_tx_len = base.add(0x28).cast();
            uep_ctrl = base.add(0x2A).cast();
            uep_dma = base.add(0x18);
        }
        3 => {
            uep_tx_len = base.add(0x2C).cast();
            uep_ctrl = base.add(0x2E).cast();
            uep_dma = base.add(0x1C);
        }
        4 => {
            uep_tx_len = base.add(0x30).cast();
            uep_ctrl = base.add(0x32).cast();
            uep_dma = base.add(0x10); // UEP0_DMA, as in the C source
        }
        5 => {
            uep_tx_len = base.add(0x64).cast();
            uep_ctrl = base.add(0x66).cast();
            uep_dma = base.add(0x54);
        }
        6 => {
            uep_tx_len = base.add(0x68).cast();
            uep_ctrl = base.add(0x6A).cast();
            uep_dma = base.add(0x58);
        }
        7 => {
            uep_tx_len = base.add(0x6C).cast();
            uep_ctrl = base.add(0x6E).cast();
            uep_dma = base.add(0x5C);
        }
        _ => {}
    }

    /* DMA config, endp_ctrl config, endp_len config */
    if (endp >= DEF_UEP1) && (endp <= DEF_UEP7) {
        if read_volatile(addr_of!(USBFS_Endp_Busy[endp as usize])) == 0 {
            if (endp == DEF_UEP1) || (endp == DEF_UEP4) {
                /* endp1/endp4 */
                endp_mode = d.uep4_1_mod().read().0;
                if endp == DEF_UEP1 {
                    endp_mode = endp_mode >> 4;
                }
            } else if (endp == DEF_UEP2) || (endp == DEF_UEP3) {
                /* endp2/endp3 */
                endp_mode = d.uep2_3_mod().read().0;
                if endp == DEF_UEP3 {
                    endp_mode = endp_mode >> 4;
                }
            } else {
                /* endp5/endp6/endp7 */
                endp_mode = d.uep567_mod().read().0;
                if endp == DEF_UEP5 {
                    endp_mode = endp_mode << 2;
                } else if endp == DEF_UEP7 {
                    endp_mode = endp_mode >> 2;
                }
                endp_mode &= 0xfe;
            }

            if endp_mode & USBFSD_UEP_TX_EN != 0 {
                if endp_mode & USBFSD_UEP_RX_EN != 0 {
                    if endp_mode & USBFSD_UEP_BUF_MOD != 0 {
                        if read_volatile(uep_ctrl) & USBFS_UEP_T_TOG as u16 != 0 {
                            buf_load_offset = 192;
                        } else {
                            buf_load_offset = 128;
                        }
                    } else {
                        buf_load_offset = 64;
                    }
                } else {
                    if endp_mode & USBFSD_UEP_BUF_MOD != 0 {
                        /* double tx buffer */
                        if read_volatile(uep_ctrl) & USBFS_UEP_T_TOG as u16 != 0 {
                            buf_load_offset = 64;
                        } else {
                            buf_load_offset = 0;
                        }
                    } else {
                        buf_load_offset = 0;
                    }
                }

                if endp == DEF_UEP4 {
                    buf_load_offset += 64;
                }

                if buf_load_offset == 0 {
                    if mod_ == DEF_UEP_DMA_LOAD {
                        /* DMA mode: the C stores through a uint8_t * */
                        write_volatile(uep_dma, (pbuf as usize as u32 as u16) as u8);
                    } else {
                        /* copy mode */
                        copy_nonoverlapping(
                            pbuf,
                            (read_volatile(uep_dma.cast::<u32>()) as usize + 0x2000_0000) as *mut u8,
                            len as usize,
                        );
                    }
                } else {
                    copy_nonoverlapping(
                        pbuf,
                        ((read_volatile(uep_dma.cast::<u32>()) as usize + 0x2000_0000) as *mut u8)
                            .add(buf_load_offset as usize),
                        len as usize,
                    );
                }

                /* tx length */
                write_volatile(uep_tx_len, len);
                /* response ack */
                write_volatile(
                    uep_ctrl,
                    (read_volatile(uep_ctrl) & !(USBFS_UEP_T_RES_MASK as u16))
                        | USBFS_UEP_T_RES_ACK as u16,
                );
                /* Set end-point busy */
                write_volatile(addr_of_mut!(USBFS_Endp_Busy[endp as usize]), 0x01);
            } else {
                return 1;
            }
        } else {
            return 1;
        }
    } else {
        return 1;
    }
    0
}

unsafe fn busy_clear(ep: u8) {
    write_volatile(addr_of_mut!(USBFS_Endp_Busy[ep as usize]), 0);
}

unsafe fn ep_in_complete(ep: u8) {
    let n = ep as usize;
    uep_ctrl_h_wr(n, (uep_ctrl_h_rd(n) & !USBFS_UEP_T_RES_MASK) | USBFS_UEP_T_RES_NAK);
    uep_ctrl_h_wr(n, uep_ctrl_h_rd(n) ^ USBFS_UEP_T_TOG);
    busy_clear(ep);
}

const TOKEN_IN_EP0: u8 = USBFS_UIS_TOKEN_IN | DEF_UEP0;
const TOKEN_IN_EP1: u8 = USBFS_UIS_TOKEN_IN | DEF_UEP1;
const TOKEN_IN_EP2: u8 = USBFS_UIS_TOKEN_IN | DEF_UEP2;
const TOKEN_IN_EP3: u8 = USBFS_UIS_TOKEN_IN | DEF_UEP3;
const TOKEN_OUT_EP0: u8 = USBFS_UIS_TOKEN_OUT | DEF_UEP0;
const EP1_IN: u8 = DEF_UEP_IN | DEF_UEP1;
const EP2_IN: u8 = DEF_UEP_IN | DEF_UEP2;
const EP3_IN: u8 = DEF_UEP_IN | DEF_UEP3;

/*********************************************************************
 * @fn      USBFS_IRQHandler
 */
pub unsafe fn USBFS_IRQHandler() {
    let d = usbfsd();
    let intflag: u8;
    let intst: u8;
    let mut errflag: u8;
    let mut len: u16;

    intflag = d.int_fg().read().0;
    intst = d.int_st().read().0;

    if intflag & USBFS_UIF_TRANSFER != 0 {
        match intst & USBFS_UIS_TOKEN_MASK {
            /* data-in stage processing */
            USBFS_UIS_TOKEN_IN => match intst & (USBFS_UIS_TOKEN_MASK | USBFS_UIS_ENDP_MASK) {
                /* end-point 0 data in interrupt */
                TOKEN_IN_EP0 => {
                    if read_volatile(addr_of!(USBFS_SetupReqLen)) == 0 {
                        uep_ctrl_h_wr(0, USBFS_UEP_R_TOG | USBFS_UEP_R_RES_ACK);
                    }

                    if (read_volatile(addr_of!(USBFS_SetupReqType)) & USB_REQ_TYP_MASK)
                        != USB_REQ_TYP_STANDARD
                    {
                        /* Non-standard request endpoint 0 Data upload */
                    } else {
                        match read_volatile(addr_of!(USBFS_SetupReqCode)) {
                            USB_GET_DESCRIPTOR => {
                                let req_len = read_volatile(addr_of!(USBFS_SetupReqLen));
                                len = if req_len >= DEF_USBD_UEP0_SIZE as u16 {
                                    DEF_USBD_UEP0_SIZE as u16
                                } else {
                                    req_len
                                };
                                let descr = read_volatile(addr_of!(pUSBFS_Descr));
                                copy_nonoverlapping(descr, ep0_buf(), len as usize);
                                write_volatile(addr_of_mut!(USBFS_SetupReqLen), req_len - len);
                                write_volatile(addr_of_mut!(pUSBFS_Descr), descr.add(len as usize));
                                uep_tx_len_wr(0, len);
                                uep_ctrl_h_wr(0, uep_ctrl_h_rd(0) ^ USBFS_UEP_T_TOG);
                            }
                            USB_SET_ADDRESS => {
                                d.dev_ad().write_value(UsbDevAd(
                                    (d.dev_ad().read().0 & USBFS_UDA_GP_BIT)
                                        | read_volatile(addr_of!(USBFS_DevAddr)),
                                ));
                            }
                            _ => {}
                        }
                    }
                }
                /* end-point 1 data in interrupt */
                TOKEN_IN_EP1 => ep_in_complete(DEF_UEP1),
                /* end-point 2 data in interrupt */
                TOKEN_IN_EP2 => ep_in_complete(DEF_UEP2),
                /* end-point 3 data in interrupt */
                TOKEN_IN_EP3 => ep_in_complete(DEF_UEP3),
                _ => {}
            },
            /* data-out stage processing */
            USBFS_UIS_TOKEN_OUT => match intst & (USBFS_UIS_TOKEN_MASK | USBFS_UIS_ENDP_MASK) {
                /* end-point 0 data out interrupt */
                TOKEN_OUT_EP0 => {
                    if intst & USBFS_UIS_TOG_OK != 0 {
                        let req_type = read_volatile(addr_of!(USBFS_SetupReqType));
                        if (req_type & USB_REQ_TYP_MASK) != USB_REQ_TYP_STANDARD {
                            if (req_type & USB_REQ_TYP_MASK) == USB_REQ_TYP_CLASS {
                                match read_volatile(addr_of!(USBFS_SetupReqCode)) {
                                    HID_SET_REPORT => {
                                        write_volatile(
                                            addr_of_mut!(KB_LED_Cur_Status),
                                            read_volatile(ep0_buf()),
                                        );
                                        write_volatile(addr_of_mut!(USBFS_SetupReqLen), 0);
                                    }
                                    _ => {}
                                }
                            }
                        } else {
                            /* Standard request end-point 0 Data download */
                            /* Add your code here */
                        }
                    }

                    if read_volatile(addr_of!(USBFS_SetupReqLen)) == 0 {
                        uep_tx_len_wr(0, 0);
                        uep_ctrl_h_wr(0, USBFS_UEP_T_TOG | USBFS_UEP_T_RES_ACK);
                    }
                }
                _ => {}
            },
            /* Setup stage processing */
            USBFS_UIS_TOKEN_SETUP => {
                uep_ctrl_h_wr(
                    0,
                    USBFS_UEP_T_TOG | USBFS_UEP_T_RES_NAK | USBFS_UEP_R_TOG | USBFS_UEP_R_RES_NAK,
                );

                /* Store All Setup Values */
                let setup = ep0_buf() as *const USB_SETUP_REQ;
                write_volatile(addr_of_mut!(USBFS_SetupReqType), read_volatile(addr_of!((*setup).bRequestType)));
                write_volatile(addr_of_mut!(USBFS_SetupReqCode), read_volatile(addr_of!((*setup).bRequest)));
                write_volatile(addr_of_mut!(USBFS_SetupReqLen), read_volatile(addr_of!((*setup).wLength)));
                write_volatile(addr_of_mut!(USBFS_SetupReqValue), read_volatile(addr_of!((*setup).wValue)));
                write_volatile(addr_of_mut!(USBFS_SetupReqIndex), read_volatile(addr_of!((*setup).wIndex)));
                len = 0;
                errflag = 0;

                let req_type = read_volatile(addr_of!(USBFS_SetupReqType));
                let req_code = read_volatile(addr_of!(USBFS_SetupReqCode));
                let req_value = read_volatile(addr_of!(USBFS_SetupReqValue));
                let req_index = read_volatile(addr_of!(USBFS_SetupReqIndex));

                if (req_type & USB_REQ_TYP_MASK) != USB_REQ_TYP_STANDARD {
                    if (req_type & USB_REQ_TYP_MASK) == USB_REQ_TYP_CLASS {
                        /* Class Request */
                        match req_code {
                            HID_SET_REPORT => {}
                            HID_SET_IDLE => {
                                if req_index == 0x00 {
                                    write_volatile(addr_of_mut!(USBFS_HidIdle[0]), (req_value >> 8) as u8);
                                } else if req_index == 0x01 {
                                    write_volatile(addr_of_mut!(USBFS_HidIdle[1]), (req_value >> 8) as u8);
                                } else if req_index == 0x02 {
                                    write_volatile(addr_of_mut!(USBFS_HidIdle[2]), (req_value >> 8) as u8);
                                } else {
                                    errflag = 0xFF;
                                }
                            }
                            HID_SET_PROTOCOL => {
                                if req_index == 0x00 {
                                    write_volatile(addr_of_mut!(USBFS_HidProtocol[0]), req_value as u8);
                                } else if req_index == 0x01 {
                                    write_volatile(addr_of_mut!(USBFS_HidProtocol[1]), req_value as u8);
                                } else if req_index == 0x02 {
                                    write_volatile(addr_of_mut!(USBFS_HidProtocol[2]), req_value as u8);
                                } else {
                                    errflag = 0xFF;
                                }
                            }
                            HID_GET_IDLE => {
                                if req_index == 0x00 {
                                    write_volatile(ep0_buf(), read_volatile(addr_of!(USBFS_HidIdle[0])));
                                    len = 1;
                                } else if req_index == 0x01 {
                                    write_volatile(ep0_buf(), read_volatile(addr_of!(USBFS_HidIdle[1])));
                                    len = 1;
                                } else if req_index == 0x02 {
                                    write_volatile(ep0_buf(), read_volatile(addr_of!(USBFS_HidIdle[2])));
                                    len = 1;
                                } else {
                                    errflag = 0xFF;
                                }
                            }
                            HID_GET_PROTOCOL => {
                                if req_index == 0x00 {
                                    write_volatile(ep0_buf(), read_volatile(addr_of!(USBFS_HidProtocol[0])));
                                    len = 1;
                                } else if req_index == 0x01 {
                                    write_volatile(ep0_buf(), read_volatile(addr_of!(USBFS_HidProtocol[1])));
                                    len = 1;
                                } else if req_index == 0x02 {
                                    write_volatile(ep0_buf(), read_volatile(addr_of!(USBFS_HidProtocol[2])));
                                    len = 1;
                                } else {
                                    errflag = 0xFF;
                                }
                            }
                            _ => {
                                errflag = 0xFF;
                            }
                        }
                    }
                } else {
                    /* usb standard request processing */
                    match req_code {
                        /* get device/configuration/string/report/... descriptors */
                        USB_GET_DESCRIPTOR => {
                            match (req_value >> 8) as u8 {
                                /* get usb device descriptor */
                                USB_DESCR_TYP_DEVICE => {
                                    write_volatile(addr_of_mut!(pUSBFS_Descr), MyDevDescr.as_ptr());
                                    len = DEF_USBD_DEVICE_DESC_LEN();
                                }
                                /* get usb configuration descriptor */
                                USB_DESCR_TYP_CONFIG => {
                                    write_volatile(addr_of_mut!(pUSBFS_Descr), MyCfgDescr.as_ptr());
                                    len = DEF_USBD_CONFIG_DESC_LEN();
                                }
                                /* get usb hid descriptor */
                                USB_DESCR_TYP_HID => {
                                    if req_index == 0x00 {
                                        write_volatile(addr_of_mut!(pUSBFS_Descr), MyCfgDescr.as_ptr().add(18));
                                        len = 9;
                                    } else if req_index == 0x01 {
                                        write_volatile(addr_of_mut!(pUSBFS_Descr), MyCfgDescr.as_ptr().add(43));
                                        len = 9;
                                    } else if req_index == 0x02 {
                                        write_volatile(addr_of_mut!(pUSBFS_Descr), MyCfgDescr.as_ptr().add(68));
                                        len = 9;
                                    } else {
                                        errflag = 0xFF;
                                    }
                                }
                                /* get usb report descriptor */
                                USB_DESCR_TYP_REPORT => {
                                    if req_index == 0x00 {
                                        write_volatile(addr_of_mut!(pUSBFS_Descr), KeyRepDesc.as_ptr());
                                        len = DEF_USBD_REPORT_DESC_LEN_KB;
                                    } else if req_index == 0x01 {
                                        write_volatile(addr_of_mut!(pUSBFS_Descr), MouseRepDesc.as_ptr());
                                        len = DEF_USBD_REPORT_DESC_LEN_MS;
                                    } else if req_index == 0x02 {
                                        write_volatile(addr_of_mut!(pUSBFS_Descr), ConsumerRepDesc.as_ptr());
                                        len = DEF_USBD_REPORT_DESC_LEN_CONSUMER;
                                    } else {
                                        errflag = 0xFF;
                                    }
                                }
                                /* get usb string descriptor */
                                USB_DESCR_TYP_STRING => {
                                    match (req_value & 0xFF) as u8 {
                                        /* Descriptor 0, Language descriptor */
                                        DEF_STRING_DESC_LANG => {
                                            write_volatile(addr_of_mut!(pUSBFS_Descr), MyLangDescr.as_ptr());
                                            len = DEF_USBD_LANG_DESC_LEN();
                                        }
                                        /* Descriptor 1, Manufacturers String descriptor */
                                        DEF_STRING_DESC_MANU => {
                                            write_volatile(addr_of_mut!(pUSBFS_Descr), MyManuInfo.as_ptr());
                                            len = DEF_USBD_MANU_DESC_LEN();
                                        }
                                        /* Descriptor 2, Product String descriptor */
                                        DEF_STRING_DESC_PROD => {
                                            write_volatile(addr_of_mut!(pUSBFS_Descr), MyProdInfo.as_ptr());
                                            len = DEF_USBD_PROD_DESC_LEN();
                                        }
                                        /* Descriptor 3, Serial-number String descriptor */
                                        DEF_STRING_DESC_SERN => {
                                            write_volatile(addr_of_mut!(pUSBFS_Descr), MySerNumInfo.as_ptr());
                                            len = DEF_USBD_SN_DESC_LEN();
                                        }
                                        _ => {
                                            errflag = 0xFF;
                                        }
                                    }
                                }
                                _ => {
                                    errflag = 0xFF;
                                }
                            }

                            /* Copy Descriptors to Endp0 DMA buffer */
                            if read_volatile(addr_of!(USBFS_SetupReqLen)) > len {
                                write_volatile(addr_of_mut!(USBFS_SetupReqLen), len);
                            }
                            let req_len = read_volatile(addr_of!(USBFS_SetupReqLen));
                            len = if req_len >= DEF_USBD_UEP0_SIZE as u16 {
                                DEF_USBD_UEP0_SIZE as u16
                            } else {
                                req_len
                            };
                            let descr = read_volatile(addr_of!(pUSBFS_Descr));
                            copy_nonoverlapping(descr, ep0_buf(), len as usize);
                            write_volatile(addr_of_mut!(pUSBFS_Descr), descr.add(len as usize));
                        }
                        /* Set usb address */
                        USB_SET_ADDRESS => {
                            write_volatile(addr_of_mut!(USBFS_DevAddr), (req_value & 0xFF) as u8);
                        }
                        /* Get usb configuration now set */
                        USB_GET_CONFIGURATION => {
                            write_volatile(ep0_buf(), read_volatile(addr_of!(USBFS_DevConfig)));
                            if read_volatile(addr_of!(USBFS_SetupReqLen)) > 1 {
                                write_volatile(addr_of_mut!(USBFS_SetupReqLen), 1);
                            }
                        }
                        /* Set usb configuration to use */
                        USB_SET_CONFIGURATION => {
                            write_volatile(addr_of_mut!(USBFS_DevConfig), (req_value & 0xFF) as u8);
                            write_volatile(addr_of_mut!(USBFS_DevEnumStatus), 0x01);
                        }
                        /* Clear or disable one usb feature */
                        USB_CLEAR_FEATURE => {
                            if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_DEVICE {
                                /* clear one device feature */
                                if (req_value & 0xFF) as u8 == USB_REQ_FEAT_REMOTE_WAKEUP {
                                    /* clear usb sleep status, device not prepare to sleep */
                                    write_volatile(
                                        addr_of_mut!(USBFS_DevSleepStatus),
                                        read_volatile(addr_of!(USBFS_DevSleepStatus)) & !0x01,
                                    );
                                } else {
                                    errflag = 0xFF;
                                }
                            } else if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_ENDP {
                                if (req_value & 0xFF) as u8 == USB_REQ_FEAT_ENDP_HALT {
                                    /* Clear End-point Feature */
                                    match (req_index & 0xFF) as u8 {
                                        EP1_IN => uep_ctrl_h_wr(1, USBFS_UEP_T_RES_NAK),
                                        EP2_IN => uep_ctrl_h_wr(2, USBFS_UEP_T_RES_NAK),
                                        EP3_IN => uep_ctrl_h_wr(3, USBFS_UEP_T_RES_NAK),
                                        _ => {
                                            errflag = 0xFF;
                                        }
                                    }
                                } else {
                                    errflag = 0xFF;
                                }
                            } else {
                                errflag = 0xFF;
                            }
                        }
                        /* set or enable one usb feature */
                        USB_SET_FEATURE => {
                            if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_DEVICE {
                                /* Set Device Feature */
                                if (req_value & 0xFF) as u8 == USB_REQ_FEAT_REMOTE_WAKEUP {
                                    if MyCfgDescr[7] & 0x20 != 0 {
                                        /* Set Wake-up flag, device prepare to sleep */
                                        write_volatile(
                                            addr_of_mut!(USBFS_DevSleepStatus),
                                            read_volatile(addr_of!(USBFS_DevSleepStatus)) | 0x01,
                                        );
                                    } else {
                                        errflag = 0xFF;
                                    }
                                } else {
                                    errflag = 0xFF;
                                }
                            } else if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_ENDP {
                                /* Set Endpoint Feature */
                                if (req_value & 0xFF) as u8 == USB_REQ_FEAT_ENDP_HALT {
                                    match (req_index & 0xFF) as u8 {
                                        EP1_IN => uep_ctrl_h_wr(
                                            1,
                                            (uep_ctrl_h_rd(1) & !USBFS_UEP_T_RES_MASK) | USBFS_UEP_T_RES_STALL,
                                        ),
                                        EP2_IN => uep_ctrl_h_wr(
                                            2,
                                            (uep_ctrl_h_rd(2) & !USBFS_UEP_T_RES_MASK) | USBFS_UEP_T_RES_STALL,
                                        ),
                                        EP3_IN => uep_ctrl_h_wr(
                                            3,
                                            (uep_ctrl_h_rd(3) & !USBFS_UEP_T_RES_MASK) | USBFS_UEP_T_RES_STALL,
                                        ),
                                        _ => {
                                            errflag = 0xFF;
                                        }
                                    }
                                } else {
                                    errflag = 0xFF;
                                }
                            } else {
                                errflag = 0xFF;
                            }
                        }
                        /* This request allows the host to select another setting for the
                         * specified interface  */
                        USB_GET_INTERFACE => {
                            write_volatile(ep0_buf(), 0x00);
                            if read_volatile(addr_of!(USBFS_SetupReqLen)) > 1 {
                                write_volatile(addr_of_mut!(USBFS_SetupReqLen), 1);
                            }
                        }
                        USB_SET_INTERFACE => {}
                        /* host get status of specified device/interface/end-points */
                        USB_GET_STATUS => {
                            write_volatile(ep0_buf(), 0x00);
                            write_volatile(ep0_buf().add(1), 0x00);

                            if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_DEVICE {
                                if read_volatile(addr_of!(USBFS_DevSleepStatus)) & 0x01 != 0 {
                                    write_volatile(ep0_buf(), 0x02);
                                } else {
                                    write_volatile(ep0_buf(), 0x00);
                                }
                            } else if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_ENDP {
                                if (req_index & 0xFF) as u8 == EP1_IN {
                                    if (uep_ctrl_h_rd(1) & USBFS_UEP_T_RES_MASK) == USBFS_UEP_T_RES_STALL {
                                        write_volatile(ep0_buf(), 0x01);
                                    }
                                } else if (req_index & 0xFF) as u8 == EP2_IN {
                                    if (uep_ctrl_h_rd(2) & USBFS_UEP_T_RES_MASK) == USBFS_UEP_T_RES_STALL {
                                        write_volatile(ep0_buf(), 0x01);
                                    }
                                } else if (req_index & 0xFF) as u8 == EP3_IN {
                                    if (uep_ctrl_h_rd(3) & USBFS_UEP_T_RES_MASK) == USBFS_UEP_T_RES_STALL {
                                        write_volatile(ep0_buf(), 0x01);
                                    }
                                } else {
                                    errflag = 0xFF;
                                }
                            } else {
                                errflag = 0xFF;
                            }

                            if read_volatile(addr_of!(USBFS_SetupReqLen)) > 2 {
                                write_volatile(addr_of_mut!(USBFS_SetupReqLen), 2);
                            }
                        }
                        _ => {
                            errflag = 0xFF;
                        }
                    }
                }

                /* errflag = 0xFF means a request not support or some errors occurred,
                 * else correct */
                if errflag == 0xFF {
                    /* if one request not support, return stall */
                    uep_ctrl_h_wr(
                        0,
                        USBFS_UEP_T_TOG
                            | USBFS_UEP_T_RES_STALL
                            | USBFS_UEP_R_TOG
                            | USBFS_UEP_R_RES_STALL,
                    );
                } else {
                    /* end-point 0 data Tx/Rx */
                    if read_volatile(addr_of!(USBFS_SetupReqType)) & DEF_UEP_IN != 0 {
                        let req_len = read_volatile(addr_of!(USBFS_SetupReqLen));
                        len = if req_len > DEF_USBD_UEP0_SIZE as u16 {
                            DEF_USBD_UEP0_SIZE as u16
                        } else {
                            req_len
                        };
                        write_volatile(addr_of_mut!(USBFS_SetupReqLen), req_len - len);
                        uep_tx_len_wr(0, len);
                        uep_ctrl_h_wr(0, USBFS_UEP_T_TOG | USBFS_UEP_T_RES_ACK);
                    } else {
                        if read_volatile(addr_of!(USBFS_SetupReqLen)) == 0 {
                            uep_tx_len_wr(0, 0);
                            uep_ctrl_h_wr(0, USBFS_UEP_T_TOG | USBFS_UEP_T_RES_ACK);
                        } else {
                            uep_ctrl_h_wr(0, USBFS_UEP_R_TOG | USBFS_UEP_R_RES_ACK);
                        }
                    }
                }
            }
            /* Sof pack processing */
            USBFS_UIS_TOKEN_SOF => {}
            _ => {}
        }

        d.int_fg().write_value(UsbIntFg(USBFS_UIF_TRANSFER));
    } else if intflag & USBFS_UIF_BUS_RST != 0 {
        /* usb reset interrupt processing */
        write_volatile(addr_of_mut!(USBFS_DevConfig), 0);
        write_volatile(addr_of_mut!(USBFS_DevAddr), 0);
        write_volatile(addr_of_mut!(USBFS_DevSleepStatus), 0);
        write_volatile(addr_of_mut!(USBFS_DevEnumStatus), 0);

        d.dev_ad().write_value(UsbDevAd(0));
        USBFS_Device_Endp_Init();
        d.int_fg().write_value(UsbIntFg(USBFS_UIF_BUS_RST));
    } else if intflag & USBFS_UIF_SUSPEND != 0 {
        d.int_fg().write_value(UsbIntFg(USBFS_UIF_SUSPEND));

        /* usb suspend interrupt processing */
        if d.mis_st().read().0 & USBFS_UMS_SUSPEND != 0 {
            write_volatile(
                addr_of_mut!(USBFS_DevSleepStatus),
                read_volatile(addr_of!(USBFS_DevSleepStatus)) | 0x02,
            );
            if read_volatile(addr_of!(USBFS_DevSleepStatus)) == 0x03 {
                /* Handling usb sleep here */
                MCU_Sleep_Wakeup_Operate();
            }
        } else {
            write_volatile(
                addr_of_mut!(USBFS_DevSleepStatus),
                read_volatile(addr_of!(USBFS_DevSleepStatus)) & !0x02,
            );
        }
    } else {
        /* other interrupts */
        d.int_fg().write_value(UsbIntFg(intflag));
    }
}

/*********************************************************************
 * @fn      USBFS_Send_Resume
 */
pub unsafe fn USBFS_Send_Resume() {
    use pac::gpio::regs::{Bsxr, Cfgxr};

    if PWR_VDD_SupplyVoltage() == PWR_VDD_5V {
        GPIOC.bsxr().write_value(Bsxr(0x0002_0001));
        GPIOC.cfgxr().write_value(Cfgxr((GPIOC.cfgxr().read().0 & !0x0000_00FF) | 0x0000_0088));
        afio_ctlr_wr((afio_ctlr_rd() & !UDP_PUE_10K) | UDM_PUE_10K);
        Delay_Ms(8);
        afio_ctlr_wr((afio_ctlr_rd() & !UDM_PUE_10K) | UDP_PUE_10K);
        GPIOC.cfgxr().write_value(Cfgxr((GPIOC.cfgxr().read().0 & !0x0000_00FF) | 0x0000_0084));
        GPIOC.bsxr().write_value(Bsxr(0x0001_0002));
    } else {
        GPIOC.bsxr().write_value(Bsxr(0x0002_0001));
        GPIOC.cfgxr().write_value(Cfgxr((GPIOC.cfgxr().read().0 & !0x0000_00FF) | 0x0000_0088));
        afio_ctlr_wr((afio_ctlr_rd() & !UDP_PUE_1K5) | UDM_PUE_1K5);
        Delay_Ms(8);
        afio_ctlr_wr((afio_ctlr_rd() & !UDM_PUE_1K5) | UDP_PUE_1K5);
        GPIOC.cfgxr().write_value(Cfgxr((GPIOC.cfgxr().read().0 & !0x0000_00FF) | 0x0000_0084));
        GPIOC.bsxr().write_value(Bsxr(0x0001_0002));
    }
}

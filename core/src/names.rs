//! What the hardware's registers are called, as people who write for it have
//! them; and what a System Card has where.

use crate::place;

pub const REGISTERS: [(u16, &str); 85] = [
    (0x0000, "VDC_SR"), (0x0002, "VDC_DL"), (0x0003, "VDC_DH"), (0x0008, "VPC_CR"), (0x0009, "VPC_CR_H"), (0x000A, "VPC_WINDOW1"), (0x000B, "VPC_WINDOW1_H"), (0x000C, "VPC_WINDOW2"), (0x000D, "VPC_WINDOW2_H"), (0x000E, "VPC_STMODE"),
    (0x0010, "SGX_SR"), (0x0012, "SGX_DL"), (0x0013, "SGX_DH"),
    (0x0400, "VCE_CR"), (0x0402, "VCE_CTA"), (0x0403, "VCE_CTA_H"), (0x0404, "VCE_CTW"), (0x0405, "VCE_CTW_H"),
    (0x0800, "PSG_AR"), (0x0801, "PSG_VOL"), (0x0802, "PSG_FREQ_LO"), (0x0803, "PSG_FREQ_HI"), (0x0804, "PSG_CTRL"), (0x0805, "PSG_PAN"), (0x0806, "PSG_WAVEFORM"), (0x0807, "PSG_NOISE"), (0x0808, "PSG_LFO_FREQ"), (0x0809, "PSG_LFO_CTRL"),
    (0x0C00, "TIMER_DR"), (0x0C01, "TIMER_CR"), (0x1000, "IO_PORT"), (0x1402, "IRQ_MSK"), (0x1403, "IRQ_REQ"),
    (0x1800, "IFU_SCSI_CTL"), (0x1801, "IFU_SCSI_DAT"), (0x1802, "IFU_IRQ_MSK"), (0x1803, "IFU_IRQ_FLG"), (0x1804, "IFU_HW_RESET"), (0x1805, "IFU_AUDIO_LSB"), (0x1806, "IFU_AUDIO_MSB"), (0x1807, "IFU_BRAM_UNLOCK"),
    (0x1808, "IFU_SCSI_AUTO"), (0x1809, "IFU_ADPCM_MSB"), (0x180A, "IFU_ADPCM_DAT"), (0x180B, "IFU_ADPCM_DMA"), (0x180C, "IFU_ADPCM_FLG"), (0x180D, "IFU_ADPCM_CTL"), (0x180E, "IFU_ADPCM_SPD"), (0x180F, "IFU_AUDIO_FADE"),
    (0x1A00, "ACD0_DATA"), (0x1A02, "ACD0_BASE"), (0x1A05, "ACD0_INDX"), (0x1A07, "ACD0_INCR"), (0x1A09, "ACD0_CTRL"), (0x1A0A, "ACD0_TRIG"),
    (0x1A10, "ACD1_DATA"), (0x1A12, "ACD1_BASE"), (0x1A15, "ACD1_INDX"), (0x1A17, "ACD1_INCR"), (0x1A19, "ACD1_CTRL"), (0x1A1A, "ACD1_TRIG"),
    (0x1A20, "ACD2_DATA"), (0x1A22, "ACD2_BASE"), (0x1A25, "ACD2_INDX"), (0x1A27, "ACD2_INCR"), (0x1A29, "ACD2_CTRL"), (0x1A2A, "ACD2_TRIG"),
    (0x1A30, "ACD3_DATA"), (0x1A32, "ACD3_BASE"), (0x1A35, "ACD3_INDX"), (0x1A37, "ACD3_INCR"), (0x1A39, "ACD3_CTRL"), (0x1A3A, "ACD3_TRIG"),
    (0x1AE0, "ACD_SHIFT"), (0x1AE1, "ACD_SHIFT1"), (0x1AE2, "ACD_SHIFT2"), (0x1AE3, "ACD_SHIFT3"), (0x1AE4, "ACD_ASL"), (0x1AE5, "ACD_ROL"), (0x1AFD, "ACD_VERL"), (0x1AFE, "ACD_VERH"), (0x1AFF, "ACD_FLAG"),
    // The Super System Card says it's one.
    (0x18C0, "SUPER_CTL"), (0x18C1, "SUPER_ID1"), (0x18C2, "SUPER_ID2"),
];
/// Others that the same places go by.
const ALSO: [(u16, &str); 13] = [
    (0x0000, "VDC_AR"), (0x0010, "SGX_AR"), (0x0404, "VCE_CTR"), (0x0802, "PSG_FREQ"), (0x1403, "IRQ_ACK"), (0x1800, "IFU_SCSI_FLG"), (0x1802, "IFU_SCSI_ACK"), (0x1803, "IFU_BRAM_LOCK"), (0x1807, "IFU_SUBCODE"), (0x1808, "IFU_ADPCM_LSB"),
    (0x0C00, "TIMER_CNT"), (0x0C01, "TIMER_CTRL"), (0x1000, "JOYPORT"),
];

/// The video chip's own registers.
pub const VDC: [&str; 20] = ["MAWR", "MARR", "VWR", "", "", "CR", "RCR", "BXR", "BYR", "MWR", "HSR", "HDR", "VPR", "VDW", "VCR", "DCR", "SOUR", "DESR", "LENR", "DVSSR"];

/// What a System Card's calls are, from $E000, three bytes each.
pub const CALLS: [&str; 77] = [
    "cd_boot", "cd_reset", "cd_base", "cd_read", "cd_seek", "cd_exec", "cd_play", "cd_search", "cd_pause", "cd_stat", "cd_subq", "cd_dinfo", "cd_contnts", "cd_subrd", "cd_pcmrd", "cd_fade",
    "ad_reset", "ad_trans", "ad_read", "ad_write", "ad_play", "ad_cplay", "ad_stop", "ad_stat", "bm_format", "bm_free", "bm_read", "bm_write", "bm_delete", "bm_files",
    "ex_getver", "ex_setvec", "ex_getfnt", "ex_joysns", "ex_joyrep", "ex_scrsiz", "ex_dotmod", "ex_scrmod", "ex_imode", "ex_vmode", "ex_hmode", "ex_vsync", "ex_rcron", "ex_rcroff", "ex_irqon", "ex_irqoff", "ex_bgon", "ex_bgoff", "ex_spron", "ex_sproff", "ex_dspon", "ex_dspoff",
    "ex_dmamod", "ex_sprdma", "ex_satclr", "ex_sprput", "ex_setrcr", "ex_setred", "ex_setwrt", "ex_setdma", "ex_binbcd", "ex_bcdbin", "ex_rnd", "ma_mul8u", "ma_mul8s", "ma_mul16u", "ma_div16s", "ma_div16u", "ma_sqrt", "ma_sin", "ma_cos", "ma_atni", "psg_bios", "grp_bios", "ex_memopen", "psg_driver", "ex_colorcmd",
];
/// And its variables.
pub const VARIABLES: [(u16, &str); 63] = [
    (0x20E6, "time_sw"), (0x20E7, "main_sw"), (0x20EC, "_bp"), (0x20EE, "_si"), (0x20F0, "_di"), (0x20F2, "cdi_b"), (0x20F3, "vdc_crl"), (0x20F4, "vdc_crh"), (0x20F5, "irq_vec"), (0x20F6, "vdc_sr"), (0x20F7, "vdc_reg"),
    (0x20F8, "_al"), (0x20F9, "_ah"), (0x20FA, "_bl"), (0x20FB, "_bh"), (0x20FC, "_cl"), (0x20FD, "_ch"), (0x20FE, "_dl"), (0x20FF, "_dh"),
    (0x2200, "irq2_hook"), (0x2202, "irq1_hook"), (0x2204, "timer_hook"), (0x2206, "nmi_hook"), (0x2208, "vsync_hook"), (0x220A, "hsync_hook"), (0x220C, "bg_x1"), (0x220E, "bg_x2"), (0x2210, "bg_y1"), (0x2212, "bg_y2"), (0x2214, "satb_addr"), (0x2216, "sprptr"),
    (0x221F, "color_cmd"), (0x2220, "bgc_ptr"), (0x2222, "bgc_len"), (0x2223, "sprc_ptr"), (0x2225, "sprc_len"), (0x2227, "joyena"), (0x2228, "joynow"), (0x222D, "joytrg"), (0x2232, "joyold"), (0x2241, "irq_cnt"), (0x2242, "vdc_mwr"), (0x2243, "vdc_dcr"), (0x2244, "vce_cr"),
    (0x2249, "rndseed"), (0x226A, "tnomin"), (0x226B, "tnomax"), (0x226C, "outmin"), (0x226D, "outsec"), (0x226E, "outfrm"), (0x2272, "vdtin_flg"), (0x2273, "recbase"), (0x2274, "recbase0_h"), (0x2275, "recbase0_m"), (0x2276, "recbase0_l"), (0x2277, "recbase1_h"), (0x2278, "recbase1_m"), (0x2279, "recbase1_l"),
    (0x227B, "scsists"), (0x227C, "suberrc"), (0x227E, "subcode"), (0x2284, "reset_hook"), (0x22D0, "ramend"),
];

/// A register's name, for somewhere it's at.
pub fn hardware(a: u32) -> Option<String> {
    if place::bank(a) != 0xFF {
        return None;
    }
    let i = a as u16 & 0x1FFF;
    // (The video chips' are there over and over again.)
    let i = match i >> 10 { 0 => i & 0x1F, 1 => i & 0x407, 2 => i & 0x80F, 3 => i & 0xC01, _ => i };
    REGISTERS.iter().find(|r| r.0 == i).map(|r| r.1.into())
}
/// Where something with a name of its own is, and as the processor usually sees it.
pub fn address(n: &str) -> Option<u32> {
    REGISTERS.iter().chain(&ALSO).find(|r| r.1.eq_ignore_ascii_case(n)).map(|r| place::new(0xFF, r.0))
}
pub fn all() -> impl Iterator<Item = (String, u32)> {
    REGISTERS.iter().chain(&ALSO).map(|r| (r.1.to_string(), place::new(0xFF, r.0)))
}
/// What there is to know about a System Card: its calls, and its variables.
pub fn system() -> impl Iterator<Item = (&'static str, u32)> {
    CALLS.iter().enumerate().map(|(i, n)| (*n, place::new(0, 0xE000 + i as u16 * 3))).chain(VARIABLES.iter().map(|v| (v.1, place::new(0xF8, v.0))))
}

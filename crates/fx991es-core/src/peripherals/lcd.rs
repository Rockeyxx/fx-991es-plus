pub const LCD_WIDTH: usize = 96;
pub const LCD_HEIGHT: usize = 31;
pub const INDICATOR_COUNT: usize = 18;

pub const INDICATOR_BITS: [u8; INDICATOR_COUNT] = [
    0x03, 0x05, 0x0b, 0x0e, 0x11, 0x19, 0x20, 0x29, 0x2e, 0x3a, 0x3e, 0x43, 0x47, 0x4a, 0x51, 0x54,
    0x58, 0x5b,
];

#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Indicator {
    Shift = 0,
    Alpha = 1,
    Memory = 2,
    Sto = 3,
    Rcl = 4,
    Stat = 5,
    Cmplx = 6,
    Mat = 7,
    Vct = 8,
    Deg = 9,
    Rad = 10,
    Gra = 11,
    Fix = 12,
    Sci = 13,
    Math = 14,
    Down = 15,
    Up = 16,
    Disp = 17,
}

impl Indicator {
    pub const LABELS: [&'static str; INDICATOR_COUNT] = [
        "S", "A", "M", "STO", "RCL", "STAT", "CMPLX", "MAT", "VCT", "D", "R", "G", "FIX", "SCI",
        "Math", "▼", "▲", "Disp",
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LcdFrame {
    pub pixels: [bool; LCD_WIDTH * LCD_HEIGHT],
    pub indicators: [bool; INDICATOR_COUNT],
}

impl Default for LcdFrame {
    fn default() -> Self {
        Self {
            pixels: [false; LCD_WIDTH * LCD_HEIGHT],
            indicators: [false; INDICATOR_COUNT],
        }
    }
}

impl LcdFrame {
    #[inline]
    pub fn pixel(&self, x: usize, y: usize) -> bool {
        self.pixels[y * LCD_WIDTH + x]
    }

    #[inline]
    pub fn indicator(&self, ind: Indicator) -> bool {
        self.indicators[ind as usize]
    }
}

pub fn decode_vram(vram: &[u8; 0x200], powered_off: bool) -> LcdFrame {
    let mut frame = LcdFrame::default();
    if powered_off {
        return frame;
    }

    for (idx, &bit_pos) in INDICATOR_BITS.iter().enumerate() {
        let byte_idx = usize::from(bit_pos >> 3);
        let bit_mask = 0x80u8 >> (bit_pos & 7);
        frame.indicators[idx] = (vram[byte_idx] & bit_mask) != 0;
    }

    for y in 0..LCD_HEIGHT {
        let row_base = 0x10 + y * 16;
        for byte_col in 0..12 {
            let b = vram[row_base + byte_col];
            if b == 0 {
                continue;
            }
            for bit in 0..8 {
                if (b & (0x80 >> bit)) != 0 {
                    let x = byte_col * 8 + bit;
                    frame.pixels[y * LCD_WIDTH + x] = true;
                }
            }
        }
    }

    frame
}

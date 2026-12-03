use fx991es_core::peripherals::lcd::{
    decode_vram, Indicator, INDICATOR_COUNT, LCD_HEIGHT, LCD_WIDTH,
};

#[test]
fn blank_vram_decodes_all_pixels_and_indicators_off() {
    let vram = [0u8; 0x200];
    let frame = decode_vram(&vram, false);
    assert_eq!(frame.pixels.len(), LCD_WIDTH * LCD_HEIGHT);
    assert!(frame.pixels.iter().all(|&on| !on));
    assert_eq!(frame.indicators.len(), INDICATOR_COUNT);
    assert!(frame.indicators.iter().all(|&on| !on));
}

#[test]
fn dot_matrix_decodes_msb_first_with_16_byte_row_stride_from_0xf810() {
    let mut vram = [0u8; 0x200];
    vram[0x10] = 0b1000_0001;
    vram[0x10 + 30 * 16 + 11] = 0x01;
    vram[0x1c] = 0xff;

    let frame = decode_vram(&vram, false);
    assert!(frame.pixel(0, 0));
    assert!(!frame.pixel(1, 0));
    assert!(frame.pixel(7, 0));
    assert!(frame.pixel(95, 30));
    assert_eq!(frame.pixels.iter().filter(|&&p| p).count(), 3);
}

#[test]
fn indicators_decode_exact_18_bit_positions_from_row0_0xf800() {
    let mut vram = [0u8; 0x200];
    vram[0] = 0x10;
    vram[7] = 0x20;
    vram[11] = 0x10;

    let frame = decode_vram(&vram, false);
    assert!(frame.indicator(Indicator::Shift));
    assert!(frame.indicator(Indicator::Deg));
    assert!(frame.indicator(Indicator::Disp));
    assert_eq!(frame.indicators.iter().filter(|&&i| i).count(), 3);
}

#[test]
fn powered_off_blanks_lcd_and_indicators() {
    let vram = [0xffu8; 0x200];
    let frame = decode_vram(&vram, true);
    assert!(frame.pixels.iter().all(|&on| !on));
    assert!(frame.indicators.iter().all(|&on| !on));
}

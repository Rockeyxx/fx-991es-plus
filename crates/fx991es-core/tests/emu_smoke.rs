use fx991es_core::assets::resolve_data_dir;
use fx991es_core::peripherals::lcd::{decode_vram, Indicator};
use fx991es_core::peripherals::{Emulator, HostEvent, KeyEvent};
use std::path::PathBuf;
use std::time::Duration;

fn step_until_key_wait(emu: &mut Emulator) {
    for _ in 0..120 {
        let code = emu.run_until_stop_callback().unwrap();
        if code == 1 {
            return;
        }
    }
    panic!("did not reach key wait within 120 STOP callbacks");
}

#[test]
#[ignore = "requires FX991_DATA_DIR with extracted rom.bin"]
fn one_plus_two_equals_three_on_real_rom() {
    let data_dir = std::env::var_os("FX991_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(resolve_data_dir);
    let rom_path = data_dir.join("rom.bin");
    assert!(
        rom_path.is_file(),
        "FX991_DATA_DIR missing rom.bin at {}",
        rom_path.display()
    );
    let rom = std::fs::read(&rom_path).expect("read rom.bin");

    let mut emu = Emulator::new(rom);
    emu.key_wait_step = Duration::from_millis(1);

    step_until_key_wait(&mut emu);

    for (ko, ki) in [(1, 1), (1, 8), (1, 2), (1, 64)] {
        emu.push_host_event(HostEvent::Key(KeyEvent {
            ko,
            ki,
            pressed: true,
        }));
        step_until_key_wait(&mut emu);
    }

    step_until_key_wait(&mut emu);

    let vram = *emu.shared.vram.lock().unwrap();
    let frame = decode_vram(&vram, false);

    assert!(frame.indicator(Indicator::Deg));
    assert!(frame.indicator(Indicator::Math));
    assert!(frame.indicator(Indicator::Up));
    assert!(!frame.indicator(Indicator::Shift));
    assert!(!frame.indicator(Indicator::Alpha));

    let glyph_3: Vec<String> = (22..=30)
        .map(|y| {
            (91..=95)
                .map(|x| if frame.pixel(x, y) { '#' } else { '.' })
                .collect()
        })
        .collect();
    assert_eq!(
        glyph_3,
        [".###.", "#...#", "#...#", "....#", "..##.", "....#", "#...#", "#...#", ".###.",]
    );
}

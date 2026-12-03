use fx991es_core::nxu8::{Cpu, StopReason};
use fx991es_core::peripherals::{timer_wait_ms, Emulator, HostEvent, KeyEvent};
use std::time::{Duration, Instant};

fn build_test_rom(init_sp: u16, init_pc: u16) -> Vec<u8> {
    let mut rom = vec![0u8; 0x30000];
    rom[0..2].copy_from_slice(&init_sp.to_le_bytes());
    rom[2..4].copy_from_slice(&init_pc.to_le_bytes());
    rom
}

fn write_word(rom: &mut [u8], addr: usize, word: u16) {
    rom[addr..addr + 2].copy_from_slice(&word.to_le_bytes());
}

fn put_stop(rom: &mut [u8], pc: usize, code_0x8e00: u8) -> usize {
    write_word(rom, pc, u16::from(code_0x8e00));
    write_word(rom, pc + 2, 0x9011);
    write_word(rom, pc + 4, 0x8e00);
    write_word(rom, pc + 6, 0x0050);
    write_word(rom, pc + 8, 0x9011);
    write_word(rom, pc + 10, 0xf008);
    write_word(rom, pc + 12, 0x00a0);
    write_word(rom, pc + 14, 0x9011);
    write_word(rom, pc + 16, 0xf008);
    write_word(rom, pc + 18, 0x0002);
    write_word(rom, pc + 20, 0x9011);
    write_word(rom, pc + 22, 0xf009);
    pc + 24
}

#[test]
fn reset_loads_sp_and_pc_and_clears_mmio_and_vram() {
    let rom = build_test_rom(0x8dee, 0x6f82);
    let mut cpu = Cpu::new(rom);
    cpu.mem.write_data_u8(0, 0xf050, 0x77);
    cpu.mem.write_data_u8(0, 0x8e00, 0xaa);
    cpu.mem.write_data_u8(0, 0xf810, 0xff);
    cpu.reset();

    assert_eq!(cpu.sp, 0x8dee);
    assert_eq!(cpu.pc, 0x6f82);
    assert_eq!(cpu.csr, 0);
    assert_eq!(cpu.mem.read_data_u8(0, 0xf050), 0);
    assert_eq!(cpu.mem.read_data_u8(0, 0x8e00), 0);
    assert_eq!(cpu.mem.read_data_u8(0, 0x8e01), 0);
    assert_eq!(cpu.mem.read_data_u8(0, 0x8e02), 0);
    assert_eq!(cpu.mem.read_data_u8(0, 0xf810), 0);
    assert_eq!(cpu.mem.read_data_u16(0, 0x0000), 0x8dee);
    assert_eq!(cpu.mem.read_data_u16(0, 0x0002), 0x6f82);
}

#[test]
fn large_model_bl_rt_push_pop_pc_and_sp_move_preserve_csr() {
    let mut rom = build_test_rom(0x8e00, 0x0100);
    write_word(&mut rom, 0x0100, 0xf101);
    write_word(&mut rom, 0x0102, 0x0200);
    write_word(&mut rom, 0x0104, 0x0042);
    write_word(&mut rom, 0x0106, 0xae1a);
    write_word(&mut rom, 0x0108, 0xe1f6);
    write_word(&mut rom, 0x010a, 0xa1ea);

    write_word(&mut rom, 0x10200, 0xf8ce);
    write_word(&mut rom, 0x10202, 0xf8ce);
    write_word(&mut rom, 0x10204, 0xf88e);
    write_word(&mut rom, 0x10206, 0xf28e);

    let mut cpu = Cpu::new(rom);
    cpu.step().unwrap();
    assert_eq!(cpu.csr, 1);
    assert_eq!(cpu.pc, 0x0200);
    assert_eq!(cpu.lcsr, 0);
    assert_eq!(cpu.lr, 0x0104);

    cpu.step().unwrap();
    assert_eq!(cpu.sp, 0x8dfc);
    assert_eq!(cpu.mem.read_data_u16(0, 0x8dfc), 0x0104);
    assert_eq!(cpu.mem.read_data_u8(0, 0x8dfe), 0);

    cpu.step().unwrap();
    assert_eq!(cpu.sp, 0x8df8);

    cpu.lr = 0x9999;
    cpu.lcsr = 2;
    cpu.step().unwrap();
    assert_eq!(cpu.lr, 0x0104);
    assert_eq!(cpu.lcsr, 0);
    assert_eq!(cpu.sp, 0x8dfc);
    assert_eq!(cpu.csr, 1);

    cpu.step().unwrap();
    assert_eq!(cpu.csr, 0);
    assert_eq!(cpu.pc, 0x0104);
    assert_eq!(cpu.sp, 0x8e00);

    cpu.step().unwrap();
    assert_eq!(cpu.r[0], 0x42);

    cpu.step().unwrap();
    assert_eq!(cpu.er(14), 0x8e00);
    cpu.step().unwrap();
    assert_eq!(cpu.sp, 0x8df6);
    cpu.step().unwrap();
    assert_eq!(cpu.sp, 0x8e00);

    cpu.pc = 0x0300;
    cpu.csr = 2;
    cpu.lr = 0x0104;
    cpu.lcsr = 1;
    let mut rom2 = cpu.mem.rom.clone();
    write_word(&mut rom2, 0x20300, 0xfe1f);
    cpu.mem.rom = rom2;
    cpu.step().unwrap();
    assert_eq!(cpu.csr, 1);
    assert_eq!(cpu.pc, 0x0104);
}

#[test]
fn alu_adc_z_chaining_mul_div_daa_das_and_shifts() {
    let mut rom = build_test_rom(0x8e00, 0x0100);
    let mut pc = 0x0100usize;
    let mut emit = |w: u16| {
        write_word(&mut rom, pc, w);
        pc += 2;
    };
    emit(0x0001);
    emit(0x01ff);
    emit(0xe080);
    emit(0xed08);
    emit(0x6100);
    emit(0x0200);
    emit(0xed0f);
    emit(0x6200);
    emit(0x0407);
    emit(0x0309);
    emit(0xf434);
    emit(0x0664);
    emit(0x0700);
    emit(0xf639);
    emit(0x0815);
    emit(0x1827);
    emit(0x881f);
    emit(0x0afe);
    emit(0x80af);

    let mut cpu = Cpu::new(rom);
    for _ in 0..5 {
        cpu.step().unwrap();
    }
    assert_eq!(cpu.r[1], 0x00);
    assert!(cpu.flag_c());
    assert!(!cpu.flag_z(), "ADC must AND Z with prior Z flag");

    for _ in 0..3 {
        cpu.step().unwrap();
    }
    assert_eq!(cpu.r[2], 0x00);
    assert!(cpu.flag_z());

    for _ in 0..3 {
        cpu.step().unwrap();
    }
    assert_eq!(u16::from_le_bytes([cpu.r[4], cpu.r[5]]), 63);

    for _ in 0..3 {
        cpu.step().unwrap();
    }
    assert_eq!(u16::from_le_bytes([cpu.r[6], cpu.r[7]]), 11);
    assert_eq!(cpu.r[3], 1);
    assert!(!cpu.flag_c());

    for _ in 0..3 {
        cpu.step().unwrap();
    }
    assert_eq!(cpu.r[8], 0x42);

    for _ in 0..2 {
        cpu.step().unwrap();
    }
    assert_eq!(u16::from_le_bytes([cpu.r[10], cpu.r[11]]), 0xfffe);
}

#[test]
fn alu_cmp_sub_cmpc_sbc_preserve_or_write_destination() {
    let mut rom = build_test_rom(0x8e00, 0x0100);
    let mut pc = 0x0100usize;
    let mut emit = |w: u16| {
        write_word(&mut rom, pc, w);
        pc += 2;
    };
    emit(0x0010);
    emit(0x705f);
    emit(0x0125);
    emit(0x8018);
    emit(0xed08);
    emit(0x5124);
    emit(0x0210);
    emit(0xed08);
    emit(0x8219);

    let mut cpu = Cpu::new(rom);
    cpu.step().unwrap();
    cpu.step().unwrap();
    assert_eq!(cpu.r[0], 0x10);
    assert!(cpu.flag_c());
    assert!(!cpu.flag_z());

    cpu.step().unwrap();
    cpu.step().unwrap();
    assert_eq!(cpu.r[0], 0xeb);
    assert!(cpu.flag_c());

    cpu.step().unwrap();
    cpu.step().unwrap();
    assert_eq!(cpu.r[1], 0x25);
    assert!(!cpu.flag_c());
    assert!(!cpu.flag_z());

    cpu.step().unwrap();
    cpu.step().unwrap();
    cpu.step().unwrap();
    assert_eq!(cpu.r[2], 0xea);
    assert!(cpu.flag_c());
}

#[test]
fn dsr_prefix_applies_only_to_next_instruction_and_defers_irq() {
    let mut rom = build_test_rom(0x8e00, 0x0100);
    write_word(&mut rom, 0x000a, 0x0400);
    write_word(&mut rom, 0x0400, 0x05aa);

    rom[0x1000] = 0x33;
    write_word(&mut rom, 0x0100, 0xe302);
    write_word(&mut rom, 0x0102, 0x9011);
    write_word(&mut rom, 0x0104, 0x1000);
    write_word(&mut rom, 0x0106, 0x9210);
    write_word(&mut rom, 0x0108, 0x1000);

    let mut cpu = Cpu::new(rom);
    cpu.r[0] = 0x79;
    cpu.set_mie(true);
    cpu.mem.write_data_u8(0, 0xf010, 0x02);
    cpu.mem.write_data_u8(0, 0xf014, 0x02);

    cpu.step().unwrap();
    assert_eq!(cpu.pc, 0x0102);

    cpu.step().unwrap();
    assert_eq!(cpu.mem.read_data_u8(2, 0x1000), 0x79);
    assert_eq!(cpu.pc, 0x0400);
    assert_eq!(cpu.elr1, 0x0106);
    assert_eq!(cpu.mem.read_data_u8(0, 0xf014) & 0x02, 0);

    cpu.pc = 0x0106;
    cpu.step().unwrap();
    assert_eq!(cpu.r[2], 0x33);
}

#[test]
fn stpacp_sbycon_standby_modes_and_brk() {
    let mut rom = build_test_rom(0x8e00, 0x0100);
    write_word(&mut rom, 0x0100, 0x0002);
    write_word(&mut rom, 0x0102, 0x9011);
    write_word(&mut rom, 0x0104, 0xf009);
    write_word(&mut rom, 0x0106, 0x0001);
    write_word(&mut rom, 0x0108, 0x9011);
    write_word(&mut rom, 0x010a, 0xf009);
    write_word(&mut rom, 0x010c, 0x0055);
    write_word(&mut rom, 0x010e, 0x9011);
    write_word(&mut rom, 0x0110, 0xf008);
    write_word(&mut rom, 0x0112, 0x00aa);
    write_word(&mut rom, 0x0114, 0x9011);
    write_word(&mut rom, 0x0116, 0xf008);
    write_word(&mut rom, 0x0118, 0x0002);
    write_word(&mut rom, 0x011a, 0x9011);
    write_word(&mut rom, 0x011c, 0xf009);

    let mut cpu = Cpu::new(rom);
    cpu.step().unwrap();
    let outcome = cpu.step().unwrap();
    assert_eq!(outcome.stop, None);
    assert_eq!(cpu.mem.read_data_u8(0, 0xf009) & 0x02, 0);

    cpu.step().unwrap();
    let outcome = cpu.step().unwrap();
    assert_eq!(outcome.stop, Some(StopReason::Halt));

    for _ in 0..5 {
        cpu.step().unwrap();
    }
    let outcome = cpu.step().unwrap();
    assert_eq!(outcome.stop, Some(StopReason::Stop));
}

#[test]
fn brk_and_unhandled_halt_fail_loud_while_software_brk_vectors() {
    let mut rom_sw_brk = build_test_rom(0x8e00, 0x0100);
    write_word(&mut rom_sw_brk, 0x0004, 0x0200);
    write_word(&mut rom_sw_brk, 0x0100, 0xffff);
    let mut cpu = Cpu::new(rom_sw_brk);
    cpu.step().unwrap();
    assert_eq!(cpu.pc, 0x0200);
    assert_eq!(cpu.elevel(), 2);
    assert_eq!(cpu.elr2, 0x0102);

    let mut rom_invalid = build_test_rom(0x8e00, 0x0100);
    write_word(&mut rom_invalid, 0x0100, 0xfeff);
    let mut emu_invalid = Emulator::new(rom_invalid);
    let err = emu_invalid.run_until_stop_callback().unwrap_err();
    assert!(err.contains("BRK"));

    let mut rom_halt = build_test_rom(0x8e00, 0x0100);
    write_word(&mut rom_halt, 0x0100, 0x0001);
    write_word(&mut rom_halt, 0x0102, 0x9011);
    write_word(&mut rom_halt, 0x0104, 0xf009);
    let mut emu_halt = Emulator::new(rom_halt);
    let err = emu_halt.run_until_stop_callback().unwrap_err();
    assert!(err.contains("HALT"));
}

#[test]
fn timer_wait_ms_truncates_counts_and_keeps_waiting_on_key_push() {
    assert_eq!(timer_wait_ms(0), 1);
    for count in 1..=9 {
        assert_eq!(timer_wait_ms(count), 0);
    }
    assert_eq!(timer_wait_ms(10), 1);
    assert_eq!(timer_wait_ms(952), 99);

    let mut rom = build_test_rom(0x8e00, 0x0100);
    write_word(&mut rom, 0x0012, 0x0300);
    write_word(&mut rom, 0x0100, 0x00c8);
    write_word(&mut rom, 0x0102, 0x9011);
    write_word(&mut rom, 0x0104, 0xf020);
    write_word(&mut rom, 0x0106, 0x0000);
    write_word(&mut rom, 0x0108, 0x9011);
    write_word(&mut rom, 0x010a, 0xf021);
    put_stop(&mut rom, 0x010c, 0);

    let mut emu = Emulator::new(rom);
    emu.cpu.set_mie(true);
    emu.cpu.mem.write_data_u8(0, 0xf010, 0x20);
    let shared = std::sync::Arc::clone(&emu.shared);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(2));
        shared.push(HostEvent::Key(KeyEvent {
            ko: 1,
            ki: 1,
            pressed: true,
        }));
    });

    let start = Instant::now();
    let code = emu.run_until_stop_callback().unwrap();
    let elapsed = start.elapsed();
    assert_eq!(code, 0);
    assert!(elapsed >= Duration::from_millis(20));
    assert_eq!(emu.shared.queue.lock().unwrap().keys.len(), 1);
}

#[test]
fn case_3_powers_off_until_on_key_and_resets() {
    let mut rom = build_test_rom(0x8e00, 0x0100);
    put_stop(&mut rom, 0x0100, 3);
    write_word(&mut rom, 0x0118, 0x0000);

    let mut emu = Emulator::new(rom);
    let shared = std::sync::Arc::clone(&emu.shared);
    let handle = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(10));
        assert!(*shared.powered_off.lock().unwrap());
        shared.push(HostEvent::Key(KeyEvent {
            ko: 0,
            ki: 0,
            pressed: true,
        }));
    });

    let code = emu.run_until_stop_callback().unwrap();
    handle.join().unwrap();
    assert_eq!(code, 3);
    assert!(!*emu.shared.powered_off.lock().unwrap());
    assert_eq!(emu.cpu.pc, 0x0100);
}

#[test]
fn host_bridge_handles_0x8e00_cases_1_2_4_and_timer() {
    let mut rom = build_test_rom(0x8e00, 0x0100);
    write_word(&mut rom, 0x000a, 0x0200);
    write_word(&mut rom, 0x0012, 0x0300);

    put_stop(&mut rom, 0x0100, 1);
    put_stop(&mut rom, 0x0200, 2);
    write_word(&mut rom, 0x0300, 0x0005);
    write_word(&mut rom, 0x0302, 0x9011);
    write_word(&mut rom, 0x0304, 0xf020);
    write_word(&mut rom, 0x0306, 0x0000);
    write_word(&mut rom, 0x0308, 0x9011);
    write_word(&mut rom, 0x030a, 0xf021);
    put_stop(&mut rom, 0x030c, 0);

    let mut emu = Emulator::new(rom);
    emu.cpu.set_mie(true);
    emu.cpu.mem.write_data_u8(0, 0xf010, 0x22);

    emu.push_host_event(HostEvent::Key(KeyEvent {
        ko: 1,
        ki: 2,
        pressed: true,
    }));

    let reason1 = emu.run_until_stop_callback().unwrap();
    assert_eq!(reason1, 1);
    assert_eq!(emu.cpu.mem.read_data_u8(0, 0x8e01), 1);
    assert_eq!(emu.cpu.mem.read_data_u8(0, 0x8e02), 2);
    assert_eq!(emu.cpu.pc, 0x0200);

    emu.push_host_event(HostEvent::Key(KeyEvent {
        ko: 4,
        ki: 0x10,
        pressed: true,
    }));
    emu.cpu.set_mie(true);
    let reason2 = emu.run_until_stop_callback().unwrap();
    assert_eq!(reason2, 2);
    assert_eq!(emu.cpu.mem.read_data_u8(0, 0x8e00), 1);
    assert_eq!(emu.cpu.pc, 0x0300);

    emu.cpu.set_mie(true);
    let reason3 = emu.run_until_stop_callback().unwrap();
    assert_eq!(reason3, 0);
    assert_eq!(emu.cpu.mem.read_data_u8(0, 0x8e01), 0);
    assert_eq!(emu.cpu.mem.read_data_u8(0, 0x8e02), 0);
    assert_eq!(emu.cpu.pc, 0x0300);
}

#[test]
#[ignore = "requires FX991_DATA_DIR with extracted rom.bin"]
fn real_rom_boots_to_first_key_wait() {
    let data_dir = std::env::var("FX991_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| fx991es_core::assets::resolve_data_dir());
    let rom = std::fs::read(data_dir.join("rom.bin")).expect("read rom.bin");
    let mut emu = Emulator::new(rom);
    let mut stops = 0usize;
    let mut reached_key_wait = false;
    for _ in 0..500_000 {
        let outcome = emu.cpu.step().unwrap();
        assert_ne!(outcome.stop, Some(StopReason::Halt));
        assert_ne!(outcome.stop, Some(StopReason::Brk));
        if outcome.stop == Some(StopReason::Stop) {
            stops += 1;
            let code = emu.cpu.mem.read_data_u8(0, 0x8e00);
            if code == 1 {
                reached_key_wait = true;
                break;
            }
            if stops >= 50 {
                break;
            }
            emu.cpu.mem.write_data_u8(0, 0x8e01, 0);
            emu.cpu.mem.write_data_u8(0, 0x8e02, 0);
            emu.cpu.raise_irq_bit(0xf014, 0x20);
            emu.cpu.check_interrupts();
        }
    }
    assert!(reached_key_wait);
}

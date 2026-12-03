pub mod decode;
pub mod interrupts;

use self::interrupts::INTERRUPTS;

pub const CODE_MEM_SIZE: usize = 0x30000;
pub const ROM_WINDOW_END: u16 = 0x8000;
pub const RAM_SEG0_SIZE: usize = 0x8000;
pub const RAM_EXT_SIZE: usize = 0x80000;

pub const PSW_C: u8 = 0x80;
pub const PSW_Z: u8 = 0x40;
pub const PSW_S: u8 = 0x20;
pub const PSW_OV: u8 = 0x10;
pub const PSW_MIE: u8 = 0x08;
pub const PSW_HC: u8 = 0x04;
pub const PSW_ELEVEL: u8 = 0x03;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Halt,
    Stop,
    Brk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepOutcome {
    pub stop: Option<StopReason>,
    pub interrupt_taken: bool,
}

#[derive(Debug, Clone)]
pub struct Memory {
    pub rom: Vec<u8>,
    pub ram_seg0: Vec<u8>,
    pub ram_ext: Vec<u8>,
}

impl Memory {
    pub fn new(mut rom: Vec<u8>) -> Self {
        if rom.len() < CODE_MEM_SIZE {
            rom.resize(CODE_MEM_SIZE, 0);
        }
        let mut ram_ext = vec![0u8; RAM_EXT_SIZE];
        let copy_len = (rom.len().saturating_sub(0x10000)).min(ram_ext.len());
        ram_ext[..copy_len].copy_from_slice(&rom[0x10000..0x10000 + copy_len]);
        Self {
            rom,
            ram_seg0: vec![0u8; RAM_SEG0_SIZE],
            ram_ext,
        }
    }

    pub fn read_code_u8(&self, seg: u8, off: u16) -> u8 {
        let addr = ((usize::from(seg & 0x0f)) << 16) | usize::from(off);
        self.rom.get(addr).copied().unwrap_or(0)
    }

    pub fn read_code_u16(&self, seg: u8, off: u16) -> u16 {
        let lo = self.read_code_u8(seg, off);
        let hi = self.read_code_u8(seg, off.wrapping_add(1));
        u16::from_le_bytes([lo, hi])
    }

    pub fn read_data_u8(&self, seg: u8, off: u16) -> u8 {
        if seg == 0 {
            if off < ROM_WINDOW_END {
                self.rom.get(usize::from(off)).copied().unwrap_or(0)
            } else {
                self.ram_seg0[usize::from(off - ROM_WINDOW_END)]
            }
        } else if (1..=8).contains(&seg) {
            let idx = (usize::from(seg - 1) << 16) | usize::from(off);
            self.ram_ext[idx]
        } else {
            0
        }
    }

    pub fn read_data_u16(&self, seg: u8, off: u16) -> u16 {
        let lo = self.read_data_u8(seg, off);
        let hi = self.read_data_u8(seg, off.wrapping_add(1));
        u16::from_le_bytes([lo, hi])
    }

    pub fn write_data_u8(&mut self, seg: u8, off: u16, val: u8) {
        if seg == 0 {
            if off >= ROM_WINDOW_END {
                self.ram_seg0[usize::from(off - ROM_WINDOW_END)] = val;
            }
        } else if (1..=8).contains(&seg) {
            let idx = (usize::from(seg - 1) << 16) | usize::from(off);
            self.ram_ext[idx] = val;
        }
    }

    pub fn write_data_u16(&mut self, seg: u8, off: u16, val: u16) {
        let [lo, hi] = val.to_le_bytes();
        self.write_data_u8(seg, off, lo);
        self.write_data_u8(seg, off.wrapping_add(1), hi);
    }

    pub fn vram(&self) -> &[u8] {
        let start = usize::from(0xf800u16 - ROM_WINDOW_END);
        &self.ram_seg0[start..start + 0x200]
    }
}

#[derive(Debug, Clone)]
pub struct Cpu {
    pub r: [u8; 16],
    pub pc: u16,
    pub lr: u16,
    pub elr1: u16,
    pub elr2: u16,
    pub elr3: u16,
    pub csr: u8,
    pub lcsr: u8,
    pub ecsr1: u8,
    pub ecsr2: u8,
    pub ecsr3: u8,
    pub psw: u8,
    pub epsw1: u8,
    pub epsw2: u8,
    pub epsw3: u8,
    pub sp: u16,
    pub ea: u16,
    pub dsr: u8,
    pub dsr_active: u8,
    pub stpacp_stage: u8,
    pub insn_count: u64,
    pub mem: Memory,
}

impl Cpu {
    pub fn new(rom: Vec<u8>) -> Self {
        let mut cpu = Self {
            r: [0; 16],
            pc: 0,
            lr: 0,
            elr1: 0,
            elr2: 0,
            elr3: 0,
            csr: 0,
            lcsr: 0,
            ecsr1: 0,
            ecsr2: 0,
            ecsr3: 0,
            psw: 0,
            epsw1: 0,
            epsw2: 0,
            epsw3: 0,
            sp: 0,
            ea: 0,
            dsr: 0,
            dsr_active: 0,
            stpacp_stage: 0,
            insn_count: 0,
            mem: Memory::new(rom),
        };
        cpu.reset();
        cpu
    }

    pub fn reset(&mut self) {
        self.r = [0; 16];
        self.lr = 0;
        self.elr1 = 0;
        self.elr2 = 0;
        self.elr3 = 0;
        self.csr = 0;
        self.lcsr = 0;
        self.ecsr1 = 0;
        self.ecsr2 = 0;
        self.ecsr3 = 0;
        self.psw = 0;
        self.epsw1 = 0;
        self.epsw2 = 0;
        self.epsw3 = 0;
        self.ea = 0;
        self.dsr = 0;
        self.dsr_active = 0;
        self.stpacp_stage = 0;

        for addr in 0x8dffu16..0x8eff {
            self.mem.write_data_u8(0, addr, 0);
        }
        self.mem.write_data_u8(0, 0xf050, 0);
        self.mem.write_data_u8(0, 0x8e00, 0);
        self.mem.write_data_u8(0, 0x8e01, 0);
        self.mem.write_data_u8(0, 0x8e02, 0);
        for addr in 0xf800u16..0xfa00 {
            self.mem.write_data_u8(0, addr, 0);
        }

        self.sp = self.mem.read_code_u16(0, 0);
        self.pc = self.mem.read_code_u16(0, 2);
    }

    #[inline]
    pub fn flag_c(&self) -> bool {
        (self.psw & PSW_C) != 0
    }
    #[inline]
    pub fn flag_z(&self) -> bool {
        (self.psw & PSW_Z) != 0
    }
    #[inline]
    pub fn flag_s(&self) -> bool {
        (self.psw & PSW_S) != 0
    }
    #[inline]
    pub fn flag_ov(&self) -> bool {
        (self.psw & PSW_OV) != 0
    }
    #[inline]
    pub fn flag_mie(&self) -> bool {
        (self.psw & PSW_MIE) != 0
    }
    #[inline]
    pub fn flag_hc(&self) -> bool {
        (self.psw & PSW_HC) != 0
    }
    #[inline]
    pub fn elevel(&self) -> u8 {
        self.psw & PSW_ELEVEL
    }

    #[inline]
    pub fn set_flag(&mut self, mask: u8, val: bool) {
        if val {
            self.psw |= mask;
        } else {
            self.psw &= !mask;
        }
    }

    #[inline]
    pub fn set_mie(&mut self, val: bool) {
        self.set_flag(PSW_MIE, val);
    }

    #[inline]
    pub fn set_elevel(&mut self, level: u8) {
        self.psw = (self.psw & !PSW_ELEVEL) | (level & PSW_ELEVEL);
    }

    #[inline]
    pub fn er(&self, idx: u8) -> u16 {
        let i = usize::from(idx & 0x0e);
        u16::from_le_bytes([self.r[i], self.r[i + 1]])
    }

    #[inline]
    pub fn set_er(&mut self, idx: u8, val: u16) {
        let i = usize::from(idx & 0x0e);
        let [lo, hi] = val.to_le_bytes();
        self.r[i] = lo;
        self.r[i + 1] = hi;
    }

    pub fn read_reg(&self, id: u8) -> u16 {
        match id {
            0x00..=0x0f => u16::from(self.r[usize::from(id)]),
            0x10 => self.pc,
            0x11 => self.lr,
            0x12 => self.elr1,
            0x13 => self.elr2,
            0x14 => self.elr3,
            0x15 => u16::from(self.csr),
            0x16 => u16::from(self.lcsr),
            0x17 => u16::from(self.ecsr1),
            0x18 => u16::from(self.ecsr2),
            0x19 => u16::from(self.ecsr3),
            0x1a => u16::from(self.psw),
            0x1b => u16::from(self.epsw1),
            0x1c => u16::from(self.epsw2),
            0x1d => u16::from(self.epsw3),
            0x1e => self.sp,
            0x1f => self.ea,
            _ => 0,
        }
    }

    pub fn write_reg(&mut self, id: u8, val: u16) {
        match id {
            0x00..=0x0f => self.r[usize::from(id)] = val as u8,
            0x10 => self.pc = val,
            0x11 => self.lr = val,
            0x12 => self.elr1 = val,
            0x13 => self.elr2 = val,
            0x14 => self.elr3 = val,
            0x15 => self.csr = (val as u8) & 0x0f,
            0x16 => self.lcsr = (val as u8) & 0x0f,
            0x17 => self.ecsr1 = (val as u8) & 0x0f,
            0x18 => self.ecsr2 = (val as u8) & 0x0f,
            0x19 => self.ecsr3 = (val as u8) & 0x0f,
            0x1a => self.psw = val as u8,
            0x1b => self.epsw1 = val as u8,
            0x1c => self.epsw2 = val as u8,
            0x1d => self.epsw3 = val as u8,
            0x1e => self.sp = val,
            0x1f => self.ea = val,
            _ => {}
        }
    }

    #[inline]
    pub fn active_data_seg(&self) -> u8 {
        if self.dsr_active == 1 {
            self.dsr
        } else {
            0
        }
    }

    pub fn raise_irq_bit(&mut self, addr: u16, mask: u8) {
        let cur = self.mem.read_data_u8(0, addr);
        self.mem.write_data_u8(0, addr, cur | mask);
    }

    pub fn check_interrupts(&mut self) -> bool {
        if self.dsr_active == 2 {
            return false;
        }
        let mie = self.flag_mie();
        let elevel = self.elevel();
        for desc in INTERRUPTS {
            let irq = self.mem.read_data_u8(0, desc.irq_addr);
            if (irq & desc.irq_mask) == 0 {
                continue;
            }
            match desc.ie_addr {
                None => {
                    self.mem
                        .write_data_u8(0, desc.irq_addr, irq & !desc.irq_mask);
                    self.elr2 = self.pc;
                    self.ecsr2 = self.csr;
                    self.csr = 0;
                    self.epsw2 = self.psw;
                    self.set_elevel(2);
                    self.pc = self.mem.read_code_u16(0, desc.vector);
                    return true;
                }
                Some(ie_addr) => {
                    let ie = self.mem.read_data_u8(0, ie_addr);
                    if (ie & desc.ie_mask) != 0 && mie && elevel < 2 {
                        self.mem
                            .write_data_u8(0, desc.irq_addr, irq & !desc.irq_mask);
                        self.elr1 = self.pc;
                        self.ecsr1 = self.csr;
                        self.csr = 0;
                        self.epsw1 = self.psw;
                        self.set_elevel(1);
                        self.set_mie(false);
                        self.pc = self.mem.read_code_u16(0, desc.vector);
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn step(&mut self) -> Result<StepOutcome, String> {
        let word0 = self.mem.read_code_u16(self.csr, self.pc);
        let insn = decode::decode_word0(word0);
        let word1 = if insn.words == 2 {
            self.mem.read_code_u16(self.csr, self.pc.wrapping_add(2))
        } else {
            0
        };
        let next_pc = self.pc.wrapping_add(u16::from(insn.words) * 2);
        self.insn_count += 1;

        let mut branched = false;
        let mut stop = None;
        decode::execute(self, &insn, word1, next_pc, &mut branched, &mut stop);
        if !branched {
            self.pc = next_pc;
        }

        let mut interrupt_taken = false;
        if stop.is_none() {
            interrupt_taken = self.check_interrupts();
        }

        let stpacp = self.mem.read_data_u8(0, 0xf008);
        if stpacp != 0 {
            if (stpacp & 0x50) == 0x50 && self.stpacp_stage == 0 {
                self.stpacp_stage = 1;
            } else if (stpacp & 0xa0) == 0xa0 && self.stpacp_stage == 1 {
                self.stpacp_stage = 2;
            } else {
                self.stpacp_stage = 0;
            }
            self.mem.write_data_u8(0, 0xf008, 0);
        }

        if stop.is_none() && !interrupt_taken {
            let sbycon = self.mem.read_data_u8(0, 0xf009);
            if (sbycon & 0x02) != 0 {
                if self.stpacp_stage == 2 {
                    stop = Some(StopReason::Stop);
                } else {
                    self.mem.write_data_u8(0, 0xf009, sbycon & !0x02);
                }
                self.stpacp_stage = 0;
            } else if (sbycon & 0x01) != 0 {
                stop = Some(StopReason::Halt);
            }
        }

        if self.dsr_active > 0 {
            self.dsr_active -= 1;
        }

        Ok(StepOutcome {
            stop,
            interrupt_taken,
        })
    }
}

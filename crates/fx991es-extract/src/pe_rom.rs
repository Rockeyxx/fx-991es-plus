use crate::pe_common::Pe32;
use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, OpKind, Register};

pub const ROM_INIT_FUNCTIONS: [u32; 6] =
    [0x414c20, 0x428c10, 0x43c9b0, 0x450860, 0x4649b0, 0x4785c0];
pub const WRITE_CODE_MEMORY_IAT_VA: u32 = 0x4841ec;
pub const CHKSTK_VA: u32 = 0x4826e0;
pub const SECURITY_CHECK_COOKIE_VA: u32 = 0x481fe0;
pub const ROM_BUFFER_SIZE: usize = 0x30000;

const STACK_BASE: u32 = 0x1000_0000;
const STACK_SIZE: usize = 0x8000;
const RETURN_SENTINEL: u32 = 0xffff_0000;
const WRITE_CODE_SENTINEL: u32 = 0xffff_0001;

struct X86Runner<'a> {
    image: &'a [u8],
    image_base: u32,
    stack: Vec<u8>,
    regs: [u32; 8],
    eip: u32,
    rom: [u8; ROM_BUFFER_SIZE],
    write_count: usize,
}

impl<'a> X86Runner<'a> {
    fn new(image: &'a [u8], image_base: u32) -> Self {
        Self {
            image,
            image_base,
            stack: vec![0u8; STACK_SIZE],
            regs: [0; 8],
            eip: 0,
            rom: [0u8; ROM_BUFFER_SIZE],
            write_count: 0,
        }
    }

    fn reg_idx(reg: Register) -> Result<(usize, u8, u8), String> {
        match reg {
            Register::EAX => Ok((0, 4, 0)),
            Register::ECX => Ok((1, 4, 0)),
            Register::EDX => Ok((2, 4, 0)),
            Register::EBX => Ok((3, 4, 0)),
            Register::ESP => Ok((4, 4, 0)),
            Register::EBP => Ok((5, 4, 0)),
            Register::ESI => Ok((6, 4, 0)),
            Register::EDI => Ok((7, 4, 0)),
            Register::AX => Ok((0, 2, 0)),
            Register::CX => Ok((1, 2, 0)),
            Register::DX => Ok((2, 2, 0)),
            Register::BX => Ok((3, 2, 0)),
            Register::SI => Ok((6, 2, 0)),
            Register::DI => Ok((7, 2, 0)),
            Register::AL => Ok((0, 1, 0)),
            Register::CL => Ok((1, 1, 0)),
            Register::DL => Ok((2, 1, 0)),
            Register::BL => Ok((3, 1, 0)),
            Register::AH => Ok((0, 1, 8)),
            Register::CH => Ok((1, 1, 8)),
            Register::DH => Ok((2, 1, 8)),
            Register::BH => Ok((3, 1, 8)),
            other => Err(format!("unsupported x86 register: {other:?}")),
        }
    }

    fn read_reg(&self, reg: Register) -> Result<u32, String> {
        let (idx, width, shift) = Self::reg_idx(reg)?;
        let val = self.regs[idx] >> shift;
        Ok(match width {
            1 => val & 0xff,
            2 => val & 0xffff,
            4 => val,
            _ => unreachable!(),
        })
    }

    fn write_reg(&mut self, reg: Register, val: u32) -> Result<(), String> {
        let (idx, width, shift) = Self::reg_idx(reg)?;
        match width {
            4 => self.regs[idx] = val,
            2 => self.regs[idx] = (self.regs[idx] & !0xffff) | (val & 0xffff),
            1 => {
                let mask = !(0xffu32 << shift);
                self.regs[idx] = (self.regs[idx] & mask) | ((val & 0xff) << shift);
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    fn effective_addr(&self, insn: &Instruction) -> Result<u32, String> {
        let base = if insn.memory_base() == Register::None {
            0
        } else {
            self.read_reg(insn.memory_base())?
        };
        let index = if insn.memory_index() == Register::None {
            0
        } else {
            self.read_reg(insn.memory_index())?
                .wrapping_mul(insn.memory_index_scale())
        };
        let disp = insn.memory_displacement64() as i64 as i32 as u32;
        Ok(base.wrapping_add(index).wrapping_add(disp))
    }

    fn read_mem(&self, va: u32, width: usize, write_code_iat_va: u32) -> Result<u32, String> {
        if va == write_code_iat_va && width == 4 {
            return Ok(WRITE_CODE_SENTINEL);
        }
        let slice = self.slice_mem(va, width)?;
        Ok(match width {
            1 => slice[0] as u32,
            2 => u16::from_le_bytes(slice.try_into().unwrap()) as u32,
            4 => u32::from_le_bytes(slice.try_into().unwrap()),
            _ => return Err(format!("unsupported read width {width}")),
        })
    }

    fn slice_mem(&self, va: u32, len: usize) -> Result<&[u8], String> {
        if va >= STACK_BASE && (va - STACK_BASE) as usize + len <= self.stack.len() {
            let off = (va - STACK_BASE) as usize;
            return Ok(&self.stack[off..off + len]);
        }
        if va >= self.image_base {
            let off = (va - self.image_base) as usize;
            if off + len <= self.image.len() {
                return Ok(&self.image[off..off + len]);
            }
        }
        Err(format!("memory read out of bounds: 0x{va:08x} ({len} B)"))
    }

    fn write_mem(&mut self, va: u32, width: usize, val: u32) -> Result<(), String> {
        if va < STACK_BASE || (va - STACK_BASE) as usize + width > self.stack.len() {
            return Err(format!("non-stack write at 0x{va:08x}"));
        }
        let off = (va - STACK_BASE) as usize;
        match width {
            1 => self.stack[off] = val as u8,
            2 => self.stack[off..off + 2].copy_from_slice(&(val as u16).to_le_bytes()),
            4 => self.stack[off..off + 4].copy_from_slice(&val.to_le_bytes()),
            _ => return Err(format!("unsupported write width {width}")),
        }
        Ok(())
    }

    fn push32(&mut self, val: u32) -> Result<(), String> {
        let esp = self.regs[4].wrapping_sub(4);
        self.regs[4] = esp;
        self.write_mem(esp, 4, val)
    }

    fn pop32(&mut self) -> Result<u32, String> {
        let esp = self.regs[4];
        let val = self.read_mem(esp, 4, 0)?;
        self.regs[4] = esp.wrapping_add(4);
        Ok(val)
    }

    fn mem_width(insn: &Instruction) -> Result<usize, String> {
        match insn.memory_size().size() {
            1 | 2 | 4 => Ok(insn.memory_size().size()),
            other => Err(format!("unsupported memory operand width {other}")),
        }
    }

    fn read_operand(
        &self,
        insn: &Instruction,
        op: u32,
        write_code_iat_va: u32,
    ) -> Result<u32, String> {
        match insn.op_kind(op) {
            OpKind::Register => self.read_reg(insn.op_register(op)),
            OpKind::Immediate8 => Ok(insn.immediate8() as u32),
            OpKind::Immediate16 => Ok(insn.immediate16() as u32),
            OpKind::Immediate32 => Ok(insn.immediate32()),
            OpKind::Immediate8to16 => Ok(insn.immediate8to16() as u16 as u32),
            OpKind::Immediate8to32 => Ok(insn.immediate8to32() as u32),
            OpKind::Memory => {
                let va = self.effective_addr(insn)?;
                let w = Self::mem_width(insn)?;
                self.read_mem(va, w, write_code_iat_va)
            }
            OpKind::NearBranch32 => Ok(insn.near_branch32()),
            other => Err(format!("unsupported operand kind {other:?}")),
        }
    }

    fn run_function(
        &mut self,
        entry_va: u32,
        write_code_iat_va: u32,
        chkstk_va: u32,
        security_cookie_va: u32,
    ) -> Result<(), String> {
        self.regs = [0; 8];
        self.regs[4] = STACK_BASE + STACK_SIZE as u32 - 0x100;
        self.push32(RETURN_SENTINEL)?;
        self.eip = entry_va;

        for _step in 0..500_000 {
            if self.eip == RETURN_SENTINEL {
                return Ok(());
            }
            let code = self.slice_mem(
                self.eip,
                15.min(self.image.len() - (self.eip - self.image_base) as usize),
            )?;
            let mut decoder = Decoder::with_ip(32, code, self.eip as u64, DecoderOptions::NONE);
            let insn = decoder.decode();
            if insn.is_invalid() {
                return Err(format!("invalid x86 instruction at 0x{:08x}", self.eip));
            }
            self.eip = insn.next_ip() as u32;

            match insn.mnemonic() {
                Mnemonic::Push => {
                    let val = self.read_operand(&insn, 0, write_code_iat_va)?;
                    self.push32(val)?;
                }
                Mnemonic::Pop => {
                    let val = self.pop32()?;
                    self.write_reg(insn.op_register(0), val)?;
                }
                Mnemonic::Mov => {
                    let val = self.read_operand(&insn, 1, write_code_iat_va)?;
                    match insn.op_kind(0) {
                        OpKind::Register => self.write_reg(insn.op_register(0), val)?,
                        OpKind::Memory => {
                            let va = self.effective_addr(&insn)?;
                            let w = Self::mem_width(&insn)?;
                            self.write_mem(va, w, val)?;
                        }
                        other => return Err(format!("unsupported mov dst {other:?}")),
                    }
                }
                Mnemonic::Lea => {
                    let va = self.effective_addr(&insn)?;
                    self.write_reg(insn.op_register(0), va)?;
                }
                Mnemonic::Xor => {
                    if insn.op_kind(0) == OpKind::Register
                        && insn.op_kind(1) == OpKind::Register
                        && insn.op_register(0) == insn.op_register(1)
                    {
                        self.write_reg(insn.op_register(0), 0)?;
                    } else {
                        let a = self.read_operand(&insn, 0, write_code_iat_va)?;
                        let b = self.read_operand(&insn, 1, write_code_iat_va)?;
                        self.write_reg(insn.op_register(0), a ^ b)?;
                    }
                }
                Mnemonic::Call => {
                    let target = self.read_operand(&insn, 0, write_code_iat_va)?;
                    if target == WRITE_CODE_SENTINEL {
                        let esp = self.regs[4];
                        let addr = self.read_mem(esp, 4, write_code_iat_va)? as usize;
                        let len = self.read_mem(esp + 4, 4, write_code_iat_va)? as usize;
                        let ptr = self.read_mem(esp + 8, 4, write_code_iat_va)?;
                        if addr + len > ROM_BUFFER_SIZE {
                            return Err(format!(
                                "WriteCodeMemory out of bounds: addr=0x{addr:x} len=0x{len:x}"
                            ));
                        }
                        let bytes = self.slice_mem(ptr, len)?.to_vec();
                        self.rom[addr..addr + len].copy_from_slice(&bytes);
                        self.write_count += 1;
                        self.regs[4] = esp.wrapping_add(12);
                    } else if target == chkstk_va {
                        self.regs[4] = self.regs[4].wrapping_sub(self.regs[0]);
                    } else if target == security_cookie_va {
                    } else {
                        return Err(format!("unexpected call target 0x{target:08x}"));
                    }
                }
                Mnemonic::Ret => {
                    self.eip = self.pop32()?;
                }
                other => {
                    return Err(format!(
                        "unsupported mnemonic {other:?} at 0x{:08x}",
                        insn.ip()
                    ));
                }
            }
        }
        Err(format!("step limit exceeded in function 0x{entry_va:08x}"))
    }
}

pub fn run_rom_init_x86(
    image: &mut [u8],
    image_base: u32,
    entry_vas: &[u32],
    write_code_iat_va: u32,
    chkstk_va: u32,
    security_cookie_va: u32,
) -> Result<[u8; ROM_BUFFER_SIZE], String> {
    if write_code_iat_va >= image_base {
        let off = (write_code_iat_va - image_base) as usize;
        if off + 4 <= image.len() {
            image[off..off + 4].copy_from_slice(&WRITE_CODE_SENTINEL.to_le_bytes());
        }
    }
    let mut runner = X86Runner::new(image, image_base);
    for &entry in entry_vas {
        runner.run_function(entry, write_code_iat_va, chkstk_va, security_cookie_va)?;
    }
    Ok(runner.rom)
}

pub fn extract_rom_from_exe(exe_bytes: &[u8]) -> Result<[u8; ROM_BUFFER_SIZE], String> {
    let pe = Pe32::parse(exe_bytes)?;
    let mut image = pe.map_image()?;
    run_rom_init_x86(
        &mut image,
        pe.image_base,
        &ROM_INIT_FUNCTIONS,
        WRITE_CODE_MEMORY_IAT_VA,
        CHKSTK_VA,
        SECURITY_CHECK_COOKIE_VA,
    )
}

use super::{Cpu, StopReason, PSW_C, PSW_HC, PSW_OV, PSW_S, PSW_Z};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsnKind {
    AluImm8,
    AluShiftReg8,
    BcdNeg,
    Extbw,
    LoadStore,
    ShiftImm4,
    BitOp,
    ReadCtrl,
    EaMove,
    WriteCtrl,
    BranchCond,
    AluImm7_16,
    AddSpImm8,
    MovPswImm8,
    PswFlagOp,
    Swi,
    BranchAbsInd,
    MulDiv,
    AluReg16,
    Lea,
    Nop,
    PushPop,
    RtRtiIncDec,
    MovDsrReg,
    MovDsrImm8,
    RearmDsr,
    InvalidBrk,
    Brk,
}

#[derive(Debug, Clone, Copy)]
pub struct DecodedInsn {
    pub kind: InsnKind,
    pub words: u8,
    pub op: u8,
    pub sub_op: u8,
    pub dir: u8,
    pub n: u8,
    pub m: u8,
    pub imm4: u8,
    pub bit_n: u8,
    pub imm8: u8,
    pub imm7: u8,
    pub disp6: u8,
    pub mask4: u8,
    pub snum: u8,
}

impl Default for DecodedInsn {
    fn default() -> Self {
        Self {
            kind: InsnKind::InvalidBrk,
            words: 1,
            op: 0,
            sub_op: 0,
            dir: 0,
            n: 0,
            m: 0,
            imm4: 0,
            bit_n: 0,
            imm8: 0,
            imm7: 0,
            disp6: 0,
            mask4: 0,
            snum: 0,
        }
    }
}

pub fn decode_word0(w: u16) -> DecodedInsn {
    let nib3 = ((w >> 12) & 0x0f) as u8;
    let nib2 = ((w >> 8) & 0x0f) as u8;
    let nib1 = ((w >> 4) & 0x0f) as u8;
    let nib0 = (w & 0x0f) as u8;
    let byte0 = (w & 0xff) as u8;

    let mut d = DecodedInsn::default();

    if nib3 < 8 {
        d.kind = InsnKind::AluImm8;
        d.op = nib3;
        d.n = nib2;
        d.imm8 = byte0;
        return d;
    }

    match nib3 {
        0x8 => {
            if nib0 != 0x0f {
                d.kind = InsnKind::AluShiftReg8;
                d.op = nib0;
                d.n = nib2;
                d.m = nib1;
            } else if (nib1 & 1) != 0 {
                d.kind = InsnKind::BcdNeg;
                d.op = nib1;
                d.n = nib2;
            } else {
                d.kind = InsnKind::Extbw;
                d.n = nib1;
            }
        }
        0x9 => match nib0 {
            0x0..=0x7 => {
                d.kind = InsnKind::LoadStore;
                d.op = nib0 & 1;
                d.dir = nib0 >> 1;
                d.n = nib2;
                d.m = nib1;
                d.sub_op = if d.dir >= 2 {
                    match nib1 {
                        3 => 0,
                        5 => 1,
                        _ => 2,
                    }
                } else {
                    match nib1 {
                        1 => {
                            d.words = 2;
                            6
                        }
                        3 => 0,
                        5 => 1,
                        _ => 2,
                    }
                };
            }
            0x8 | 0x9 => {
                d.kind = InsnKind::LoadStore;
                d.op = nib0 - 8;
                d.sub_op = 3;
                d.dir = 0;
                d.n = nib2;
                d.m = nib1;
                d.words = 2;
            }
            0xa..=0xe => {
                d.kind = InsnKind::ShiftImm4;
                d.op = nib0;
                d.n = nib2;
                d.imm4 = nib1;
            }
            0xf => {
                d.kind = InsnKind::MovDsrReg;
                d.n = nib1;
            }
            _ => {}
        },
        0xa => match nib0 {
            0x0..=0x2 => {
                d.kind = InsnKind::BitOp;
                d.op = nib0;
                d.bit_n = nib1;
                if nib1 >= 8 {
                    d.words = 2;
                } else {
                    d.n = nib2;
                }
            }
            0x3..=0x7 => {
                d.kind = InsnKind::ReadCtrl;
                d.op = nib0;
                d.n = nib2;
                d.m = nib1;
            }
            0x8 | 0x9 => {
                d.kind = InsnKind::LoadStore;
                d.op = nib0 - 8;
                d.sub_op = 3;
                d.dir = 1;
                d.n = nib2;
                d.m = nib1;
                d.words = 2;
            }
            0xa => {
                d.kind = InsnKind::EaMove;
                d.n = nib2;
                d.m = nib1;
            }
            0xb..=0xf => {
                d.kind = InsnKind::WriteCtrl;
                d.op = nib0;
                if nib0 == 0xd {
                    d.m = nib2;
                } else {
                    d.n = nib2;
                    d.m = nib1;
                }
            }
            _ => {}
        },
        0xb => {
            d.kind = InsnKind::LoadStore;
            d.op = nib1 >> 3;
            d.sub_op = if (nib1 & 0x04) != 0 { 5 } else { 4 };
            d.dir = 1;
            d.n = nib2;
            d.disp6 = byte0 & 0x3f;
        }
        0xc => {
            d.kind = InsnKind::BranchCond;
            d.op = nib2;
            d.imm8 = byte0;
        }
        0xd => {
            d.kind = InsnKind::LoadStore;
            d.op = nib1 >> 3;
            d.sub_op = if (nib1 & 0x04) != 0 { 5 } else { 4 };
            d.dir = 0;
            d.n = nib2;
            d.disp6 = byte0 & 0x3f;
        }
        0xe => {
            if (nib2 & 1) == 0 {
                d.kind = InsnKind::AluImm7_16;
                d.op = nib1 >> 3;
                d.n = nib2;
                d.imm7 = byte0 & 0x7f;
            } else {
                match nib2 {
                    0x1 => {
                        d.kind = InsnKind::AddSpImm8;
                        d.imm8 = byte0;
                    }
                    0x3 => {
                        d.kind = InsnKind::MovDsrImm8;
                        d.imm8 = byte0;
                    }
                    0x5 => {
                        d.kind = InsnKind::Swi;
                        d.snum = byte0 & 0x3f;
                    }
                    0x9 => {
                        d.kind = InsnKind::MovPswImm8;
                        d.imm8 = byte0;
                    }
                    0xb | 0xd => {
                        d.kind = InsnKind::PswFlagOp;
                        d.op = nib0;
                    }
                    _ => d.kind = InsnKind::InvalidBrk,
                }
            }
        }
        0xf => match nib0 {
            0x0..=0x3 => {
                d.kind = InsnKind::BranchAbsInd;
                d.op = nib0;
                if nib0 < 2 {
                    d.words = 2;
                    d.imm7 = nib2;
                } else {
                    d.m = nib1;
                }
            }
            0x4 | 0x9 => {
                d.kind = InsnKind::MulDiv;
                d.op = nib0;
                d.n = nib2;
                d.m = nib1;
            }
            0x5..=0x7 => {
                d.kind = InsnKind::AluReg16;
                d.op = nib0;
                d.n = nib2;
                d.m = nib1;
            }
            0xa..=0xc => {
                d.kind = InsnKind::Lea;
                d.op = nib0;
                d.m = nib1;
                if nib0 == 0xb || nib0 == 0xc {
                    d.words = 2;
                }
            }
            0xd => {
                d.kind = InsnKind::Nop;
                if nib1 < 8 {
                    d.kind = InsnKind::InvalidBrk;
                } else {
                    d.op = nib1;
                    d.m = nib2;
                }
            }
            0xe => {
                d.kind = InsnKind::PushPop;
                d.op = nib1;
                if nib1 < 8 {
                    d.n = nib2;
                } else {
                    d.mask4 = nib2;
                }
            }
            0xf => {
                if nib2 == 0x0e {
                    if nib1 == 0x9 {
                        d.kind = InsnKind::RearmDsr;
                    } else if nib1 == 0xf {
                        d.kind = InsnKind::InvalidBrk;
                    } else {
                        d.kind = InsnKind::RtRtiIncDec;
                        d.op = nib1;
                    }
                } else if nib2 == 0x0f && nib1 == 0x0f {
                    d.kind = InsnKind::Brk;
                } else {
                    d.kind = InsnKind::InvalidBrk;
                }
            }
            _ => d.kind = InsnKind::InvalidBrk,
        },
        _ => {}
    }

    d
}

fn alu_8bit(cpu: &mut Cpu, op: u8, n: u8, rhs: u8) {
    let lhs = cpu.r[usize::from(n & 0x0f)];
    let set_zs = |cpu: &mut Cpu, res: u8| {
        cpu.set_flag(PSW_Z, res == 0);
        cpu.set_flag(PSW_S, (res & 0x80) != 0);
    };
    let signed_ov_add = |a: u8, b: u8, r: u8| ((!(a ^ b)) & (a ^ r) & 0x80) != 0;
    let signed_ov_sub = |a: u8, b: u8, r: u8| (((a ^ b) & (a ^ r)) & 0x80) != 0;

    match op {
        0 => {
            cpu.r[usize::from(n & 0x0f)] = rhs;
            set_zs(cpu, rhs);
        }
        1 => {
            let sum = u16::from(lhs) + u16::from(rhs);
            let res = sum as u8;
            cpu.r[usize::from(n & 0x0f)] = res;
            cpu.set_flag(PSW_C, sum > 0xff);
            set_zs(cpu, res);
            cpu.set_flag(PSW_OV, signed_ov_add(lhs, rhs, res));
            cpu.set_flag(PSW_HC, (lhs & 0x0f) + (rhs & 0x0f) > 0x0f);
        }
        2 => {
            let res = lhs & rhs;
            cpu.r[usize::from(n & 0x0f)] = res;
            set_zs(cpu, res);
        }
        3 => {
            let res = lhs | rhs;
            cpu.r[usize::from(n & 0x0f)] = res;
            set_zs(cpu, res);
        }
        4 => {
            let res = lhs ^ rhs;
            cpu.r[usize::from(n & 0x0f)] = res;
            set_zs(cpu, res);
        }
        5 => {
            let c = u16::from(cpu.flag_c());
            let prev_z = cpu.flag_z();
            let sum = u16::from(lhs) + u16::from(rhs) + c;
            let res = sum as u8;
            cpu.r[usize::from(n & 0x0f)] = res;
            cpu.set_flag(PSW_C, sum > 0xff);
            cpu.set_flag(PSW_Z, prev_z && res == 0);
            cpu.set_flag(PSW_S, (res & 0x80) != 0);
            cpu.set_flag(PSW_OV, signed_ov_add(lhs, rhs, res));
            cpu.set_flag(PSW_HC, (lhs & 0x0f) + (rhs & 0x0f) + (c as u8) > 0x0f);
        }
        6 => {
            let diff = i16::from(lhs) - i16::from(rhs);
            let res = diff as u8;
            cpu.set_flag(PSW_C, diff < 0);
            set_zs(cpu, res);
            cpu.set_flag(PSW_OV, signed_ov_sub(lhs, rhs, res));
            cpu.set_flag(PSW_HC, (lhs & 0x0f) < (rhs & 0x0f));
        }
        7 => {
            let diff = i16::from(lhs) - i16::from(rhs);
            let res = diff as u8;
            cpu.r[usize::from(n & 0x0f)] = res;
            cpu.set_flag(PSW_C, diff < 0);
            set_zs(cpu, res);
            cpu.set_flag(PSW_OV, signed_ov_sub(lhs, rhs, res));
            cpu.set_flag(PSW_HC, (lhs & 0x0f) < (rhs & 0x0f));
        }
        8 | 9 => {
            let c = i16::from(cpu.flag_c());
            let prev_z = cpu.flag_z();
            let diff = i16::from(lhs) - i16::from(rhs) - c;
            let res = diff as u8;
            if op == 9 {
                cpu.r[usize::from(n & 0x0f)] = res;
            }
            cpu.set_flag(PSW_C, diff < 0);
            cpu.set_flag(PSW_Z, prev_z && res == 0);
            cpu.set_flag(PSW_S, (res & 0x80) != 0);
            cpu.set_flag(PSW_OV, signed_ov_sub(lhs, rhs, res));
            cpu.set_flag(PSW_HC, i16::from(lhs & 0x0f) < i16::from(rhs & 0x0f) + c);
        }
        _ => {}
    }
}

fn shift_8bit(cpu: &mut Cpu, op: u8, n: u8, count_raw: u8) {
    if count_raw == 0 {
        return;
    }
    let cnt = u32::from(count_raw & 0x07);
    let idx = usize::from(n & 0x0f);
    let val = cpu.r[idx];

    match op {
        0x0a => {
            let wide = u16::from(val) << cnt;
            cpu.r[idx] = wide as u8;
            cpu.set_flag(PSW_C, (wide & 0x100) != 0);
        }
        0x0b => {
            let prev_idx = if idx == 0 { 15 } else { idx - 1 };
            let wide = ((u32::from(val) << 8) | u32::from(cpu.r[prev_idx])) << cnt;
            cpu.r[idx] = (wide >> 8) as u8;
            cpu.set_flag(PSW_C, (wide & 0x10000) != 0);
        }
        0x0c => {
            let carry = if cnt > 0 {
                ((val >> (cnt - 1)) & 1) != 0
            } else {
                false
            };
            cpu.r[idx] = val.wrapping_shr(cnt);
            cpu.set_flag(PSW_C, carry);
        }
        0x0d => {
            let next_idx = if idx == 15 { 0 } else { idx + 1 };
            let wide = (u32::from(cpu.r[next_idx]) << 8) | u32::from(val);
            let carry = if cnt > 0 {
                ((wide >> (cnt - 1)) & 1) != 0
            } else {
                false
            };
            cpu.r[idx] = (wide.wrapping_shr(cnt)) as u8;
            cpu.set_flag(PSW_C, carry);
        }
        0x0e => {
            let carry = if cnt > 0 {
                ((val >> (cnt - 1)) & 1) != 0
            } else {
                false
            };
            let res = ((val as i8) >> cnt) as u8;
            cpu.r[idx] = res;
            cpu.set_flag(PSW_C, carry);
        }
        _ => {}
    }
}

fn alu_16bit(cpu: &mut Cpu, op: u8, n: u8, rhs_u16: u16, imm7_mode: bool) {
    if imm7_mode {
        let imm7 = (rhs_u16 as u8) & 0x7f;
        let sext = if (imm7 & 0x40) != 0 {
            u16::from(imm7) | 0xff80
        } else {
            u16::from(imm7)
        };
        if op == 0 {
            cpu.set_er(n, sext);
            cpu.set_flag(PSW_Z, sext == 0);
            cpu.set_flag(PSW_S, (sext & 0x8000) != 0);
        } else {
            let lhs = cpu.er(n);
            let sum = u32::from(lhs) + u32::from(sext);
            let res = sum as u16;
            cpu.set_er(n, res);
            cpu.set_flag(PSW_C, sum > 0xffff);
            cpu.set_flag(PSW_Z, res == 0);
            cpu.set_flag(PSW_S, (res & 0x8000) != 0);
            let ov = (((!(lhs ^ sext)) & (lhs ^ res)) & 0x8000) != 0;
            cpu.set_flag(PSW_OV, ov);
            cpu.set_flag(PSW_HC, (lhs & 0x0fff) + (sext & 0x0fff) > 0x0fff);
        }
        return;
    }

    let lhs = cpu.er(n);
    match op {
        5 => {
            cpu.set_er(n, rhs_u16);
            cpu.set_flag(PSW_Z, rhs_u16 == 0);
            cpu.set_flag(PSW_S, (rhs_u16 & 0x8000) != 0);
        }
        6 => {
            let sum = u32::from(lhs) + u32::from(rhs_u16);
            let res = sum as u16;
            cpu.set_er(n, res);
            cpu.set_flag(PSW_C, sum > 0xffff);
            cpu.set_flag(PSW_Z, res == 0);
            cpu.set_flag(PSW_S, (res & 0x8000) != 0);
            let ov = (((!(lhs ^ rhs_u16)) & (lhs ^ res)) & 0x8000) != 0;
            cpu.set_flag(PSW_OV, ov);
            cpu.set_flag(PSW_HC, (lhs & 0x0fff) + (rhs_u16 & 0x0fff) > 0x0fff);
        }
        7 => {
            let diff = i32::from(lhs) - i32::from(rhs_u16);
            let res = diff as u16;
            cpu.set_flag(PSW_C, diff < 0);
            cpu.set_flag(PSW_Z, res == 0);
            cpu.set_flag(PSW_S, (res & 0x8000) != 0);
            let ov = (((lhs ^ rhs_u16) & (lhs ^ res)) & 0x8000) != 0;
            cpu.set_flag(PSW_OV, ov);
            cpu.set_flag(PSW_HC, (lhs & 0x0fff) < (rhs_u16 & 0x0fff));
        }
        _ => {}
    }
}

fn cond_satisfied(cpu: &Cpu, cond: u8) -> bool {
    let c = cpu.flag_c();
    let z = cpu.flag_z();
    let s = cpu.flag_s();
    let ov = cpu.flag_ov();
    match cond {
        0x0 => !c,
        0x1 => c,
        0x2 => !c && !z,
        0x3 => c || z,
        0x4 => ov == s,
        0x5 => ov != s,
        0x6 => ov == s && !z,
        0x7 => ov != s || z,
        0x8 => !z,
        0x9 => z,
        0xa => !ov,
        0xb => ov,
        0xc => !s,
        0xd => s,
        0xe => true,
        _ => false,
    }
}

fn push_u8(cpu: &mut Cpu, val: u8) {
    cpu.sp = cpu.sp.wrapping_sub(2);
    cpu.mem.write_data_u8(0, cpu.sp, val);
}

fn push_u16(cpu: &mut Cpu, val: u16) {
    cpu.sp = cpu.sp.wrapping_sub(2);
    cpu.mem.write_data_u16(0, cpu.sp, val);
}

fn pop_u16(cpu: &mut Cpu) -> u16 {
    let v = cpu.mem.read_data_u16(0, cpu.sp);
    cpu.sp = cpu.sp.wrapping_add(2);
    v
}

pub fn execute(
    cpu: &mut Cpu,
    d: &DecodedInsn,
    word1: u16,
    next_pc: u16,
    branched: &mut bool,
    stop: &mut Option<StopReason>,
) {
    match d.kind {
        InsnKind::AluImm8 => alu_8bit(cpu, d.op, d.n, d.imm8),
        InsnKind::AluShiftReg8 => {
            let rhs = cpu.r[usize::from(d.m & 0x0f)];
            if d.op <= 9 {
                alu_8bit(cpu, d.op, d.n, rhs);
            } else {
                shift_8bit(cpu, d.op, d.n, rhs);
            }
        }
        InsnKind::BcdNeg => {
            let idx = usize::from(d.n & 0x0f);
            let orig = cpu.r[idx];
            match d.op {
                1 => {
                    let lo = orig & 0x0f;
                    let hi = orig >> 4;
                    let mut c = cpu.flag_c();
                    let hc = cpu.flag_hc();
                    let adj = if !c {
                        if lo <= 9 {
                            if !hc && hi <= 9 {
                                0x00
                            } else if hc {
                                if hi <= 9 {
                                    0x06
                                } else {
                                    c = true;
                                    0x66
                                }
                            } else {
                                c = true;
                                0x60
                            }
                        } else if (!hc && hi <= 8) || (hc && hi <= 9) {
                            0x06
                        } else {
                            c = true;
                            0x66
                        }
                    } else if !hc && lo <= 9 {
                        0x60
                    } else {
                        0x66
                    };
                    let sum = u16::from(orig) + u16::from(adj);
                    let res = sum as u8;
                    cpu.r[idx] = res;
                    cpu.set_flag(PSW_C, c);
                    cpu.set_flag(PSW_Z, res == 0);
                    cpu.set_flag(PSW_S, (res & 0x80) != 0);
                    cpu.set_flag(PSW_HC, lo + (adj & 0x0f) > 0x0f);
                }
                3 => {
                    let lo = orig & 0x0f;
                    let hi = orig >> 4;
                    let mut c = cpu.flag_c();
                    let hc = cpu.flag_hc();
                    let adj: u8 = if !c && hi <= 9 {
                        if !hc && lo <= 9 {
                            0x00
                        } else {
                            0x06
                        }
                    } else if !hc && lo <= 9 {
                        0x60
                    } else {
                        0x66
                    };
                    if !c && orig < adj {
                        c = true;
                    }
                    let res = orig.wrapping_sub(adj);
                    cpu.r[idx] = res;
                    cpu.set_flag(PSW_C, c);
                    cpu.set_flag(PSW_Z, res == 0);
                    cpu.set_flag(PSW_S, (res & 0x80) != 0);
                    cpu.set_flag(PSW_HC, lo < (adj & 0x0f));
                }
                5 => {
                    let res = (!orig).wrapping_add(1);
                    cpu.r[idx] = res;
                    cpu.set_flag(PSW_C, orig != 0);
                    cpu.set_flag(PSW_Z, res == 0);
                    cpu.set_flag(PSW_S, (res & 0x80) != 0);
                    cpu.set_flag(PSW_OV, orig == 0x80);
                    cpu.set_flag(PSW_HC, (orig & 0x0f) != 0);
                }
                _ => {}
            }
        }
        InsnKind::Extbw => {
            let idx = usize::from(d.n & 0x0f);
            let lo = cpu.r[idx];
            let hi = if (lo & 0x80) != 0 { 0xff } else { 0x00 };
            let next_idx = if idx == 15 { 0 } else { idx + 1 };
            cpu.r[next_idx] = hi;
            cpu.set_flag(PSW_Z, lo == 0);
            cpu.set_flag(PSW_S, hi != 0);
        }
        InsnKind::LoadStore => {
            let mut addr: u16 = match d.sub_op {
                0 => cpu.ea,
                1 => {
                    let old = cpu.ea;
                    let masked = if d.dir > 0 { old & 0xfffe } else { old };
                    cpu.ea = masked.wrapping_add(1u16 << d.dir);
                    old
                }
                2 => cpu.er(d.m),
                3 => cpu.er(d.m).wrapping_add(word1),
                4 => {
                    let s6 = i16::from((d.disp6 as i8) << 2) >> 2;
                    cpu.er(12).wrapping_add(s6 as u16)
                }
                5 => {
                    let s6 = i16::from((d.disp6 as i8) << 2) >> 2;
                    cpu.er(14).wrapping_add(s6 as u16)
                }
                6 => word1,
                _ => 0,
            };
            if d.dir > 0 {
                addr &= 0xfffe;
            }
            let seg = cpu.active_data_seg();
            let count = 1usize << d.dir;
            if d.op == 0 {
                let mut nz = false;
                let mut last_byte = 0u8;
                for rn in (d.n..).take(count) {
                    let b = cpu.mem.read_data_u8(seg, addr);
                    cpu.write_reg(rn, u16::from(b));
                    nz |= b != 0;
                    last_byte = b;
                    if addr == 0xffff || rn == 0x0f {
                        break;
                    }
                    addr += 1;
                }
                cpu.set_flag(PSW_Z, !nz);
                cpu.set_flag(PSW_S, (last_byte & 0x80) != 0);
            } else {
                for rn in (d.n..).take(count) {
                    let b = cpu.r[usize::from(rn & 0x0f)];
                    cpu.mem.write_data_u8(seg, addr, b);
                    if addr == 0xffff || rn == 0x0f {
                        break;
                    }
                    addr += 1;
                }
            }
        }
        InsnKind::ShiftImm4 => {
            shift_8bit(cpu, d.op, d.n, d.imm4);
        }
        InsnKind::BitOp => {
            if d.bit_n < 8 {
                let idx = usize::from(d.n & 0x0f);
                let mask = 1u8 << d.bit_n;
                let val = cpu.r[idx];
                cpu.set_flag(PSW_Z, (val & mask) == 0);
                if d.op == 0 {
                    cpu.r[idx] = val | mask;
                } else if d.op == 2 {
                    cpu.r[idx] = val & !mask;
                }
            } else {
                let bit = d.bit_n - 8;
                let mask = 1u8 << bit;
                let seg = cpu.active_data_seg();
                let val = cpu.mem.read_data_u8(seg, word1);
                cpu.set_flag(PSW_Z, (val & mask) == 0);
                if d.op == 0 {
                    cpu.mem.write_data_u8(seg, word1, val | mask);
                } else if d.op == 2 {
                    cpu.mem.write_data_u8(seg, word1, val & !mask);
                }
            }
        }
        InsnKind::ReadCtrl => {
            let el = cpu.elevel();
            match d.op {
                3 => cpu.r[usize::from(d.n & 0x0f)] = cpu.psw,
                4 => {
                    cpu.r[usize::from(d.n & 0x0f)] = if el == 0 {
                        0xff
                    } else {
                        cpu.read_reg(0x1a + el) as u8
                    };
                }
                5 => {
                    let v = cpu.read_reg(0x11 + el);
                    cpu.set_er(d.n, v);
                }
                7 => {
                    cpu.r[usize::from(d.n & 0x0f)] = cpu.read_reg(0x16 + el) as u8;
                }
                _ => {}
            }
        }
        InsnKind::EaMove => {
            if (d.m & 1) == 0 {
                cpu.sp = cpu.er(d.m);
            } else {
                let sp = cpu.sp;
                cpu.set_er(d.n, sp);
            }
        }
        InsnKind::WriteCtrl => {
            let el = cpu.elevel();
            match d.op {
                0x0b => cpu.psw = cpu.r[usize::from(d.m & 0x0f)],
                0x0c => {
                    if el != 0 {
                        let v = cpu.r[usize::from(d.m & 0x0f)];
                        cpu.write_reg(0x1a + el, u16::from(v));
                    }
                }
                0x0d => {
                    let v = cpu.er(d.m);
                    cpu.write_reg(0x11 + el, v);
                }
                0x0f => {
                    let v = cpu.r[usize::from(d.m & 0x0f)];
                    cpu.write_reg(0x16 + el, u16::from(v));
                }
                _ => {}
            }
        }
        InsnKind::BranchCond => {
            if cond_satisfied(cpu, d.op) {
                let off = i16::from(d.imm8 as i8).wrapping_mul(2);
                cpu.pc = next_pc.wrapping_add(off as u16);
                *branched = true;
            }
        }
        InsnKind::AluImm7_16 => {
            alu_16bit(cpu, d.op, d.n, u16::from(d.imm7), true);
        }
        InsnKind::AddSpImm8 => {
            let off = i16::from(d.imm8 as i8);
            cpu.sp = cpu.sp.wrapping_add(off as u16);
        }
        InsnKind::MovPswImm8 => {
            cpu.psw = d.imm8;
        }
        InsnKind::PswFlagOp => match d.op {
            0 => cpu.set_flag(crate::nxu8::PSW_MIE, true),
            7 => cpu.set_flag(crate::nxu8::PSW_MIE, false),
            8 => cpu.set_flag(PSW_C, true),
            0x0f => cpu.set_flag(PSW_C, false),
            _ => {}
        },
        InsnKind::Swi => {
            cpu.epsw2 = cpu.psw;
            cpu.set_elevel(2);
            cpu.elr2 = next_pc;
            cpu.ecsr2 = cpu.csr;
            cpu.csr = 0;
            cpu.set_flag(crate::nxu8::PSW_MIE, false);
            cpu.pc = cpu.mem.read_code_u16(0, 0x0080 + u16::from(d.snum) * 2);
            *branched = true;
        }
        InsnKind::BranchAbsInd => match d.op {
            0 => {
                cpu.csr = d.imm7 & 0x0f;
                cpu.pc = word1;
                *branched = true;
            }
            1 => {
                cpu.lcsr = cpu.csr;
                cpu.csr = d.imm7 & 0x0f;
                cpu.lr = next_pc;
                cpu.pc = word1;
                *branched = true;
            }
            2 => {
                cpu.pc = cpu.er(d.m);
                *branched = true;
            }
            3 => {
                cpu.lr = next_pc;
                cpu.lcsr = cpu.csr;
                cpu.pc = cpu.er(d.m);
                *branched = true;
            }
            _ => {}
        },
        InsnKind::MulDiv => {
            let lhs_byte = cpu.r[usize::from(d.n & 0x0f)];
            let rhs_byte = cpu.r[usize::from(d.m & 0x0f)];
            if d.op == 4 {
                let prod = u16::from(lhs_byte) * u16::from(rhs_byte);
                cpu.set_er(d.n, prod);
                cpu.set_flag(PSW_Z, prod == 0);
            } else {
                let dividend = cpu.er(d.n);
                if rhs_byte == 0 {
                    cpu.set_flag(PSW_C, true);
                    cpu.set_flag(PSW_Z, dividend == 0);
                } else {
                    let div = u16::from(rhs_byte);
                    let quot = dividend / div;
                    let rem = (dividend % div) as u8;
                    cpu.set_er(d.n, quot);
                    cpu.r[usize::from(d.m & 0x0f)] = rem;
                    cpu.set_flag(PSW_C, false);
                    cpu.set_flag(PSW_Z, quot == 0);
                }
            }
        }
        InsnKind::AluReg16 => {
            let rhs = cpu.er(d.m);
            alu_16bit(cpu, d.op, d.n, rhs, false);
        }
        InsnKind::Lea => {
            cpu.ea = match d.op {
                0x0a => cpu.er(d.m),
                0x0b => cpu.er(d.m).wrapping_add(word1),
                0x0c => word1,
                _ => cpu.ea,
            };
        }
        InsnKind::Nop => {}
        InsnKind::PushPop => match d.op {
            0x0..=0x3 => {
                let cnt = 1usize << d.op;
                let mut sp = cpu.sp;
                for i in 0..cnt {
                    let v = cpu.mem.read_data_u8(0, sp.wrapping_add(i as u16));
                    cpu.write_reg(d.n.wrapping_add(i as u8), u16::from(v));
                }
                cpu.sp = sp.wrapping_add(if cnt == 1 { 2 } else { cnt as u16 });
                sp = cpu.sp;
                let _ = sp;
            }
            0x4..=0x7 => {
                let cnt = 1usize << (d.op - 4);
                let step_back = if cnt == 1 { 2 } else { cnt as u16 };
                cpu.sp = cpu.sp.wrapping_sub(step_back);
                let base = cpu.sp;
                for i in 0..cnt {
                    let v = cpu.read_reg(d.n.wrapping_add(i as u8)) as u8;
                    cpu.mem.write_data_u8(0, base.wrapping_add(i as u16), v);
                }
            }
            0x8 => {
                if (d.mask4 & 0x01) != 0 {
                    cpu.ea = pop_u16(cpu);
                }
                if (d.mask4 & 0x08) != 0 {
                    cpu.lr = pop_u16(cpu);
                    cpu.lcsr = (pop_u16(cpu) as u8) & 0x0f;
                }
                if (d.mask4 & 0x04) != 0 {
                    cpu.psw = pop_u16(cpu) as u8;
                }
                if (d.mask4 & 0x02) != 0 {
                    cpu.pc = pop_u16(cpu);
                    cpu.csr = (pop_u16(cpu) as u8) & 0x0f;
                    *branched = true;
                }
            }
            0x0c => {
                let el = cpu.elevel();
                if (d.mask4 & 0x02) != 0 {
                    let ecsrv = cpu.read_reg(0x16 + el) as u8;
                    push_u8(cpu, ecsrv);
                    let elrv = cpu.read_reg(0x11 + el);
                    push_u16(cpu, elrv);
                }
                if (d.mask4 & 0x04) != 0 {
                    let epswv = if el == 0 {
                        0xff
                    } else {
                        cpu.read_reg(0x1a + el) as u8
                    };
                    push_u8(cpu, epswv);
                }
                if (d.mask4 & 0x08) != 0 {
                    push_u8(cpu, cpu.lcsr);
                    push_u16(cpu, cpu.lr);
                }
                if (d.mask4 & 0x01) != 0 {
                    let ea = cpu.ea;
                    push_u16(cpu, ea);
                }
            }
            _ => {}
        },
        InsnKind::RtRtiIncDec => match d.op {
            0x0 => {
                let el = cpu.elevel();
                cpu.csr = cpu.read_reg(0x16 + el) as u8;
                cpu.pc = cpu.read_reg(0x11 + el);
                cpu.psw = cpu.read_reg(0x1a + el) as u8;
                *branched = true;
            }
            0x1 => {
                cpu.csr = cpu.lcsr;
                cpu.pc = cpu.lr;
                *branched = true;
            }
            0x2 | 0x3 => {
                let seg = cpu.active_data_seg();
                let ea = cpu.ea;
                let cur = cpu.mem.read_data_u8(seg, ea);
                let (next, ov) = if d.op == 2 {
                    (cur.wrapping_add(1), cur == 0x7f)
                } else {
                    (cur.wrapping_sub(1), cur == 0x80)
                };
                cpu.mem.write_data_u8(seg, ea, next);
                cpu.set_flag(PSW_Z, next == 0);
                cpu.set_flag(PSW_S, (next & 0x80) != 0);
                cpu.set_flag(PSW_OV, ov);
            }
            0x0c => {
                let c = cpu.flag_c();
                cpu.set_flag(PSW_C, !c);
            }
            _ => {}
        },
        InsnKind::MovDsrReg => {
            cpu.dsr = cpu.r[usize::from(d.n & 0x0f)];
            cpu.dsr_active = 2;
        }
        InsnKind::MovDsrImm8 => {
            cpu.dsr = d.imm8;
            cpu.dsr_active = 2;
        }
        InsnKind::RearmDsr => {
            cpu.dsr_active = 2;
        }
        InsnKind::InvalidBrk => {
            *stop = Some(StopReason::Brk);
        }
        InsnKind::Brk => {
            if cpu.elevel() >= 2 {
                cpu.reset();
                *branched = true;
            } else {
                cpu.elr2 = next_pc;
                cpu.ecsr2 = cpu.csr;
                cpu.csr = 0;
                cpu.epsw2 = cpu.psw;
                cpu.set_elevel(2);
                cpu.pc = cpu.mem.read_code_u16(0, 0x0004);
                *branched = true;
            }
        }
    }
}

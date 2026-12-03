pub mod lcd;

use crate::nxu8::interrupts::{IRQ_TM0_BIT, IRQ_XI0_BIT};
use crate::nxu8::{Cpu, StopReason};
use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub ko: u8,
    pub ki: u8,
    pub pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostEvent {
    Key(KeyEvent),
    Shutdown,
}

pub struct SharedHostState {
    pub queue: Mutex<HostQueue>,
    pub cv: Condvar,
    pub vram: Mutex<[u8; 0x200]>,
    pub powered_off: Mutex<bool>,
    pub on_repaint: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl fmt::Debug for SharedHostState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SharedHostState")
            .field("queue", &self.queue)
            .field("powered_off", &self.powered_off)
            .finish()
    }
}

impl Default for SharedHostState {
    fn default() -> Self {
        Self {
            queue: Mutex::new(HostQueue::default()),
            cv: Condvar::new(),
            vram: Mutex::new([0u8; 0x200]),
            powered_off: Mutex::new(false),
            on_repaint: Mutex::new(None),
        }
    }
}

#[derive(Debug, Default)]
pub struct HostQueue {
    pub keys: VecDeque<(u8, u8)>,
    pub shutdown: bool,
}

impl SharedHostState {
    pub fn set_repaint_callback(&self, cb: Arc<dyn Fn() + Send + Sync>) {
        *self.on_repaint.lock().unwrap() = Some(cb);
    }

    pub fn push(&self, ev: HostEvent) {
        let mut q = self.queue.lock().unwrap();
        match ev {
            HostEvent::Key(k) if k.pressed => q.keys.push_back((k.ko, k.ki)),
            HostEvent::Key(_) => {}
            HostEvent::Shutdown => q.shutdown = true,
        }
        self.cv.notify_all();
    }

    pub fn snapshot_vram(&self, vram: &[u8]) {
        {
            let mut dst = self.vram.lock().unwrap();
            dst.copy_from_slice(&vram[..0x200]);
        }
        if let Some(cb) = self.on_repaint.lock().unwrap().as_ref().cloned() {
            cb();
        }
    }
}

#[inline]
pub fn is_on_key(ko: u8, ki: u8) -> bool {
    ko == 0 && ki == 0
}

#[inline]
pub fn is_ac_key(ko: u8, ki: u8) -> bool {
    ko == 4 && ki == 0x10
}

#[inline]
pub fn timer_wait_ms(count: u16) -> u64 {
    if count == 0 {
        1
    } else {
        (f64::from(count) * 0.105).trunc() as u64
    }
}

pub struct Emulator {
    pub cpu: Cpu,
    pub shared: Arc<SharedHostState>,
    pub max_steps_per_stop: u64,
    pub key_wait_step: Duration,
}

impl Emulator {
    pub fn new(rom: Vec<u8>) -> Self {
        Self {
            cpu: Cpu::new(rom),
            shared: Arc::new(SharedHostState::default()),
            max_steps_per_stop: 5_000_000,
            key_wait_step: Duration::from_millis(15),
        }
    }

    pub fn push_host_event(&self, ev: HostEvent) {
        self.shared.push(ev);
    }

    fn snapshot_lcd(&self) {
        self.shared.snapshot_vram(self.cpu.mem.vram());
    }

    pub fn run_until_stop_callback(&mut self) -> Result<u8, String> {
        let mut steps = 0u64;
        loop {
            if steps >= self.max_steps_per_stop {
                return Err(format!(
                    "CPU exceeded {steps} steps without entering STOP (PC={:#06x}, CSR={})",
                    self.cpu.pc, self.cpu.csr
                ));
            }
            steps += 1;
            let outcome = self.cpu.step()?;
            match outcome.stop {
                None => {}
                Some(StopReason::Halt) => {
                    if self.shared.queue.lock().unwrap().shutdown {
                        return Err("shutdown requested".into());
                    }
                    if !self.cpu.check_interrupts() {
                        return Err(format!(
                            "CPU entered HALT with no pending interrupt at CSR:PC = {}:{:#06x}",
                            self.cpu.csr, self.cpu.pc
                        ));
                    }
                }
                Some(StopReason::Brk) => {
                    return Err(format!(
                        "CPU halted with invalid instruction / BRK at CSR:PC = {}:{:#06x}",
                        self.cpu.csr, self.cpu.pc
                    ));
                }
                Some(StopReason::Stop) => {
                    let code = self.cpu.mem.read_data_u8(0, 0x8e00);
                    self.handle_stop_callback(code)?;
                    return Ok(code);
                }
            }
        }
    }

    fn handle_stop_callback(&mut self, code: u8) -> Result<(), String> {
        match code {
            1 => {
                self.snapshot_lcd();
                let deadline = Instant::now() + self.key_wait_step.saturating_mul(30);
                let mut q = self.shared.queue.lock().unwrap();
                loop {
                    if q.shutdown {
                        return Err("shutdown requested".into());
                    }
                    if let Some((ko, ki)) = q.keys.pop_front() {
                        drop(q);
                        if is_on_key(ko, ki) {
                            self.reset_from_on_key();
                        } else {
                            self.cpu.mem.write_data_u8(0, 0x8e01, ko);
                            self.cpu.mem.write_data_u8(0, 0x8e02, ki);
                            self.cpu.raise_irq_bit(0xf014, IRQ_XI0_BIT);
                            self.cpu.check_interrupts();
                        }
                        return Ok(());
                    }
                    let now = Instant::now();
                    if now >= deadline {
                        break;
                    }
                    let (guard, _) = self.shared.cv.wait_timeout(q, deadline - now).unwrap();
                    q = guard;
                }
                drop(q);
                self.cpu.mem.write_data_u8(0, 0x8e01, 0);
                self.cpu.mem.write_data_u8(0, 0x8e02, 0);
                self.cpu.raise_irq_bit(0xf014, IRQ_TM0_BIT);
                self.cpu.check_interrupts();
                Ok(())
            }
            2 => {
                self.snapshot_lcd();
                let mut ac_pressed = 0u8;
                {
                    let mut q = self.shared.queue.lock().unwrap();
                    if let Some((ko, ki)) = q.keys.pop_front() {
                        if is_ac_key(ko, ki) {
                            q.keys.clear();
                            ac_pressed = 1;
                        }
                    }
                }
                self.cpu.mem.write_data_u8(0, 0x8e00, ac_pressed);
                self.cpu.raise_irq_bit(0xf014, IRQ_TM0_BIT);
                self.cpu.check_interrupts();
                Ok(())
            }
            3 => {
                *self.shared.powered_off.lock().unwrap() = true;
                self.snapshot_lcd();
                let mut q = self.shared.queue.lock().unwrap();
                loop {
                    if q.shutdown {
                        return Err("shutdown requested".into());
                    }
                    if let Some((ko, ki)) = q.keys.pop_front() {
                        if is_on_key(ko, ki) {
                            drop(q);
                            *self.shared.powered_off.lock().unwrap() = false;
                            self.reset_from_on_key();
                            return Ok(());
                        }
                    }
                    q = self.shared.cv.wait(q).unwrap();
                }
            }
            4 => {
                self.snapshot_lcd();
                self.cpu.raise_irq_bit(0xf014, IRQ_TM0_BIT);
                self.cpu.check_interrupts();
                Ok(())
            }
            _ => {
                let lo = self.cpu.mem.read_data_u8(0, 0xf020);
                let hi = self.cpu.mem.read_data_u8(0, 0xf021);
                let count = u16::from_le_bytes([lo, hi]);
                let ms = timer_wait_ms(count);
                if ms == 0 {
                    if self.shared.queue.lock().unwrap().shutdown {
                        return Err("shutdown requested".into());
                    }
                    std::thread::yield_now();
                } else {
                    let deadline = Instant::now() + Duration::from_millis(ms);
                    let mut q = self.shared.queue.lock().unwrap();
                    loop {
                        if q.shutdown {
                            return Err("shutdown requested".into());
                        }
                        let now = Instant::now();
                        if now >= deadline {
                            break;
                        }
                        let (guard, _) = self.shared.cv.wait_timeout(q, deadline - now).unwrap();
                        q = guard;
                    }
                }
                self.cpu.mem.write_data_u8(0, 0x8e01, 0);
                self.cpu.mem.write_data_u8(0, 0x8e02, 0);
                self.cpu.raise_irq_bit(0xf014, IRQ_TM0_BIT);
                self.cpu.check_interrupts();
                Ok(())
            }
        }
    }

    fn reset_from_on_key(&mut self) {
        self.shared.queue.lock().unwrap().keys.clear();
        self.cpu.reset();
        self.snapshot_lcd();
    }
}

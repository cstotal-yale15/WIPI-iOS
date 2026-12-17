//! Tycoon3-only local transport and experimental application responses. No host sockets.
//! The native session enables this only for the exact supported package.
use alloc::{format, string::String, vec, vec::Vec};
use core::fmt::Write;
use spin::Mutex;
use wie_util::{ByteRead, ByteWrite};

const MAX_EVENTS: usize = 4096;
const MAX_LOG_BYTES: usize = 256 * 1024;
const MAX_FRAME: usize = 4096;
const MAX_RX: usize = 20 * 1024;
const FD: u32 = 1;
const ERROR: u32 = u32::MAX;
const WOULD_BLOCK: u32 = (-19i32) as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase { Idle, LinkPending, Linked, Socket, SocketPending, Ready }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Callback { pub address: u32, param: u32, generation: u64, token: u64, kind: u8 }
#[derive(Clone, Copy, Debug)]
pub struct Reply { pub value: u32, pub callback: Option<Callback> }
struct Event { id: u16, lr: u32, args: [u32; 6], value: u32, phase: Phase, generation: u64, after: Phase, payload: Vec<u8>, status: &'static str }
struct Capture {
    generation: u64, token: u64, phase: Phase, events: Vec<Event>, dropped: usize,
    bytes: usize, callbacks: Vec<Callback>, callback_drops: usize,
    tx: Vec<u8>, rx: Vec<u8>, failed: bool, handshake: bool,
    read_registration: Option<Callback>, read_pending: bool, write_pending: Option<Callback>,
}
impl Capture {
    fn new() -> Self {
        Self { generation: 0, token: 0, phase: Phase::Idle, events: Vec::new(), dropped: 0,
            bytes: 0, callbacks: Vec::new(), callback_drops: 0, tx: Vec::new(), rx: Vec::new(),
            failed: false, handshake: false, read_registration: None, read_pending: false, write_pending: None }
    }
    fn reset(&mut self, phase: Phase) {
        self.generation = self.generation.wrapping_add(1);
        self.phase = phase; self.tx.clear(); self.rx.clear(); self.failed = false; self.handshake = false;
        self.read_registration = None; self.read_pending = false; self.write_pending = None;
    }
    fn callback(&mut self, address: u32, param: u32, kind: u8) -> Callback {
        self.token = self.token.wrapping_add(1);
        Callback { address, param, generation: self.generation, token: self.token, kind }
    }
    fn notify_read(&mut self) -> Option<Callback> {
        if self.read_pending || (self.rx.is_empty() && !self.failed) { return None; }
        let cb = self.read_registration?;
        self.read_pending = true;
        Some(cb)
    }
    fn record(&mut self, id: u16, lr: u32, args: [u32; 6], value: u32, phase: Phase, mut payload: Vec<u8>, mut status: &'static str) {
        if self.events.len() >= MAX_EVENTS { self.dropped += 1; return; }
        let n = payload.len().min(MAX_LOG_BYTES.saturating_sub(self.bytes));
        if n < payload.len() { payload.truncate(n); status = "log_payload_truncated"; }
        self.bytes += n;
        self.events.push(Event { id, lr, args, value, phase, generation: self.generation, after: self.phase, payload, status });
    }
    fn accept(&mut self, bytes: &[u8]) -> &'static str {
        if self.failed { return "previous_protocol_error"; }
        if self.tx.len() + bytes.len() > MAX_FRAME * 2 { self.failed = true; return "tx_limit"; }
        self.tx.extend_from_slice(bytes);
        let mut status = "partial_frame";
        while self.tx.len() >= 8 {
            let n = word(&self.tx, 0) as usize;
            if !(8..=MAX_FRAME).contains(&n) { self.failed = true; return "invalid_frame_length"; }
            if self.tx.len() < n { break; }
            let frame: Vec<u8> = self.tx.drain(..n).collect();
            match local_response(&frame, self.handshake) {
                Some(response) if self.rx.len() + response.len() <= MAX_RX => {
                    if word(&frame, 4) == 1 { self.handshake = true; }
                    self.rx.extend(response);
                    status = "local_response_queued";
                }
                Some(_) => { self.failed = true; return "rx_limit"; }
                None => { self.failed = true; return "unsupported_or_invalid_request"; }
            }
        }
        status
    }
}
fn word(b: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(b[offset..offset + 4].try_into().unwrap())
}
fn packet(opcode: u32, body: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&((8 + body.len()) as u32).to_le_bytes());
    frame.extend_from_slice(&opcode.to_le_bytes()); frame.extend_from_slice(body); frame
}
fn field(out: &mut Vec<u8>, text: &[u8]) {
    let mut b = [0u8; 20]; let n = text.len().min(19); b[..n].copy_from_slice(&text[..n]); out.extend_from_slice(&b);
}
/// Independently generated local replies using the guest's observed fixed-width LE decoder.
/// Registration and search are provisional. No breeding, money, gifts or item rewards are invented.
fn local_response(frame: &[u8], handshake: bool) -> Option<Vec<u8>> {
    if frame.len() < 8 || word(frame, 0) as usize != frame.len() { return None; }
    let op = word(frame, 4);
    match op {
        1 if !handshake && frame.len() == 16 && word(frame, 8) == 100 && word(frame, 12) == 34 => {
            // Two fixed-width strings, 20 and 512 bytes. Empty notice; no external identity.
            Some(packet(1, &vec![0; 532]))
        }
        0x50 if handshake && frame.len() == 60 => Some(packet(op, &1u32.to_le_bytes())),
        // The random-search menu clears its 20-byte search string. Real phone-number lookup is not supported.
        0x60 if handshake && frame.len() == 32 && frame[8..28].iter().all(|&b| b == 0) => {
            let mut body = Vec::new(); body.extend_from_slice(&3u32.to_le_bytes());
            // Synthetic names and identifiers, deliberately not actual subscriber numbers.
            // The two numeric fields are displayed together as rate (%) and an additional number.
            for (id, farm, cow, rate, extra) in [
                (&b"LOCAL001"[..], &b"Local Farm A"[..], &b"Momo"[..], 55u32, 1u32),
                (&b"LOCAL002"[..], &b"Local Farm B"[..], &b"Nana"[..], 65u32, 1u32),
                (&b"LOCAL003"[..], &b"Local Farm C"[..], &b"Coco"[..], 75u32, 1u32),
            ] {
                field(&mut body, id); field(&mut body, farm); field(&mut body, cow);
                body.extend_from_slice(&rate.to_le_bytes()); body.extend_from_slice(&extra.to_le_bytes());
            }
            Some(packet(op, &body))
        }
        // The inbox request has no body and the decoder explicitly accepts an empty list.
        // No fabricated gifts or claim rewards.
        0x90 if handshake && frame.len() == 8 => Some(packet(op, &0u32.to_le_bytes())),
        _ => None,
    }
}

pub struct OfflineProbe { state: Mutex<Option<Capture>> }
impl Default for OfflineProbe { fn default() -> Self { Self { state: Mutex::new(None) } } }
impl OfflineProbe {
    pub fn arm(&self, feature: u32) -> bool {
        if feature != 0 { return false; }
        let mut state = self.state.lock(); if state.is_some() { return false; }
        *state = Some(Capture::new()); true
    }
    pub fn enabled(&self) -> bool { self.state.lock().is_some() }
    pub fn stop(&self) { if let Some(c) = self.state.lock().as_mut() { c.reset(Phase::Idle); } }
    /// Validate the connection generation and readiness token after the scheduler delay.
    pub fn complete_callback(&self, cb: Callback) -> Option<([u32; 3], usize)> {
        let mut state = self.state.lock(); let c = state.as_mut()?;
        if c.generation != cb.generation { return None; }
        match (cb.kind, c.phase) {
            (0, Phase::LinkPending) => c.phase = Phase::Linked,
            (1, Phase::SocketPending) => c.phase = Phase::Ready,
            (2, Phase::Ready) if c.read_registration == Some(cb) && c.read_pending => {
                c.read_pending = false; c.read_registration = None;
                if c.rx.is_empty() && !c.failed { return None; }
            }
            (3, Phase::Ready) if c.write_pending == Some(cb) => { c.write_pending = None; }
            _ => return None,
        }
        if c.callbacks.len() < MAX_EVENTS { c.callbacks.push(cb); } else { c.callback_drops += 1; }
        // Network-link callback takes (status,param); socket callbacks take (fd,status,param).
        if cb.kind == 0 { Some(([0, cb.param, 0], 2)) } else { Some(([FD, 0, cb.param], 3)) }
    }
    pub fn dispatch<M: ByteRead + ByteWrite>(&self, id: u16, lr: u32, args: [u32; 6], memory: &mut M) -> Option<Reply> {
        let mut state = self.state.lock(); let c = state.as_mut()?;
        let prior = c.phase; let mut payload = Vec::new(); let mut status = "none"; let mut callback = None;
        let value = match id {
            0 if c.phase == Phase::Idle && args[0] != 0 => {
                c.reset(Phase::LinkPending); callback = Some(c.callback(args[0], args[1], 0)); 0
            }
            1 => { c.reset(Phase::Idle); 0 }
            2 if c.phase == Phase::Linked && args[0] == 2 && args[1] == 1 => { c.phase = Phase::Socket; FD }
            3 | 30 if c.phase == Phase::Socket && args[0] == FD => {
                let (cb, param) = if id == 3 { (args[3], args[4]) } else { (args[4], args[5]) };
                if cb == 0 { c.phase = Phase::Ready; } else { c.phase = Phase::SocketPending; callback = Some(c.callback(cb, param, 1)); }
                0
            }
            4 | 31 if c.phase == Phase::Ready && args[0] == FD => {
                let n = args[2] as usize;
                if n == 0 || n > MAX_FRAME || args[1] == 0 || args[1].checked_add(args[2]).is_none() { status = "invalid_write"; ERROR }
                else {
                    payload.resize(n, 0);
                    match memory.read_bytes(args[1], &mut payload) {
                        Ok(read) if read == n => { status = c.accept(&payload); callback = c.notify_read(); n as u32 }
                        _ => { payload.clear(); status = "guest_read_failed"; ERROR }
                    }
                }
            }
            5 | 32 if c.phase == Phase::Ready && args[0] == FD => {
                let n = (args[2] as usize).min(c.rx.len());
                if args[2] == 0 { 0 }
                else if args[2] > i32::MAX as u32 || args[1] == 0 || args[1].checked_add(n as u32).is_none() { status = "invalid_read"; ERROR }
                else if n == 0 { if c.failed { status = "protocol_error"; ERROR } else { WOULD_BLOCK } }
                else if memory.write_bytes(args[1], &c.rx[..n]).is_ok() {
                    payload.extend(c.rx.drain(..n)); status = "local_response_delivered"; n as u32
                } else { status = "guest_write_failed"; ERROR }
            }
            6 | 33 if args[0] == FD => { c.reset(Phase::Linked); 0 }
            13 if c.phase == Phase::Ready && args[0] == FD => {
                c.read_registration = if args[1] == 0 { None } else { Some(c.callback(args[1], args[2], 2)) };
                c.read_pending = false; callback = c.notify_read(); 0
            }
            14 if c.phase == Phase::Ready && args[0] == FD => {
                c.write_pending = if args[1] == 0 { None } else { Some(c.callback(args[1], args[2], 3)) };
                callback = c.write_pending; 0
            }
            _ => { status = "unsupported_api_or_state"; ERROR }
        };
        c.record(id, lr, args, value, prior, payload, status);
        Some(Reply { value, callback })
    }
    pub fn report(&self) -> Option<String> {
        let state = self.state.lock(); let c = state.as_ref()?;
        if c.events.is_empty() { return None; }
        let mut out = format!("WIPI_OFFLINE_PROBE_V2\nphase={:?} events={} dropped={} payload_bytes={} callback_drops={}\nLocal experimental responses; no real network used. Private diagnostic.\n", c.phase, c.events.len(), c.dropped, c.bytes, c.callback_drops);
        for cb in &c.callbacks {
            let _ = writeln!(out, "callback generation={} token={} kind={} address={:#010x} param={:#010x} status=0", cb.generation, cb.token, cb.kind, cb.address, cb.param);
        }
        for (i, e) in c.events.iter().enumerate() {
            let _ = writeln!(out, "seq={} svc={} lr={:#010x} phase={:?} after={:?} generation={} args={:08x?} return={:#010x} payload_status={} payload_len={}", i, e.id, e.lr, e.phase, e.after, e.generation, e.args, e.value, e.status, e.payload.len());
            if !e.payload.is_empty() {
                let _ = write!(out, "{}=", if matches!(e.id, 4 | 31) { "request_hex" } else { "response_hex" });
                for b in &e.payload { let _ = write!(out, "{b:02x}"); } out.push('\n');
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wie_util::Result;
    struct Bytes(Vec<u8>);
    impl ByteRead for Bytes { fn read_bytes(&self, a: u32, b: &mut [u8]) -> Result<usize> { b.copy_from_slice(&self.0[a as usize..a as usize+b.len()]); Ok(b.len()) } }
    impl ByteWrite for Bytes { fn write_bytes(&mut self, a: u32, b: &[u8]) -> Result<()> { self.0[a as usize..a as usize+b.len()].copy_from_slice(b); Ok(()) } }
    fn call(p: &OfflineProbe, m: &mut Bytes, id: u16, a: [u32;6]) -> Reply { p.dispatch(id,0x12345,a,m).unwrap() }
    fn connect(p: &OfflineProbe, m: &mut Bytes) {
        assert_eq!(call(p,m,1,[0;6]).value,0);
        let cb = call(p,m,0,[1,7,0,0,0,0]).callback.unwrap();
        assert_eq!(p.complete_callback(cb),Some(([0,7,0],2)));
        assert_eq!(call(p,m,2,[2,1,0,0,0,0]).value,FD);
        let cb = call(p,m,30,[FD,0,123,0,3,8]).callback.unwrap();
        assert_eq!(p.complete_callback(cb),Some(([FD,0,8],3)));
    }
    fn send(p: &OfflineProbe, m: &mut Bytes, b: &[u8]) -> Reply {
        m.0[1..1+b.len()].copy_from_slice(b); call(p,m,31,[FD,1,b.len() as u32,0,0,0])
    }
    fn read(p: &OfflineProbe, m: &mut Bytes, n: u32) -> u32 { call(p,m,32,[FD,8192,n,0,0,0]).value }
    #[test] fn reconnect_fragmented_handshake_and_registration() {
        let p=OfflineProbe::default(); let mut m=Bytes(vec![0;32768]); assert!(p.arm(0));
        for _ in 0..2 {
            connect(&p,&mut m); call(&p,&mut m,13,[FD,5,9,0,0,0]);
            let h=packet(1,&[100,0,0,0,34,0,0,0]);
            assert_eq!(send(&p,&mut m,&h[..5]).value,5); assert_eq!(read(&p,&mut m,100),WOULD_BLOCK);
            let cb=send(&p,&mut m,&h[5..]).callback.unwrap(); assert_eq!(p.complete_callback(cb),Some(([FD,0,9],3)));
            assert_eq!(read(&p,&mut m,540),540); assert_eq!(word(&m.0,8192),540);
            call(&p,&mut m,13,[FD,5,0,0,0,0]); let cb=send(&p,&mut m,&packet(0x50,&[0;52])).callback.unwrap();
            assert_eq!(p.complete_callback(cb),Some(([FD,0,0],3))); assert_eq!(read(&p,&mut m,12),12); assert_eq!(word(&m.0,8200),1);
            assert_eq!(call(&p,&mut m,33,[FD,0,0,0,0,0]).value,0);
        }
        assert!(p.report().unwrap().contains("response_hex="));
    }
    #[test] fn search_and_unknown_requests_fail_locally() {
        let p=OfflineProbe::default(); let mut m=Bytes(vec![0;32768]); assert!(p.arm(0)); connect(&p,&mut m);
        send(&p,&mut m,&packet(1,&[100,0,0,0,34,0,0,0])); assert_eq!(read(&p,&mut m,540),540);
        send(&p,&mut m,&packet(0x60,&[0;24])); assert_eq!(read(&p,&mut m,216),216); assert_eq!(word(&m.0,8200),3);
        send(&p,&mut m,&packet(0x90,&[])); assert_eq!(read(&p,&mut m,12),12); assert_eq!(word(&m.0,8200),0);
        send(&p,&mut m,&packet(0x70,&[0;28])); assert_eq!(read(&p,&mut m,100),ERROR);
        assert!(p.report().unwrap().contains("unsupported_or_invalid_request"));
        let mut phone=[0;24]; phone[..3].copy_from_slice(b"123"); assert!(local_response(&packet(0x60,&phone),true).is_none());
    }
    #[test] fn old_callback_cancelled() {
        let p=OfflineProbe::default(); let mut m=Bytes(vec![0;32768]); assert!(p.arm(0));
        let cb=call(&p,&mut m,0,[1,0,0,0,0,0]).callback.unwrap(); call(&p,&mut m,1,[0;6]); connect(&p,&mut m);
        assert_eq!(p.complete_callback(cb),None);
    }
}

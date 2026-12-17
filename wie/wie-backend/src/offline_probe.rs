//! Opt-in, session-local WIPI-C network request discovery. No host networking.
//! This is not a server implementation: never fabricate a reward response.
use alloc::{format, string::String, vec::Vec};
use core::fmt::Write;
use spin::Mutex;
use wie_util::ByteRead;

const MAX_EVENTS: usize = 512;
const MAX_PAYLOAD: usize = 64 * 1024;
const FD: u32 = 1;
const ERROR: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase { Armed, LinkPending, Linked, Socket, SocketPending, Ready, Captured, Closed }
#[derive(Clone, Copy, Debug)]
pub struct Callback { pub address: u32, pub param: u32, generation: u64, kind: u8 }
#[derive(Clone, Copy, Debug)]
pub struct Reply { pub value: u32, pub callback: Option<Callback> }
#[derive(Debug)]
struct Event { id: u16, lr: u32, args: [u32; 6], value: u32, phase: Phase, payload: Vec<u8>, payload_status: &'static str }
struct Capture { feature: u32, generation: u64, phase: Phase, events: Vec<Event>, dropped: usize, write_callback_sent: bool, bytes: usize, callbacks: Vec<(u8, u32, u32)>, stopped_at: Option<Phase> }
struct State { generation: u64, capture: Option<Capture> }

pub struct OfflineProbe { state: Mutex<State> }
impl Default for OfflineProbe {
    fn default() -> Self { Self { state: Mutex::new(State { generation: 0, capture: None }) } }
}
impl OfflineProbe {
    /// Feature IDs are user labels, NOT decoded protocol opcodes. One transaction per arm.
    pub fn arm(&self, feature: u32) -> bool {
        if !(1..=7).contains(&feature) { return false; }
        let mut s = self.state.lock();
        // Require export or discard of the old capture explicitly before starting again.
        if s.capture.is_some() { return false; }
        s.generation = s.generation.wrapping_add(1);
        let generation = s.generation;
        s.capture = Some(Capture { feature, generation, phase: Phase::Armed, events: Vec::new(), dropped: 0, write_callback_sent: false, bytes: 0, callbacks: Vec::new(), stopped_at: None });
        true
    }
    pub fn enabled(&self) -> bool { self.state.lock().capture.is_some() }
    pub fn discard(&self) { self.state.lock().capture = None; }
    pub fn stop(&self) {
        if let Some(c) = self.state.lock().capture.as_mut() {
            if c.stopped_at.is_none() { c.stopped_at = Some(c.phase); }
            c.phase = Phase::Closed;
        }
    }
    /// The callback is delayed using the normal guest scheduler. Validate generation and
    /// phase again before it runs, so stopping/rearming cannot inject stale success.
    pub fn complete_callback(&self, cb: Callback) -> Option<u32> {
        let mut s = self.state.lock();
        let c = s.capture.as_mut()?;
        if c.generation != cb.generation { return None; }
        match (cb.kind, c.phase) {
            (0, Phase::LinkPending) => c.phase = Phase::Linked,
            (1, Phase::SocketPending) => c.phase = Phase::Ready,
            (2, Phase::Ready) => {},
            _ => return None,
        }
        c.callbacks.push((cb.kind, cb.address, cb.param));
        Some(0)
    }
    /// Called only by the KTF network SVC handler. Unknown requests fail locally.
    /// No receive bytes or server/business-success values are invented.
    pub fn dispatch(&self, id: u16, lr: u32, args: [u32; 6], reader: &dyn ByteRead) -> Option<Reply> {
        let mut s = self.state.lock();
        let c = s.capture.as_mut()?;
        if c.phase == Phase::Closed { return None; }
        let prior = c.phase;
        let mut payload = Vec::new();
        let mut status = "none";
        let mut callback = None;
        let generation = c.generation;
        let make_cb = |address, param, kind| Callback { address, param, generation, kind };
        let value = match id {
            0 if c.phase == Phase::Armed && args[0] != 0 => {
                c.phase = Phase::LinkPending;
                callback = Some(make_cb(args[0], args[1], 0)); 0
            }
            // No second virtual connection. Let the normal failure callback run.
            0 => { c.phase = Phase::Closed; return None; }
            1 => { c.phase = Phase::Closed; 0 }
            2 if c.phase == Phase::Linked => { c.phase = Phase::Socket; FD }
            3 | 30 if c.phase == Phase::Socket && args[0] == FD => {
                let (cb, param) = if id == 3 { (args[3], args[4]) } else { (args[4], args[5]) };
                if cb == 0 { c.phase = Phase::Ready; }
                else { c.phase = Phase::SocketPending; callback = Some(make_cb(cb, param, 1)); }
                0
            }
            4 if c.phase == Phase::Ready && args[0] == FD => {
                let requested = args[2] as i32;
                status = "invalid_length_or_pointer";
                if requested > 0 && args[1] != 0 && args[1].checked_add(requested as u32).is_some() {
                    let n = (requested as usize).min(MAX_PAYLOAD.saturating_sub(c.bytes));
                    if n > 0 {
                        payload.resize(n, 0);
                        match reader.read_bytes(args[1], &mut payload) {
                            Ok(read) if read <= n => {
                                payload.truncate(read);
                                status = if read == requested as usize { "complete" } else { "truncated" };
                            }
                            _ => { payload.clear(); status = "read_failed"; }
                        }
                    } else { status = "limit"; }
                }
                // Deliberately fail at the protocol boundary. Do not acknowledge a purchase,
                // breeding or gift until its response format has been independently verified.
                c.bytes += payload.len(); c.phase = Phase::Captured; ERROR
            }
            5 | 31 | 32 => ERROR,
            6 if args[0] == FD => { c.phase = Phase::Closed; 0 }
            13 if c.phase == Phase::Ready && args[0] == FD => 0,
            14 if c.phase == Phase::Ready && args[0] == FD => {
                if !c.write_callback_sent && args[1] != 0 {
                    c.write_callback_sent = true; callback = Some(make_cb(args[1], args[2], 2));
                }
                0
            }
            _ => ERROR,
        };
        if c.events.len() < MAX_EVENTS { c.events.push(Event { id, lr, args, value, phase: prior, payload, payload_status: status }); }
        else { c.dropped += 1; }
        Some(Reply { value, callback })
    }
    /// Private diagnostic, only exported on user request. Does not contain guest code dumps.
    pub fn report(&self) -> Option<String> {
        let s = self.state.lock(); let c = s.capture.as_ref()?;
        let mut out = format!("WIPI_OFFLINE_PROBE_V1\nfeature_label={} phase={:?} stopped_at={:?} events={} dropped={} payload_bytes={}\nNo server response was synthesized. No real network used.\n", c.feature, c.phase, c.stopped_at, c.events.len(), c.dropped, c.bytes);
        for (kind, address, param) in &c.callbacks {
            let _ = writeln!(out, "callback kind={kind} address={address:#010x} param={param:#010x} status=0");
        }
        for (i, e) in c.events.iter().enumerate() {
            let _ = writeln!(out, "seq={} svc={} lr={:#010x} phase={:?} args={:08x?} return={:#010x} payload_status={} payload_len={}", i, e.id, e.lr, e.phase, e.args, e.value, e.payload_status, e.payload.len());
            if !e.payload.is_empty() {
                let _ = write!(out, "request_hex=");
                for b in &e.payload { let _ = write!(out, "{b:02x}"); }
                out.push('\n');
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wie_util::Result;
    struct Bytes;
    impl ByteRead for Bytes {
        fn read_bytes(&self, _: u32, buf: &mut [u8]) -> Result<usize> { buf.fill(0x5a); Ok(buf.len()) }
    }
    fn call(p: &OfflineProbe, id: u16, a: [u32; 6]) -> Reply { p.dispatch(id, 0x12345, a, &Bytes).unwrap() }
    #[test]
    fn disabled_one_shot_and_no_response() {
        let p = OfflineProbe::default();
        assert!(p.dispatch(0,0,[0;6],&Bytes).is_none());
        assert!(!p.arm(8)); assert!(p.arm(1)); assert!(!p.arm(2));
        let cb = call(&p,0,[0x1001,7,0,0,0,0]).callback.unwrap();
        assert_eq!(p.complete_callback(cb),Some(0)); assert_eq!(p.complete_callback(cb),None);
        assert_eq!(call(&p,2,[0;6]).value,FD);
        let cb = call(&p,3,[FD,0,123,0x2001,8,0]).callback.unwrap();
        assert_eq!(p.complete_callback(cb),Some(0));
        assert_eq!(call(&p,4,[FD,0x1000,3,0,0,0]).value,ERROR);
        assert_eq!(call(&p,5,[FD,0x1000,3,0,0,0]).value,ERROR);
        assert!(p.report().unwrap().contains("request_hex=5a5a5a"));
        assert!(p.dispatch(0,0,[0;6],&Bytes).is_none());
        p.discard(); assert!(p.arm(7)); assert_eq!(p.complete_callback(cb),None);
    }
    #[test]
    fn cap_and_cancel() {
        let p=OfflineProbe::default(); assert!(p.arm(2));
        let cb=call(&p,0,[1,0,0,0,0,0]).callback.unwrap(); p.stop();
        assert_eq!(p.complete_callback(cb),None); p.discard(); assert!(p.arm(3));
        let cb=call(&p,0,[1,0,0,0,0,0]).callback.unwrap(); p.complete_callback(cb);
        call(&p,2,[0;6]); call(&p,3,[FD,0,0,0,0,0]);
        assert_eq!(call(&p,4,[FD,0x1000,100000,0,0,0]).value,ERROR);
        assert!(p.report().unwrap().contains("payload_status=truncated payload_len=65536"));
    }
}

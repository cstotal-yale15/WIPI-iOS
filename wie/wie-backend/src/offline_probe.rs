//! Tycoon3-only local transport and experimental application responses. No host sockets.
//! The native session enables this only for the exact supported package.
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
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
// A reserved offline-only address, not a real telephone number.
const MAIL_ID: &[u8] = b"00000000000";
const MAX_GIFT: u32 = 20;
// Temporary device verification build. Remove/disable before normal gameplay.
const DEVICE_REWARD_TEST: bool = true;
const TEST_REWARDS: [u32; 12] = [6, 8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 7];
pub const EMPTY_MAIL_STATE: [u8; 12] = *b"T3M1\0\0\0\0\0\0\0\0";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mailbox { fruit: u32, cows: u32 }
impl Mailbox {
    fn empty(self) -> bool { self.fruit == 0 && self.cows == 0 }
    fn encode(self, test_issued: bool) -> [u8; 12] {
        let mut bytes = EMPTY_MAIL_STATE;
        // V2 has the identical payload; its magic persists the one-time test gift flag.
        if test_issued { bytes[..4].copy_from_slice(b"T3M2"); }
        bytes[4..8].copy_from_slice(&self.fruit.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.cows.to_le_bytes());
        bytes
    }
    fn decode(bytes: [u8; 12]) -> Option<(Self, bool)> {
        let issued = if &bytes[..4] == b"T3M2" { true }
            else if &bytes[..4] == b"T3M1" { false } else { return None; };
        let mail = Self { fruit: word(&bytes, 4), cows: word(&bytes, 8) };
        (mail.fruit <= MAX_GIFT && mail.cows <= MAX_GIFT).then_some((mail, issued))
    }
}
// Read-only preflight for the exact supported package. The existing employee
// locator uses the same handle-table roots and adjacent heap allocation layout.
fn read_exact<M: ByteRead>(memory: &M, address: u32, out: &mut [u8]) -> Option<()> {
    address.checked_add(out.len() as u32)?;
    (memory.read_bytes(address, out).ok()? == out.len()).then_some(())
}
fn guest_word<M: ByteRead>(memory: &M, address: u32) -> Option<u32> {
    if address == 0 || address % 4 != 0 { return None; }
    let mut b = [0; 4]; read_exact(memory, address, &mut b)?; Some(u32::from_le_bytes(b))
}
// The game's flag byte is a reference count, not a Boolean: its own size
// accessor accepts any nonzero value. Check both native logical size and the
// emulator allocation header; do not use the table's first word as a pointer.
fn inspect_allocation<M: ByteRead>(memory: &M, root: u32, slot: u32) -> Result<(u32, Vec<u8>), String> {
    for (r, expected) in [(0x176b40, 0x17a6e0), (root, slot), (0x17762c, 0x17eb20),
        (0x177630, 0x17e308), (0x177634, 0x180b20)] {
        let got = guest_word(memory, r);
        if got != Some(expected) { return Err(format!("root_{r:08x}_expected_{expected:08x}_got_{got:?}")); }
    }
    let handle = guest_word(memory, slot).ok_or_else(|| format!("slot_{slot:08x}_unreadable"))?;
    if !(1..=2047).contains(&handle) { return Err(format!("invalid_handle_{handle}")); }
    let mut flag = [0];
    read_exact(memory, 0x17e308 + handle, &mut flag).ok_or_else(|| format!("flag_unreadable_h{handle}"))?;
    if flag[0] == 0 { return Err(format!("inactive_h{handle}")); }
    let size = guest_word(memory, 0x180b20 + handle * 4).ok_or_else(|| format!("size_unreadable_h{handle}"))?;
    if !(1..=4096).contains(&size) { return Err(format!("invalid_size_h{handle}_refs{}_size{size}", flag[0])); }
    let entry = guest_word(memory, 0x17eb20 + handle * 4).ok_or_else(|| format!("entry_unreadable_h{handle}"))?;
    if entry < 0x4000_0000 || entry % 4 != 0 { return Err(format!("invalid_entry_h{handle}_{entry:08x}")); }
    let block = guest_word(memory, entry).ok_or_else(|| format!("header_unreadable_h{handle}_{entry:08x}"))?;
    let header_size = guest_word(memory, block);
    if entry.checked_add(4) != Some(block) || header_size != Some(size) {
        return Err(format!("header_mismatch_h{handle}_refs{}_entry{entry:08x}_block{block:08x}_table{size}_header{header_size:?}", flag[0]));
    }
    let address = block.checked_add(8).ok_or_else(|| format!("address_overflow_h{handle}"))?;
    let mut bytes = vec![0; size as usize];
    read_exact(memory, address, &mut bytes).ok_or_else(|| format!("payload_unreadable_h{handle}_{address:08x}_size{size}"))?;
    Ok((address, bytes))
}
fn guest_allocation<M: ByteRead>(memory: &M, root: u32, slot: u32) -> Option<(u32, Vec<u8>)> {
    inspect_allocation(memory, root, slot).ok()
}
fn allocation_status<M: ByteRead>(memory: &M, root: u32, slot: u32) -> String {
    match inspect_allocation(memory, root, slot) {
        Ok((addr, bytes)) => format!("ok_{addr:08x}_len{}", bytes.len()),
        Err(reason) => reason,
    }
}
fn guest_block<M: ByteRead>(memory: &M, root: u32, slot: u32) -> Option<Vec<u8>> {
    guest_allocation(memory, root, slot).map(|(_, bytes)| bytes)
}
fn cow_capacity<M: ByteRead>(memory: &M, kind: u32, quantity: u32) -> Option<bool> {
    if kind > 6 { return None; }
    let slots = guest_block(memory, 0x1768d4, 0x1740d4)?;
    let counts = guest_block(memory, 0x176948, 0x1740d8)?;
    if counts.len() != 7 || slots.iter().any(|&v| v > 6 && v != 255) || counts.iter().any(|&v| v > 127) { return None; }
    let free = slots.iter().filter(|&&v| v == 255).count() as u32;
    Some(free >= quantity && u32::from(counts[(6 - kind) as usize]) + quantity <= 127)
}
// The equipment inventory is a separate, 17-byte guest allocation, not the
// 34-byte consumable inventory. The native resident reward path sets its four
// gold ownership fields (13..16) to one. Preserve equipped items and upgrades.
fn equipment<M: ByteRead>(memory: &M) -> Option<(u32, Vec<u8>)> {
    let (address, bytes) = guest_allocation(memory, 0x17691c, 0x17415c)?;
    (bytes.len() == 17).then_some((address, bytes))
}
fn inventory_summary<M: ByteRead>(memory: &M) -> String {
    let pet = guest_block(memory, 0x176918, 0x174150).filter(|b| b.len() == 34);
    let seeds = pet.as_ref().map(|b| b[32]);
    let fruit = pet.as_ref().map(|b| b[33]);
    let slots = guest_block(memory, 0x1768d4, 0x1740d4).filter(|b| b.iter().all(|&v| v <= 6 || v == 255));
    let free = slots.as_ref().map(|b| b.iter().filter(|&&v| v == 255).count());
    let counts = guest_block(memory, 0x176948, 0x1740d8).filter(|b| b.len() == 7);
    let gold = equipment(memory).map(|(_, b)| [b[13], b[14], b[15], b[16]]);
    format!("seeds={seeds:?} fruit={fruit:?} cow_free={free:?} cow_counts_super_first={counts:?} gold={gold:?} pet_layout={} slots_layout={} counts_layout={} gear_layout={}",
        allocation_status(memory, 0x176918, 0x174150), allocation_status(memory, 0x1768d4, 0x1740d4),
        allocation_status(memory, 0x176948, 0x1740d8), allocation_status(memory, 0x17691c, 0x17415c))
}
#[derive(Clone, Copy)]
struct PendingGold { offset: usize, index: usize }
// Called only after the fallback response bytes have been written successfully.
// On a verified award replace the low result byte by 8 (guest skips cow grant).
// The guest cannot consume the response until this synchronous API returns.
fn deliver_gold<M: ByteRead + ByteWrite>(memory: &mut M, index: usize, response_address: u32,
    response_len: usize, result_offset: usize, fallback: u8) -> (&'static str, bool) {
    if index >= 4 || result_offset >= response_len { return ("gold_invalid_pending", false); }
    let Some((base, before)) = equipment(memory) else { return ("gold_inventory_unverified_fallback", false); };
    let Some(end) = response_address.checked_add(response_len as u32) else { return ("gold_invalid_buffer", false); };
    let Some(gear_end) = base.checked_add(17) else { return ("gold_invalid_buffer", false); };
    if response_address < gear_end && end > base.saturating_sub(12) { return ("gold_buffer_overlap_fallback", false); }
    let field = 13 + index;
    if before[field] != 0 { return ("gold_already_owned_fallback", false); }
    let target = base + field as u32;
    let wire = response_address + result_offset as u32;
    let mut observed = [0];
    if read_exact(memory, wire, &mut observed).is_none() || observed[0] != fallback {
        return ("gold_wire_unverified_fallback", false);
    }
    let mut expected = before.clone(); expected[field] = 1;
    let grant_ok = memory.write_bytes(target, &[1]).is_ok() && equipment(memory).as_ref() == Some(&(base, expected));
    if grant_ok && memory.write_bytes(wire, &[8]).is_ok()
        && read_exact(memory, wire, &mut observed).is_some() && observed[0] == 8 {
        return (match index { 0 => "gold_power_granted", 1 => "gold_stamina_granted", 2 => "gold_agility_granted", _ => "gold_ocarina_granted" }, true);
    }
    // A failed read/write must not silently report a successful grant. Restore
    // only the one field we touched, and restore the original wire result.
    let _ = memory.write_bytes(target, &[0]);
    let _ = memory.write_bytes(wire, &[fallback]);
    let restored = equipment(memory).as_ref() == Some(&(base, before))
        && read_exact(memory, wire, &mut observed).is_some() && observed[0] == fallback;
    (if restored { "gold_write_failed_restored_fallback" } else { "gold_rollback_unverified" }, false)
}
fn claim_capacity<M: ByteRead>(memory: &M, mail: Mailbox) -> Option<bool> {
    if mail.fruit > 0 {
        let pet = guest_block(memory, 0x176918, 0x174150)?;
        if pet.len() != 34 || pet[33] > 127 { return None; }
        if u32::from(pet[33]) + mail.fruit > 127 { return Some(false); }
    }
    if mail.cows > 0 {
        if !cow_capacity(memory, 6, mail.cows)? { return Some(false); }
    }
    Some(true)
}
struct LocalService {
    rng: u64, mail: Mailbox, mail_enabled: bool,
    testing: bool, test_step: usize, test_gift_issued: bool,
    store: Option<Box<dyn Fn([u8; 12]) -> bool + Send + Sync>>,
}
impl LocalService {
    fn new() -> Self { Self { rng: 1, mail: Mailbox::default(), mail_enabled: true,
        testing: false, test_step: 0, test_gift_issued: false, store: None } }
    fn roll(&mut self, limit: u32) -> u32 {
        // Non-cryptographic PRNG, seeded per native session; never touches guest RNG.
        let mut x = self.rng;
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        self.rng = x;
        (x % u64::from(limit)) as u32
    }
    fn commit(&mut self, mail: Mailbox) -> bool {
        self.commit_state(mail, self.test_gift_issued)
    }
    fn commit_state(&mut self, mail: Mailbox, test_issued: bool) -> bool {
        if !self.mail_enabled { return false; }
        if self.store.as_ref().is_some_and(|store| !store(mail.encode(test_issued))) { return false; }
        self.mail = mail; self.test_gift_issued = test_issued; true
    }
}
fn matches_id(field: &[u8], id: &[u8]) -> bool {
    field.len() == 20 && field.starts_with(id) && field[id.len()..].iter().all(|&b| b == 0)
}
fn partner_rate(field: &[u8]) -> Option<u32> {
    [(b"LOCAL001".as_slice(), 55), (b"LOCAL002".as_slice(), 65), (b"LOCAL003".as_slice(), 75)]
        .into_iter().find_map(|(id, rate)| matches_id(field, id).then_some(rate))
}
fn breeding_result(own: u32, partner: u32, roll: u32, reward_roll: u32) -> u32 {
    // Local balancing, NOT a recovered original server probability table.
    // Both displayed rates contribute. 0..5 = ordinary cow, 6 = super cow,
    // 7 = native failure (-1 after parsing). 8..11 are INTERNAL gold candidates;
    // accept() converts them to a fallback response before any bytes leave.
    let chance = (own.min(100) * partner.min(100)).min(8500);
    if roll >= chance { 7 }
    else if reward_roll < 60 { 6 }
    else if reward_roll < 80 { (reward_roll - 60) * 6 / 20 }
    else { 8 + (reward_roll.min(99) - 80) / 5 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase { Idle, LinkPending, Linked, Socket, SocketPending, Ready }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Callback { pub address: u32, param: u32, generation: u64, token: u64, kind: u8 }
#[derive(Clone, Copy, Debug)]
pub struct Reply { pub value: u32, pub callback: Option<Callback> }
struct Event { id: u16, lr: u32, args: [u32; 6], value: u32, phase: Phase, generation: u64, after: Phase, payload: Vec<u8>, status: &'static str, inventory: Option<String> }
struct Capture {
    generation: u64, token: u64, phase: Phase, events: Vec<Event>, dropped: usize,
    bytes: usize, callbacks: Vec<Callback>, callback_drops: usize,
    tx: Vec<u8>, rx: Vec<u8>, failed: bool, handshake: bool,
    read_registration: Option<Callback>, read_pending: bool, write_pending: Option<Callback>,
    service: LocalService, mutation_done: bool, pending_gold: Option<PendingGold>,
    pending_breed: Option<usize>, pending_claim: Option<usize>,
}
impl Capture {
    fn new() -> Self {
        Self { generation: 0, token: 0, phase: Phase::Idle, events: Vec::new(), dropped: 0,
            bytes: 0, callbacks: Vec::new(), callback_drops: 0, tx: Vec::new(), rx: Vec::new(),
            failed: false, handshake: false, read_registration: None, read_pending: false, write_pending: None, service: LocalService::new(), mutation_done: false, pending_gold: None, pending_breed: None, pending_claim: None }
    }
    fn reset(&mut self, phase: Phase) {
        self.generation = self.generation.wrapping_add(1);
        self.phase = phase; self.tx.clear(); self.rx.clear(); self.failed = false; self.handshake = false;
        self.read_registration = None; self.read_pending = false; self.write_pending = None; self.mutation_done = false; self.pending_gold = None; self.pending_breed = None; self.pending_claim = None;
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
    fn record(&mut self, id: u16, lr: u32, args: [u32; 6], value: u32, phase: Phase, mut payload: Vec<u8>, mut status: &'static str, inventory: Option<String>) {
        if self.events.len() >= MAX_EVENTS { self.dropped += 1; return; }
        let n = payload.len().min(MAX_LOG_BYTES.saturating_sub(self.bytes));
        if n < payload.len() { payload.truncate(n); status = "log_payload_truncated"; }
        self.bytes += n;
        self.events.push(Event { id, lr, args, value, phase, generation: self.generation, after: self.phase, payload, status, inventory });
    }
    fn accept<M: ByteRead>(&mut self, bytes: &[u8], memory: &M) -> &'static str {
        if self.failed { return "previous_protocol_error"; }
        if self.tx.len() + bytes.len() > MAX_FRAME * 2 { self.failed = true; return "tx_limit"; }
        self.tx.extend_from_slice(bytes);
        let mut status = "partial_frame";
        while self.tx.len() >= 8 {
            let n = word(&self.tx, 0) as usize;
            if !(8..=MAX_FRAME).contains(&n) { self.failed = true; return "invalid_frame_length"; }
            if self.tx.len() < n { break; }
            let frame: Vec<u8> = self.tx.drain(..n).collect();
            // Reserve enough room before a state-changing response is generated.
            if self.rx.len() + 540 > MAX_RX { self.failed = true; return "rx_limit"; }
            let op = word(&frame, 4);
            let mutation = matches!(op, 0x70 | 0x80 | 0xaa | 0xbb);
            if mutation && self.mutation_done { self.failed = true; return "duplicate_mutation_on_connection"; }
            let claim_ok = op != 0xaa || self.service.mail.empty() || claim_capacity(memory, self.service.mail) == Some(true);
            match local_response(&frame, self.handshake, &mut self.service, claim_ok) {
                Some(mut response) if self.rx.len() + response.len() <= MAX_RX => {
                    if op == 1 { self.handshake = true; }
                    if mutation { self.mutation_done = true; }
                    status = if claim_ok { "local_response_queued" } else { "claim_capacity_unverified_or_full" };
                    if op == 0x70 {
                        let candidate = word(&response, 8);
                        let forced = self.service.testing && self.service.test_step < TEST_REWARDS.len()
                            && partner_rate(&frame[8..28]).is_some() && word(&frame, 28) <= 100;
                        if forced {
                            // Advance only after delivering the result byte, not on a cancelled connection.
                            self.pending_breed = Some(self.rx.len() + 8);
                            status = "test_breeding_result_queued";
                        }
                        let mut fallback = candidate;
                        if (8..=11).contains(&candidate) {
                            self.pending_gold = Some(PendingGold { offset: self.rx.len() + 8, index: (candidate - 8) as usize });
                            // A failed test gold grant must not masquerade as a successful cow.
                            fallback = if forced { 7 } else { 2 + (candidate - 8) };
                            status = "gold_candidate_queued";
                        }
                        if fallback <= 6 && cow_capacity(memory, fallback, 1) == Some(false) {
                            fallback = 7;
                            status = if self.pending_gold.is_some() { "gold_candidate_queued_cow_full" } else { "breeding_cow_inventory_full" };
                        }
                        response[8..12].copy_from_slice(&fallback.to_le_bytes());
                    } else if op == 0xaa && word(&response, 8) == 1 {
                        // Do not remove the parcel until the claim result is delivered.
                        self.pending_claim = Some(self.rx.len() + 8);
                        status = "claim_pending_delivery";
                    } else if op == 0xbb && word(&response, 8) == 1 && cow_capacity(memory, 6, 1) == Some(false) {
                        response[8..12].copy_from_slice(&0u32.to_le_bytes());
                        status = "resident_cow_inventory_full";
                    }
                    self.rx.extend(response);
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
/// Cow and gift rewards remain native. Gold candidate values are private to accept().
fn local_response(frame: &[u8], handshake: bool, service: &mut LocalService, claim_ok: bool) -> Option<Vec<u8>> {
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
        0x70 if handshake && frame.len() == 36 => {
            let own = word(frame, 28);
            let result = match partner_rate(&frame[8..28]) {
                Some(rate) if own <= 100 => {
                    if service.testing && service.test_step < TEST_REWARDS.len() {
                        TEST_REWARDS[service.test_step]
                    } else {
                        let roll = service.roll(10000);
                        let reward_roll = service.roll(100);
                        breeding_result(own, rate, roll, reward_roll)
                    }
                }
                _ => 7, // guest protocol error branch, not a reward
            };
            Some(packet(op, &result.to_le_bytes()))
        }
        0x80 if handshake && frame.len() == 36 => {
            let id = &frame[8..28];
            let local = matches_id(id, MAIL_ID) || matches_id(id, b"0000000000") || partner_rate(id).is_some();
            let mail = Mailbox { fruit: word(frame, 28), cows: word(frame, 32) };
            // Local reciprocal gift: the guest debits seeds/cows, the inbox returns fruit/cows.
            // A single pending parcel prevents unbounded inventory growth and silent overwrites.
            let result = if !local { 2u32 }
                else if mail.empty() || mail.fruit > MAX_GIFT || mail.cows > MAX_GIFT || !service.mail.empty() || !service.commit(mail) { 3 }
                else { 1 };
            Some(packet(op, &result.to_le_bytes()))
        }
        0x90 if handshake && frame.len() == 8 => {
            // One unsolicited parcel per saved mailbox for this test, after any older parcel.
            // Persist the marker together with the parcel; never overwrite existing mail.
            if service.testing && !service.test_gift_issued && service.mail.empty() {
                let _ = service.commit_state(Mailbox { fruit: 1, cows: 1 }, true);
            }
            let mut body = Vec::new();
            let visible = service.mail_enabled && !service.mail.empty();
            body.extend_from_slice(&(if visible { 1u32 } else { 0u32 }).to_le_bytes());
            if visible {
                field(&mut body, MAIL_ID);
                body.extend_from_slice(&service.mail.fruit.to_le_bytes());
                body.extend_from_slice(&service.mail.cows.to_le_bytes());
            }
            Some(packet(op, &body))
        }
        0xaa if handshake && frame.len() == 28 => {
            let result = if claim_ok && matches_id(&frame[8..28], MAIL_ID) && service.mail_enabled
                && !service.mail.empty() { 1u32 } else { 0 };
            Some(packet(op, &result.to_le_bytes()))
        }
        0xbb if handshake && frame.len() == 12 => {
            // Native resident event eligibility is handled by the game before issuing this request.
            // The serializer sends just the signed resident index. The score is used locally.
            // Reject out-of-range values; do not invent an additional score threshold.
            let result = if word(frame, 8) <= 127 { 1u32 } else { 0u32 };
            Some(packet(op, &result.to_le_bytes()))
        }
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
    /// State is private to the game data directory. Invalid/unreadable storage disables gifts,
    /// but does not prevent the verified registration/search or the other local requests.
    pub fn arm_persistent<F>(&self, seed: u64, initial: Option<[u8; 12]>, store: F) -> bool
    where F: Fn([u8; 12]) -> bool + Send + Sync + 'static {
        let mut state = self.state.lock();
        if state.is_some() { return false; }
        let mut c = Capture::new();
        c.service.rng = seed.max(1);
        c.service.testing = DEVICE_REWARD_TEST;
        c.service.store = Some(Box::new(store));
        match initial.and_then(Mailbox::decode) {
            Some((mail, issued)) => { c.service.mail = mail; c.service.test_gift_issued = issued; }
            None => c.service.mail_enabled = false,
        }
        *state = Some(c); true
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
                        Ok(read) if read == n => { status = c.accept(&payload, memory); callback = c.notify_read(); n as u32 }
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
                    status = "local_response_delivered";
                    if let Some(mut gold) = c.pending_gold.take() {
                        if gold.offset < n {
                            let fallback = c.rx[gold.offset];
                            let (award_status, awarded) = deliver_gold(memory, gold.index, args[1], n, gold.offset, fallback);
                            status = award_status;
                            if awarded { c.rx[gold.offset] = 8; }
                        } else {
                            gold.offset -= n;
                            c.pending_gold = Some(gold);
                        }
                    }
                    if let Some(offset) = c.pending_claim.take() {
                        if offset < n {
                            let mail = c.service.mail;
                            if claim_capacity(memory, mail) == Some(true) && !mail.empty()
                                && c.service.commit(Mailbox::default()) {
                                status = "claim_committed_on_delivery";
                            } else {
                                let wire = args[1] + offset as u32;
                                let mut observed = [1];
                                if memory.write_bytes(wire, &[0]).is_ok() && read_exact(memory, wire, &mut observed).is_some() && observed[0] == 0 {
                                    c.rx[offset] = 0;
                                    status = "claim_refused_mail_retained";
                                } else { status = "claim_wire_unverified"; }
                            }
                        } else { c.pending_claim = Some(offset - n); }
                    }
                    if let Some(offset) = c.pending_breed.take() {
                        if offset < n {
                            if status != "gold_rollback_unverified" {
                                c.service.test_step += 1;
                                if status == "local_response_delivered" { status = "test_breed_delivered"; }
                            }
                        } else { c.pending_breed = Some(offset - n); }
                    }
                    if status == "gold_rollback_unverified" || status == "claim_wire_unverified" {
                        // Do not acknowledge an ambiguous reward. Require a new connection.
                        c.failed = true; c.rx.clear(); ERROR
                    } else {
                        payload.extend(c.rx.drain(..n)); n as u32
                    }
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
        let inventory = if matches!(id, 0 | 1 | 6 | 33) ||
            (matches!(id, 4 | 5 | 31 | 32) && payload.len() >= 8 && matches!(word(&payload, 4), 0x70 | 0x80 | 0x90 | 0xaa | 0xbb)) ||
            status.starts_with("gold_") || status.starts_with("claim_") || status.starts_with("test_") {
            Some(inventory_summary(memory))
        } else { None };
        let inventory = inventory.map(|s| format!("{s} test_step={} test_gift_issued={} pending_fruit={} pending_cows={}",
            c.service.test_step, c.service.test_gift_issued, c.service.mail.fruit, c.service.mail.cows));
        c.record(id, lr, args, value, prior, payload, status, inventory);
        Some(Reply { value, callback })
    }
    pub fn report(&self) -> Option<String> {
        let state = self.state.lock(); let c = state.as_ref()?;
        if c.events.is_empty() { return None; }
        let mut out = format!("WIPI_OFFLINE_PROBE_V5_TEST\nphase={:?} events={} dropped={} payload_bytes={} callback_drops={}\nmail_enabled={} pending_fruit={} pending_cows={} testing={} test_step={} test_gift_issued={}\nLocal experimental responses; no real network used. Private diagnostic.\n", c.phase, c.events.len(), c.dropped, c.bytes, c.callback_drops, c.service.mail_enabled, c.service.mail.fruit, c.service.mail.cows, c.service.testing, c.service.test_step, c.service.test_gift_issued);
        for cb in &c.callbacks {
            let _ = writeln!(out, "callback generation={} token={} kind={} address={:#010x} param={:#010x} status=0", cb.generation, cb.token, cb.kind, cb.address, cb.param);
        }
        for (i, e) in c.events.iter().enumerate() {
            let _ = writeln!(out, "seq={} svc={} lr={:#010x} phase={:?} after={:?} generation={} args={:08x?} return={:#010x} payload_status={} payload_len={}", i, e.id, e.lr, e.phase, e.after, e.generation, e.args, e.value, e.status, e.payload.len());
            if let Some(inventory) = &e.inventory { let _ = writeln!(out, "inventory {inventory}"); }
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
    impl ByteRead for Bytes { fn read_bytes(&self, a: u32, b: &mut [u8]) -> Result<usize> {
        let Some(src) = self.0.get(a as usize..a as usize + b.len()) else { return Ok(0); };
        b.copy_from_slice(src); Ok(b.len())
    } }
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
        let mut breed=vec![]; field(&mut breed,b"LOCAL003"); breed.extend_from_slice(&30u32.to_le_bytes()); breed.extend_from_slice(&0u32.to_le_bytes());
        send(&p,&mut m,&packet(0x70,&breed)); assert_eq!(read(&p,&mut m,12),12);
        assert!(matches!(word(&m.0,8200),0..=7));
        send(&p,&mut m,&packet(0x30,&[])); assert_eq!(read(&p,&mut m,100),ERROR);
        assert!(p.report().unwrap().contains("unsupported_or_invalid_request"));
        let mut phone=[0;24]; phone[..3].copy_from_slice(b"123"); assert!(local_response(&packet(0x60,&phone),true,&mut LocalService::new(),true).is_none());
    }
    #[test] fn breeding_probability_boundaries_and_reward_codes() {
        assert_eq!(breeding_result(30,75,2249,0),6);
        assert_eq!(breeding_result(30,75,2250,0),7);
        assert_eq!(breeding_result(0,75,0,0),7);
        assert_eq!(breeding_result(100,100,8500,0),7);
        for i in 60..80 { assert!(breeding_result(30,75,0,i) <= 5); }
        for i in 0..4 { assert_eq!(breeding_result(30,75,0,80+i*5),8+i); }
    }
    #[test] fn gifts_persist_and_claim_only_once() {
        let mut s = LocalService::new();
        let mut body=vec![]; field(&mut body,MAIL_ID);
        body.extend_from_slice(&2u32.to_le_bytes()); body.extend_from_slice(&1u32.to_le_bytes());
        let send=packet(0x80,&body);
        assert_eq!(word(&local_response(&send,true,&mut s,true).unwrap(),8),1);
        assert_eq!(word(&local_response(&send,true,&mut s,true).unwrap(),8),3);
        let mut restarted=LocalService::new();
        restarted.mail=Mailbox::decode(s.mail.encode(false)).unwrap().0;
        let list=local_response(&packet(0x90,&[]),true,&mut restarted,true).unwrap();
        assert_eq!(list.len(),40); assert_eq!(word(&list,8),1);
        assert_eq!(word(&list,32),2); assert_eq!(word(&list,36),1);
        let mut id=vec![]; field(&mut id,MAIL_ID);
        let claim=packet(0xaa,&id);
        assert_eq!(word(&local_response(&claim,true,&mut restarted,false).unwrap(),8),0);
        assert_eq!(restarted.mail, s.mail);
        assert_eq!(word(&local_response(&claim,true,&mut restarted,true).unwrap(),8),1);
        assert_eq!(restarted.mail, s.mail); // queued, not consumed
        assert!(restarted.commit(Mailbox::default())); // result delivery
        assert_eq!(word(&local_response(&claim,true,&mut restarted,true).unwrap(),8),0);
        assert_eq!(word(&local_response(&packet(0x90,&[]),true,&mut restarted,true).unwrap(),8),0);
        assert_eq!(restarted.mail.encode(false),EMPTY_MAIL_STATE);
    }
    #[test] fn invalid_mail_and_storage_failure_are_not_acknowledged() {
        let mut s=LocalService::new(); let mut body=vec![]; field(&mut body,MAIL_ID);
        body.extend_from_slice(&1u32.to_le_bytes()); body.extend_from_slice(&0u32.to_le_bytes());
        s.store=Some(Box::new(|_| false));
        assert_eq!(word(&local_response(&packet(0x80,&body),true,&mut s,true).unwrap(),8),3);
        assert!(s.mail.empty()); assert!(Mailbox::decode([0;12]).is_none());
        let mut id=vec![]; field(&mut id,b"01012345678"); id.extend_from_slice(&body[20..]);
        assert_eq!(word(&local_response(&packet(0x80,&id),true,&mut s,true).unwrap(),8),2);
    }
    use alloc::collections::BTreeMap;
    #[derive(Default)] struct Sparse(BTreeMap<u32,u8>);
        impl ByteRead for Sparse {
            fn read_bytes(&self, address:u32, out:&mut [u8]) -> Result<usize> {
                let mut n=0;
                for (i,b) in out.iter_mut().enumerate() {
                    let Some(v)=self.0.get(&(address+i as u32)) else { break; };
                    *b=*v; n+=1;
                }
                Ok(n)
            }
        }
        impl ByteWrite for Sparse {
            fn write_bytes(&mut self, address:u32, data:&[u8]) -> Result<()> {
                self.put(address,data); Ok(())
            }
        }
        impl Sparse {
            fn put(&mut self,a:u32,b:&[u8]) { for (i,v) in b.iter().enumerate() { self.0.insert(a+i as u32,*v); } }
            fn word(&mut self,a:u32,v:u32) { self.put(a,&v.to_le_bytes()); }
            fn block(&mut self,root:u32,slot:u32,h:u32,entry:u32,data:&[u8]) {
                self.word(root,slot); self.word(slot,h); self.put(0x17e308+h,&[1]);
                self.word(0x180b20+h*4,data.len() as u32); self.word(0x17eb20+h*4,entry);
                self.word(entry,entry+4); self.word(entry+4,data.len() as u32); self.put(entry+12,data);
            }
        }
    fn fixture() -> Sparse {
        let mut m=Sparse::default();
        m.word(0x176b40,0x17a6e0); m.word(0x17762c,0x17eb20);
        m.word(0x177630,0x17e308); m.word(0x177634,0x180b20);
        m
    }
    #[test] fn claim_capacity_checks_guest_slots_and_fruit() {
        let mut m=fixture();
        let mut pet=[0;34]; pet[0x21]=126;
        m.block(0x176918,0x174150,1,0x40001000,&pet);
        m.block(0x1768d4,0x1740d4,2,0x40002000,&[6,255,2]);
        m.block(0x176948,0x1740d8,3,0x40003000,&[1,0,0,0,0,0,0]);
        assert_eq!(claim_capacity(&m,Mailbox{fruit:1,cows:1}),Some(true));
        assert_eq!(claim_capacity(&m,Mailbox{fruit:2,cows:1}),Some(false));
        assert_eq!(claim_capacity(&m,Mailbox{fruit:1,cows:2}),Some(false));
        m.word(0x176918,0); assert_eq!(claim_capacity(&m,Mailbox{fruit:1,cows:0}),None);
    }
    #[test] fn reference_counts_are_not_boolean_flags() {
        let mut m=fixture();
        m.block(0x17691c,0x17415c,4,0x40004000,&[0;17]);
        m.put(0x17e308+4,&[3]);
        assert_eq!(equipment(&m).unwrap().1.len(),17);
        m.put(0x17e308+4,&[0]);
        assert!(equipment(&m).is_none());
    }
    #[test] fn test_rewards_and_persisted_unsolicited_parcel() {
        let mut s=LocalService::new(); s.testing=true;
        let mut body=vec![]; field(&mut body,b"LOCAL003");
        body.extend_from_slice(&30u32.to_le_bytes()); body.extend_from_slice(&0u32.to_le_bytes());
        for (i, expected) in TEST_REWARDS.iter().enumerate() {
            s.test_step=i;
            assert_eq!(word(&local_response(&packet(0x70,&body),true,&mut s,true).unwrap(),8),*expected);
        }
        let list=packet(0x90,&[]);
        assert_eq!(word(&local_response(&list,true,&mut s,true).unwrap(),8),1);
        assert!(s.test_gift_issued);
        assert_eq!(s.mail,Mailbox{fruit:1,cows:1});
        let (mail,issued)=Mailbox::decode(s.mail.encode(s.test_gift_issued)).unwrap();
        let mut restarted=LocalService::new(); restarted.testing=true; restarted.mail=mail; restarted.test_gift_issued=issued;
        assert_eq!(word(&local_response(&list,true,&mut restarted,true).unwrap(),8),1);
        assert!(restarted.commit(Mailbox::default()));
        assert_eq!(word(&local_response(&list,true,&mut restarted,true).unwrap(),8),0);
        assert_eq!(Mailbox::decode(restarted.mail.encode(true)),Some((Mailbox::default(),true)));
    }
    #[test] fn deterministic_sequence_through_transport_and_cancelled_request() {
        let p=OfflineProbe::default(); assert!(p.arm(0)); let mut m=fixture();
        m.block(0x17691c,0x17415c,4,0x40004000,&[0;17]);
        m.block(0x1768d4,0x1740d4,2,0x40002000,&[255;32]);
        m.block(0x176948,0x1740d8,3,0x40003000,&[0;7]);
        let mut body=vec![]; field(&mut body,b"LOCAL003");
        body.extend_from_slice(&30u32.to_le_bytes()); body.extend_from_slice(&0u32.to_le_bytes());
        m.put(0x40006000,&packet(0x70,&body));
        { let mut state=p.state.lock(); let c=state.as_mut().unwrap();
            c.reset(Phase::Ready); c.handshake=true; c.service.testing=true; }
        assert_eq!(p.dispatch(31,0,[FD,0x40006000,36,0,0,0],&mut m).unwrap().value,36);
        assert_eq!(p.dispatch(32,0,[FD,0x40007000,8,0,0,0],&mut m).unwrap().value,8);
        p.dispatch(33,0,[FD,0,0,0,0,0],&mut m).unwrap();
        assert_eq!(p.state.lock().as_ref().unwrap().service.test_step,0);
        for (i,expected) in TEST_REWARDS.iter().copied().enumerate() {
            { let mut state=p.state.lock(); let c=state.as_mut().unwrap();
                c.reset(Phase::Ready); c.handshake=true; }
            assert_eq!(p.dispatch(31,0,[FD,0x40006000,36,0,0,0],&mut m).unwrap().value,36);
            assert_eq!(p.state.lock().as_ref().unwrap().service.test_step,i);
            assert_eq!(p.dispatch(32,0,[FD,0x40007000,12,0,0,0],&mut m).unwrap().value,12);
            assert_eq!(guest_word(&m,0x40007008),Some(if (8..=11).contains(&expected) { 8 } else { expected }));
            assert_eq!(p.state.lock().as_ref().unwrap().service.test_step,i+1);
        }
        assert_eq!(&equipment(&m).unwrap().1[13..17], &[1,1,1,1]);
    }
    #[test] fn claim_is_consumed_only_when_result_byte_is_read() {
        let p=OfflineProbe::default(); assert!(p.arm(0)); let mut m=fixture();
        m.block(0x176918,0x174150,1,0x40001000,&[0;34]);
        m.block(0x1768d4,0x1740d4,2,0x40002000,&[255,255]);
        m.block(0x176948,0x1740d8,3,0x40003000,&[0;7]);
        let mut id=vec![]; field(&mut id,MAIL_ID);
        m.put(0x40006000,&packet(0xaa,&id));
        for cancel in [true,false] {
            { let mut state=p.state.lock(); let c=state.as_mut().unwrap();
                c.reset(Phase::Ready); c.handshake=true; c.service.mail=Mailbox{fruit:1,cows:1}; }
            assert_eq!(p.dispatch(31,0,[FD,0x40006000,28,0,0,0],&mut m).unwrap().value,28);
            assert_eq!(p.dispatch(32,0,[FD,0x40007000,8,0,0,0],&mut m).unwrap().value,8);
            assert_eq!(p.state.lock().as_ref().unwrap().service.mail,Mailbox{fruit:1,cows:1});
            if cancel { p.dispatch(33,0,[FD,0,0,0,0,0],&mut m).unwrap();
                assert_eq!(p.state.lock().as_ref().unwrap().service.mail,Mailbox{fruit:1,cows:1}); }
            else { assert_eq!(p.dispatch(32,0,[FD,0x40007008,4,0,0,0],&mut m).unwrap().value,4);
                assert!(p.state.lock().as_ref().unwrap().service.mail.empty()); }
        }
    }
    #[test] fn golden_equipment_delivery_and_fallback() {
        let mut m=fixture();
        let mut gear=[0;17]; gear[2]=5;
        m.block(0x17691c,0x17415c,4,0x40004000,&gear);
        for i in 0..4 {
            m.put(0x40005000,&packet(0x70,&2u32.to_le_bytes()));
            assert!(deliver_gold(&mut m,i,0x40005000,12,8,2).1);
            let (_, actual)=equipment(&m).unwrap();
            gear[13+i]=1; assert_eq!(actual.as_slice(),&gear[..]);
            let mut wire=[0;4]; read_exact(&m,0x40005008,&mut wire).unwrap();
            assert_eq!(u32::from_le_bytes(wire),8);
            m.put(0x40005000,&packet(0x70,&2u32.to_le_bytes()));
            assert_eq!(deliver_gold(&mut m,i,0x40005000,12,8,2),("gold_already_owned_fallback",false));
            read_exact(&m,0x40005008,&mut wire).unwrap(); assert_eq!(u32::from_le_bytes(wire),2);
        }
        m.word(0x17691c,0);
        assert_eq!(deliver_gold(&mut m,0,0x40005000,12,8,2),("gold_inventory_unverified_fallback",false));
    }
    #[test] fn gold_is_not_granted_until_result_delivery_and_close_cancels() {
        let p = OfflineProbe::default(); assert!(p.arm(0));
        let mut m = fixture();
        m.block(0x17691c,0x17415c,4,0x40004000,&[0;17]);
        let seed = (1u64..10000).find(|&seed| {
            let mut service = LocalService::new(); service.rng=seed;
            let roll=service.roll(10000); let reward=service.roll(100);
            breeding_result(100,75,roll,reward)==8
        }).unwrap();
        let mut body=vec![]; field(&mut body,b"LOCAL003");
        body.extend_from_slice(&100u32.to_le_bytes()); body.extend_from_slice(&0u32.to_le_bytes());
        let req=packet(0x70,&body); m.put(0x40006000,&req);
        for cancel in [true,false] {
            {
                let mut state=p.state.lock(); let c=state.as_mut().unwrap();
                c.reset(Phase::Ready); c.handshake=true; c.service.rng=seed;
            }
            assert_eq!(p.dispatch(31,0,[FD,0x40006000,36,0,0,0],&mut m).unwrap().value,36);
            assert_eq!(equipment(&m).unwrap().1[13],0);
            assert_eq!(p.dispatch(32,0,[FD,0x40007000,8,0,0,0],&mut m).unwrap().value,8);
            assert_eq!(equipment(&m).unwrap().1[13],0);
            if cancel {
                p.dispatch(33,0,[FD,0,0,0,0,0],&mut m).unwrap();
                assert!(p.state.lock().as_ref().unwrap().pending_gold.is_none());
            } else {
                assert_eq!(p.dispatch(32,0,[FD,0x40007008,1,0,0,0],&mut m).unwrap().value,1);
                assert_eq!(equipment(&m).unwrap().1[13],1);
                assert_eq!(p.dispatch(32,0,[FD,0x40007009,3,0,0,0],&mut m).unwrap().value,3);
                let mut wire=[0;4]; read_exact(&m,0x40007008,&mut wire).unwrap();
                assert_eq!(u32::from_le_bytes(wire),8);
                assert_eq!(p.dispatch(32,0,[FD,0x4000700c,4,0,0,0],&mut m).unwrap().value,WOULD_BLOCK);
                assert!(p.report().unwrap().contains("gold_power_granted"));
            }
        }
    }
    #[test] fn resident_event_uses_native_request_and_validates_width() {
        let mut s=LocalService::new();
        assert_eq!(word(&local_response(&packet(0xbb,&[2,0,0,0]),true,&mut s,true).unwrap(),8),1);
        assert_eq!(word(&local_response(&packet(0xbb,&[255,0,0,0]),true,&mut s,true).unwrap(),8),0);
        assert!(local_response(&packet(0xbb,&[0;8]),true,&mut s,true).is_none());
    }
    #[test] fn old_callback_cancelled() {
        let p=OfflineProbe::default(); let mut m=Bytes(vec![0;32768]); assert!(p.arm(0));
        let cb=call(&p,&mut m,0,[1,0,0,0,0,0]).callback.unwrap(); call(&p,&mut m,1,[0;6]); connect(&p,&mut m);
        assert_eq!(p.complete_callback(cb),None);
    }
}

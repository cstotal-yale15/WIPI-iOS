#!/usr/bin/env python3
"""Inspect private WIPIMEM2 captures. No dependencies; never modifies input.

Usage: python minigame_snapshots.py WIPI_DebugLogs.zip --address 0x1830c0:4
       python minigame_snapshots.py WIPI_DebugLogs.zip --diff-csv private_diff.csv
All output is private game diagnostic data; never commit it.
"""
import argparse
import bisect
import csv
import itertools
import struct
import zipfile
from dataclasses import dataclass
from pathlib import Path

CHUNK = 4096
MAX_FILE = 96 * 1024 * 1024


@dataclass
class Segment:
    start: int
    end: int
    data: bytes | None  # None = mapped but unreadable; absence = not reported


@dataclass
class Snapshot:
    name: str
    run: int
    seq: int
    stage: int
    mode: int
    total: int
    captured: int
    segments: list
    starts: list

    def lookup(self, start, end):
        i = bisect.bisect_right(self.starts, start) - 1
        if i < 0 or start >= self.segments[i].end:
            return 'absent', b''
        s = self.segments[i]
        if end > s.end:
            raise ValueError('lookup crosses a segment boundary')
        if s.data is None:
            return 'unread', b''
        return 'data', s.data[start-s.start:end-s.start]

    def value(self, addr, width):
        data = bytearray()
        for a in range(addr, addr + width):
            state, value = self.lookup(a, a+1)
            if state != 'data':
                return state
            data.extend(value)
        return int.from_bytes(data, 'little')


def parse(name, raw):
    if len(raw) > MAX_FILE or len(raw) < 56 or raw[:8] != b'WIPIMEM2':
        raise ValueError(f'{name}: invalid header/size')
    run, seq, stage, mode, count = struct.unpack_from('<QIIII', raw, 8)
    if stage > 3 or not count or (stage == 0) != (seq == 0):
        raise ValueError(f'{name}: invalid stage/count')
    pos = 32
    segments = []
    total = captured = end = 0
    def take(n):
        nonlocal pos
        if pos + n > len(raw)-24:
            raise ValueError(f'{name}: truncated payload')
        result = raw[pos:pos+n]
        pos += n
        return result
    for _ in range(count):
        base, n = struct.unpack('<II', take(8))
        if base < end or n == 0 or base+n > 0xffffffff:
            raise ValueError(f'{name}: invalid range')
        end = base+n
        total += n
        if total > MAX_FILE:
            raise ValueError(f'{name}: invalid declared size')
        for a in range(base, end, CHUNK):
            want = min(CHUNK, end-a)
            got, = struct.unpack('<I', take(4))
            if got > want:
                raise ValueError(f'{name}: invalid read length')
            if got:
                segments.append(Segment(a, a+got, take(got)))
                captured += got
            if got < want:
                segments.append(Segment(a+got, a+want, None))
    if pos != len(raw)-24 or raw[pos:pos+8] != b'WIPIEND2':
        raise ValueError(f'{name}: invalid footer')
    if (total, captured) != struct.unpack_from('<QQ', raw, pos+8) or not captured:
        raise ValueError(f'{name}: invalid counts')
    return Snapshot(name, run, seq, stage, mode, total, captured,
                    segments, [s.start for s in segments])


def snapshots(path):
    if path.suffix.lower() == '.zip':
        with zipfile.ZipFile(path) as z:
            for entry in z.infolist():
                if Path(entry.filename).name.startswith('Tycoon3_Stage') and entry.filename.endswith('.wmem'):
                    if entry.file_size > MAX_FILE:
                        raise ValueError(f'{entry.filename}: oversized snapshot')
                    yield parse(entry.filename, z.read(entry))
    elif path.is_dir():
        for p in path.glob('Tycoon3_Stage*.wmem'):
            if p.stat().st_size > MAX_FILE:
                raise ValueError(f'{p}: oversized snapshot')
            yield parse(p.name, p.read_bytes())
    else:
        if path.stat().st_size > MAX_FILE:
            raise ValueError(f'{path}: oversized snapshot')
        yield parse(path.name, path.read_bytes())


def changes(old, new):
    # Sweep both address maps, not their allocation/chunk indexes. This also
    # handles ranges whose base/length changes between snapshots.
    boundaries = sorted({x for s in old.segments + new.segments for x in (s.start, s.end)})
    for a, b in zip(boundaries, boundaries[1:]):
        sa, x = old.lookup(a,b)
        sb, y = new.lookup(a,b)
        if sa == sb == 'data':
            if x == y:
                continue
            i = 0
            while i < b-a:
                if x[i] == y[i]:
                    i += 1
                    continue
                j = i+1
                while j < b-a and x[j] != y[j]:
                    j += 1
                yield a+i, j-i, 'changed', x[i:j], y[i:j]
                i = j
        elif sa != sb:
            kind = 'unread_transition' if 'unread' in (sa,sb) else ('new' if sa == 'absent' else 'removed')
            yield a, b-a, kind, x, y


def address(text):
    a, _, width = text.partition(':')
    addr, width = int(a,0), int(width or '4',0)
    if width not in (1,2,4,8) or not 0 <= addr <= 0xffffffff-width+1:
        raise argparse.ArgumentTypeError('use address:width, width=1/2/4/8')
    return addr,width


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('input', type=Path, help='debug ZIP, snapshot directory, or one .wmem')
    p.add_argument('--address', type=address, action='append', default=[])
    p.add_argument('--diff-csv', type=Path, help='optional untruncated byte-range diffs; new file only')
    args = p.parse_args()
    items = sorted(snapshots(args.input), key=lambda s:(s.run,s.seq))
    if not items:
        p.error('no v2 snapshots found (legacy CSV cannot recover omitted bytes)')
    pairs = []
    for run, group in itertools.groupby(items, key=lambda s:s.run):
        print(f'Run {run}')
        prev = None
        for s in group:
            if (prev is None and s.seq != 0) or (prev is not None and s.seq != prev.seq+1):
                print('  WARNING: missing or duplicate capture sequence')
            print(f'  seq={s.seq} stage={s.stage} raw_mode={s.mode if s.mode != 0xffffffff else "unknown"} read={s.captured}/{s.total} missing={s.total-s.captured} {s.name}')
            for a,w in args.address:
                print(f'    0x{a:08x}:{w} = {s.value(a,w)}')
            if prev is not None and s.seq > prev.seq:
                pairs.append((prev,s))
            prev = s
    if args.diff_csv:
        with args.diff_csv.open('x', newline='', encoding='utf-8') as f:
            writer = csv.writer(f)
            writer.writerow(['run','old_seq','new_seq','address','length','status','old_hex','new_hex'])
            for old,new in pairs:
                counts = {}
                for a,n,kind,x,y in changes(old,new):
                    writer.writerow([old.run,old.seq,new.seq,f'0x{a:08x}',n,kind,x.hex(),y.hex()])
                    counts[kind] = counts.get(kind,0)+n
                print(f'  {old.run} {old.seq}->{new.seq}: {counts}')


if __name__ == '__main__':
    main()

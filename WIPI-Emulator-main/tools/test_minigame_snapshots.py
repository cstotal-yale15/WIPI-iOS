import struct
import unittest
from minigame_snapshots import parse, changes, CHUNK


def fixture(seq, regions):
    # Synthetic bytes only, mirrors WIPIMEM2 wire format.
    out = bytearray(b'WIPIMEM2' + struct.pack('<QIIII', 123,seq,int(seq != 0),1,len(regions)))
    total = captured = 0
    for base,n,parts in regions:
        out += struct.pack('<II',base,n)
        assert len(parts) == (n+CHUNK-1)//CHUNK
        total += n
        for data in parts:
            out += struct.pack('<I',len(data))+data
            captured += len(data)
    return bytes(out + b'WIPIEND2' + struct.pack('<QQ',total,captured))


class TestSnapshots(unittest.TestCase):
    def test_large_changes_no_limit(self):
        n = 30*CHUNK
        old = parse('a',fixture(0,[(0x1000,n,[b'\0'*CHUNK]*30)]))
        new = parse('b',fixture(1,[(0x1000,n,[b'\1'*CHUNK]*30)]))
        self.assertEqual(sum(x[1] for x in changes(old,new)),n)
    def test_range_changes_and_unknown(self):
        old = parse('a',fixture(0,[(0x1000,5,[b'abcde']),(0x2000,5,[b'12'])]))
        new = parse('b',fixture(1,[(0x1002,4,[b'cXef']),(0x2000,5,[b'12345'])]))
        self.assertEqual([(a,n,k) for a,n,k,_,_ in changes(old,new)],[(0x1000,2,'removed'),(0x1003,1,'changed'),(0x1005,1,'new'),(0x2002,3,'unread_transition')])
        self.assertEqual(old.value(0x2000,4),'unread')
        self.assertEqual(new.value(0x1000,1),'absent')
        self.assertEqual(new.value(0x1002,2),int.from_bytes(b'cX','little'))
    def test_corruption(self):
        raw = fixture(0,[(0x1000,1,[b'a'])])
        for b in [raw[:-1],raw[:-8]+b'\0'*8, b'INVALID!'+raw[8:]]:
            with self.assertRaises(ValueError): parse('bad',b)


if __name__ == '__main__': unittest.main()

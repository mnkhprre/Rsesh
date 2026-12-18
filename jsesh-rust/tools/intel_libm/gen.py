"""Translates HotSpot's x86_64 libm stubs into `src/awt_geom/intel_libm_programs.rs`.

Usage: python3 gen.py <dir> <output.rs>

<dir> holds the files `constants.cpp`, `sin.cpp`, `cos.cpp`, `pow.cpp` and
`cbrt.cpp`: `src/hotspot/cpu/x86/stubGenerator_x86_64_<name>.cpp` from the
OpenJDK sources (https://github.com/openjdk/jdk26u). Each instruction of the
stubs becomes a call to a `Machine` method of `src/awt_geom/intel_libm.rs`.
"""
import re, sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import parse
parse.HS = sys.argv[1]
from parse import *

TBASE = 0x10000
tabs, order = tables()
addr = {}
pos = TBASE
words = []  # u32 words from TBASE
for name in order:
    align, vals = tabs[name]
    while pos % 16:
        words.append(0); pos += 4
    addr[name] = pos
    words += vals
    pos += 4 * len(vals)

OPS = set()

def classify(a, aliases):
    """('R', i) / ('X', i) / ('I', value) / ('M', address expression)."""
    a = re.sub(r'/\*.*?\*/', '', a).strip()
    if a in GPR:
        return ('R', GPR.index(a))
    m = re.match(r'xmm(\d+)$', a)
    if m:
        return ('X', int(m.group(1)))
    if a.startswith('ExternalAddress('):
        inner = a[len('ExternalAddress('):-1].strip()
        m = re.match(r'(\w+)\s*(?:\+\s*(\d+))?$', inner)
        name, off = m.group(1), int(m.group(2) or 0)
        tname = aliases.get(name, '_' + name)
        return ('M', '0x%x' % (addr[tname] + off))
    if a.startswith('Address('):
        parts = split_args(a[len('Address('):-1])
        base = 'm.r[%d]' % GPR.index(parts[0])
        if len(parts) == 2:
            return ('M', '%s.wrapping_add(%s)' % (base, imm(int(parts[1], 0))))
        index = GPR.index(parts[1])
        scale = int(parts[2].split('_')[1])
        disp = int(parts[3], 0) if len(parts) > 3 else 0
        return ('M', '%s.wrapping_add(m.r[%d].wrapping_mul(%d)).wrapping_add(%s)' % (base, index, scale, imm(disp)))
    if a == 'INT_MIN':
        return ('I', -2147483648)
    if re.match(r'^-?(0x[0-9a-fA-F]+|\d+)[UL]*$', a):
        v = int(a.rstrip('UL'), 0)
        if v >= 2**63: v -= 2**64
        return ('I', v)
    raise Exception('operand ' + a)

def imm(v):
    return '0x%x' % (v & 0xFFFFFFFFFFFFFFFF)

def v64(o):
    k, v = o
    return {'R': 'm.r[%s]', 'X': 'm.x[%s][0]', 'I': None, 'M': 'm.ld(%s, 8)'}[k] % v if k != 'I' else imm(v)

def v32(o):
    k, v = o
    if k == 'M':
        return 'm.ld(%s, 4)' % v
    return v64(o)

def v128(o):
    k, v = o
    if k == 'X':
        return 'm.x[%d]' % v
    if k == 'M':
        return 'm.ld128(%s)' % v
    raise Exception('128-bit operand')

SIMPLE32 = {'addl', 'subl', 'cmpl', 'andl', 'orl', 'xorl', 'testl'}
SIMPLE64 = {'addq', 'subq', 'sbbq', 'cmpq', 'andq', 'orq', 'imulq'}
SD = {'addsd', 'subsd', 'mulsd', 'divsd', 'sqrtsd'}
P128 = {'addpd': 'addpd', 'subpd': 'subpd', 'mulpd': 'mulpd', 'mulss': 'mulss', 'andpd': 'and128', 'pand': 'and128',
        'orpd': 'or128', 'por': 'or128', 'xorpd': 'xor128', 'paddd': 'paddd', 'paddq': 'paddq',
        'unpcklpd': 'unpcklpd', 'unpckhpd': 'unpckhpd', 'rcpps': 'rcpps'}
SHIFTS = {'shll': (32, 0), 'shrl': (32, 1), 'sarl': (32, 2), 'shlq': (64, 0), 'shrq': (64, 1)}

def emit(op, args, aliases):
    o = [classify(x, aliases) for x in args]
    k = [x[0] for x in o]
    d = o[0][1] if o else None
    OPS.add(op)
    if op in SIMPLE32:
        return 'm.%s(%d, %s);' % (op, d, v32(o[1]))
    if op in SIMPLE64:
        return 'm.%s(%d, %s);' % (op, d, v64(o[1]))
    if op == 'cmp64':
        return 'm.cmpq(%d, %s);' % (d, v64(o[1]))
    if op == 'negl':
        return 'm.negl(%d);' % d
    if op in SHIFTS:
        bits, kind = SHIFTS[op]
        cnt = imm(o[1][1]) if len(o) > 1 else 'm.r[1]'
        return 'm.shift(%d, %s, %d, %d);' % (d, cnt, bits, kind)
    if op == 'mull':
        return 'm.mull(%s);' % v64(o[0])
    if op == 'bsrl':
        return 'm.bsr(%d, %s & 0xffff_ffff);' % (d, v64(o[1]))
    if op == 'bsrq':
        return 'm.bsr(%d, %s);' % (d, v64(o[1]))
    if op == 'movl':
        if k[0] == 'R':
            return 'm.r[%d] = %s & 0xffff_ffff;' % (d, v32(o[1]))
        return 'm.st(%s, 4, %s);' % (o[0][1], v32(o[1]))
    if op == 'movw':
        return 'm.movw(%d, m.ld(%s, 2));' % (d, o[1][1])
    if op == 'mov64':
        return 'm.r[%d] = %s;' % (d, v64(o[1]))
    if op == 'lea':
        return 'm.r[%d] = %s;' % (d, o[1][1])
    if op in ('movq', 'movdq', 'movdl', 'movsd'):
        mask = ' & 0xffff_ffff' if op == 'movdl' else ''
        if k[0] == 'R':
            return 'm.r[%d] = %s%s;' % (d, v64(o[1]), mask)
        if k[0] == 'M':
            return 'm.st(%s, 8, %s);' % (o[0][1], v64(o[1]))
        if op == 'movsd' and k[1] == 'X':
            return 'm.x[%d][0] = m.x[%d][0];' % (d, o[1][1])
        return 'm.x[%d] = [%s%s, 0];' % (d, v64(o[1]), mask)
    if op in ('movdqu', 'movapd'):
        if k[0] == 'M':
            return 'm.st128(%s, m.x[%d]);' % (o[0][1], o[1][1])
        return 'm.x[%d] = %s;' % (d, v128(o[1]))
    if op == 'movddup':
        return '{ let v = %s; m.x[%d] = [v, v]; }' % (v64(o[1]), d)
    if op in SD:
        return 'm.%s(%d, %s);' % (op, d, v64(o[1]))
    if op in P128:
        return 'm.%s(%d, %s);' % (P128[op], d, v128(o[1]))
    if op in ('psllq', 'psrlq', 'psrld'):
        return 'm.%s(%d, %s);' % (op, d, imm(o[1][1]))
    if op == 'pshufd':
        return 'm.pshufd(%d, %s, %s);' % (d, v128(o[1]), imm(o[2][1]))
    if op == 'pextrw':
        return 'm.pextrw(%d, %d, %s);' % (d, o[1][1], imm(o[2][1]))
    if op == 'pinsrw':
        return 'm.pinsrw(%d, %s, %s);' % (d, v64(o[1]), imm(o[2][1]))
    if op in ('cvtsi2sdl', 'cvtsi2sdq', 'cvttsd2sil', 'cvttsd2siq'):
        return 'm.%s(%d, %s);' % (op, d, v64(o[1]))
    if op == 'ucomisd':
        return 'm.ucomisd(%d, %s);' % (d, v64(o[1]))
    if op == 'enter':
        return 'm.enter();'
    if op == 'leave':
        return 'm.leave();'
    if op == 'push_ppx':
        return 'm.pushq(%d);' % d
    if op == 'pop_ppx':
        return 'm.popq(%d);' % d
    raise Exception('no translation for %s %s' % (op, args))

def program(fname, func):
    ins, aliases = body(fname, func)
    labels = {}
    real = []
    for op, args in ins:
        if op == 'bind':
            labels[args[0]] = len(real)
        else:
            real.append((op, args))
    # Blocks start at jump targets and after unconditional jumps / returns.
    starts = {0} | set(labels.values())
    for k, (op, args) in enumerate(real):
        if op in ('jmp', 'ret') and k + 1 < len(real):
            starts.add(k + 1)
    starts = sorted(s for s in starts if s < len(real))
    block_of = {st: b for b, st in enumerate(starts)}
    out = ['    let mut blk = 0u32;', '    loop {', '        match blk {']
    for b, st in enumerate(starts):
        end = starts[b + 1] if b + 1 < len(starts) else len(real)
        out.append('            %d => {' % b)
        terminated = False
        for k in range(st, end):
            op, args = real[k]
            if op in ('jcc', 'jccb'):
                out.append('                if m.cond(Cond::%s) {' % args[0].split('::')[1].capitalize())
                out.append('                    blk = %d;' % block_of[labels[args[1]]])
                out.append('                    continue;')
                out.append('                }')
                continue
            if op == 'jmp':
                out.append('                blk = %d;' % block_of[labels[args[0]]])
                out.append('                continue;')
                terminated = True
                continue
            if op == 'ret':
                out.append('                return;')
                terminated = True
                continue
            if len(args) == 3 and any(x.startswith('ExternalAddress') for x in args) and op not in ('pextrw', 'pinsrw', 'pshufd'):
                args = args[:-1]
            out.append('                ' + emit(op, args, aliases))
        if not terminated:
            out.append('                blk = %d;' % (b + 1))
        out.append('            }')
    out += ['            _ => unreachable!(),', '        }', '    }']
    return out

progs = {}
for f, fn in STUBS:
    progs[f] = program(f, fn)

header = open(os.path.join(parse.HS, 'pow.cpp')).read().split('*/')[0]
lic = '\n'.join('// ' + l.lstrip('/*').rstrip() if l.strip() not in ('/*',) else '//' for l in header.split('\n'))
res = ['// Generated from OpenJDK HotSpot src/hotspot/cpu/x86/stubGenerator_x86_64_{constants,sin,cos,pow,cbrt}.cpp',
       '// (openjdk/jdk26u) by a translator script: do not edit by hand.',
       '// constants.cpp: Copyright (c) 2022, 2025, Oracle and/or its affiliates.', '// The copyright notice of the stub files follows.', '//', lic, '',
       'use super::intel_libm::{Cond, Machine};', '',
       '/// Base address of [`TABLES`] in the emulated memory.',
       'pub const TABLE_BASE: u64 = 0x%x;' % TBASE, '',
       '/// The constant tables of the stubs, as little-endian bytes.',
       'pub static TABLES: [u8; %d] = [' % (4 * len(words))]
bs = []
for w in words:
    bs += [(w >> (8 * i)) & 0xff for i in range(4)]
for k in range(0, len(bs), 16):
    res.append('    ' + ' '.join('0x%02x,' % v for v in bs[k:k+16]))
res.append('];')
for f, _ in STUBS:
    res.append('')
    res.append('/// `StubGenerator::generate_libm%s`.' % f.capitalize())
    res.append('pub fn %s(m: &mut Machine) {' % f)
    res += progs[f]
    res.append('}')
open(sys.argv[2], 'w').write('\n'.join(res) + '\n')
print(len(OPS), 'ops')

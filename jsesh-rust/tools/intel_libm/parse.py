import re, sys, os
# The directory of the HotSpot stub sources (set by gen.py).
HS = '.'
GPR = ['rax','rcx','rdx','rbx','rsp','rbp','rsi','rdi','r8','r9','r10','r11','r12','r13','r14','r15']

def split_args(s):
    out, depth, cur = [], 0, ''
    for c in s:
        if c == '(':
            depth += 1
        elif c == ')':
            depth -= 1
        if c == ',' and depth == 0:
            out.append(cur.strip()); cur = ''
        else:
            cur += c
    if cur.strip():
        out.append(cur.strip())
    return out

def tables():
    """All `static const juint _NAME[] = {...};` arrays, in file order."""
    res = {}
    order = []
    for f in ['constants', 'sin', 'cos', 'pow', 'cbrt']:
        src = open(os.path.join(HS, f + '.cpp')).read()
        src = re.sub(r'//[^\n]*', '', src)
        for m in re.finditer(r'ATTRIBUTE_ALIGNED\((\d+)\)\s*static const (juint|jushort|jlong|julong)\s+(_\w+)\[\]\s*=\s*\{(.*?)\};', src, re.S):
            align, typ, name, body = m.groups()
            assert typ == 'juint', typ
            vals = [int(v.strip().rstrip('UL').rstrip('U'), 0) for v in body.split(',') if v.strip()]
            assert name not in res, name
            res[name] = (int(align), vals)
            order.append(name)
    return res, order

def body(fname, func):
    src = open(os.path.join(HS, fname + '.cpp')).read()
    i = src.index('address StubGenerator::' + func + '()')
    j = src.index('\n}\n', i)
    text = src[i:j]
    aliases = dict(re.findall(r'address\s+(\w+)\s*=\s*\(address\)(_\w+);', text))
    lines = text.split('\n')
    ins = []
    skip = 0
    stack = []
    for raw in lines:
        l = re.sub(r'//.*', '', raw).strip()
        if l.startswith('#ifdef _WIN64'):
            stack.append('skip'); continue
        if l.startswith('#endif'):
            stack.pop(); continue
        if l.startswith('if (VM_Version::supports_sse3())'):
            stack.append('then'); continue
        if l == '} else {':
            stack[-1] = 'else'; continue
        if l == '}' and stack and stack[-1] in ('then', 'else'):
            stack.pop(); continue
        if any(s in ('skip', 'else') for s in stack):
            continue
        m = re.match(r'__ (\w+)\((.*)\);$', l)
        if m:
            ins.append((m.group(1), split_args(m.group(2))))
        elif l.startswith('__'):
            raise Exception('unparsed ' + l)
        elif l.startswith('if') or l.startswith('#'):
            raise Exception('unhandled ' + l)
    return ins, aliases

STUBS = [('sin', 'generate_libmSin'), ('cos', 'generate_libmCos'), ('pow', 'generate_libmPow'), ('cbrt', 'generate_libmCbrt')]

if __name__ == '__main__':
    HS = sys.argv[1]
    forms = {}
    for f, fn in STUBS:
        ins, al = body(f, fn)
        for op, args in ins:
            kinds = []
            for a in args:
                if a in GPR: kinds.append('R')
                elif re.match(r'xmm\d+$', a): kinds.append('X')
                elif a.startswith('ExternalAddress'): kinds.append('E')
                elif a.startswith('Address'): kinds.append('M' + str(len(split_args(a[8:-1]))))
                elif a.startswith('L_') or a.startswith('B1') : kinds.append('L')
                elif a.startswith('Assembler::'): kinds.append('C')
                elif a.startswith('RuntimeAddress'): kinds.append('RT')
                elif re.match(r'^-?(0x)?[0-9a-fA-F]+[UL]*$', a): kinds.append('I')
                else: kinds.append('?' + a)
            forms.setdefault(op + '(' + ','.join(kinds) + ')', 0)
            forms[op + '(' + ','.join(kinds) + ')'] += 1
    for k in sorted(forms): print(k, forms[k])

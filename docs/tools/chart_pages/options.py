"""Reads the table of chart style options out of src/chart_style.rs, so the settings tables of the manual match the application."""
import re, json, pathlib
SRC = pathlib.Path(__file__).resolve().parents[3] / 'src' / 'chart_style.rs'
t = open(SRC).read()

def split_args(s):
    args, depth, cur, instr = [], 0, '', False
    i = 0
    while i < len(s):
        c = s[i]
        if instr:
            cur += c
            if c == '\\': cur += s[i+1]; i += 1
            elif c == '"': instr = False
        elif c == '"': instr = True; cur += c
        elif c in '([{': depth += 1; cur += c
        elif c in ')]}': depth -= 1; cur += c
        elif c == ',' and depth == 0: args.append(cur.strip()); cur = ''
        else: cur += c
        i += 1
    if cur.strip(): args.append(cur.strip())
    return args

def call_at(body, start):
    i = body.index('(', start); depth = 0; instr = False; j = i
    while True:
        c = body[j]
        if instr:
            if c == '\\': j += 1
            elif c == '"': instr = False
        elif c == '"': instr = True
        elif c == '(': depth += 1
        elif c == ')':
            depth -= 1
            if depth == 0: break
        j += 1
    return body[i+1:j], j+1

CONSTS = {}
for m in re.finditer(r'const (\w+): &\[\(&str, &str\)\] = &\[(.*?)\];', t, re.S):
    CONSTS[m.group(1)] = [v[1] for v in re.findall(r'\("([^"]*)",\s*"([^"]*)"\)', m.group(2))]
TYPE_CONSTS = {}
for m in re.finditer(r'const (\w+): \[ChartTypeV1; \d+\] =\s*\[(.*?)\];', t, re.S):
    TYPE_CONSTS[m.group(1)] = re.findall(r'ChartTypeV1::(\w+)', m.group(2))
for m in re.finditer(r'const (\w+): \[ChartTypeV1; 1\] = \[ChartTypeV1::(\w+)\];', t): TYPE_CONSTS[m.group(1)] = [m.group(2)]
IDS = dict(re.findall(r'const (ID_\w+): &str = "([^"]+)";', t))

def s(a): return a.strip().strip('"') if a.startswith('"') else a

def kind_info(k):
    if k.startswith('K::Choice'):
        ch = re.search(r'choices: (&\[.*?\]|\w+),\s*default: "([^"]*)"', k, re.S)
        if ch:
            raw, dflt = ch.groups()
            vals = re.findall(r'\("([^"]*)",\s*"([^"]*)"\)', raw) if raw.startswith('&[') else None
            names = [v[1] for v in vals] if vals else CONSTS.get(raw, [raw])
            dn = None
            if vals:
                for key, name in vals:
                    if key == dflt: dn = name
            elif raw in CONSTS:
                dn = None
            return {'kind': 'choice', 'values': names, 'default': dn}
        return {'kind': 'choice', 'values': [], 'default': None}
    if k.startswith('K::Toggle'):
        d = re.search(r'default: (true|false)', k); return {'kind': 'toggle', 'default': (d.group(1) == 'true') if d else None}
    if k.startswith('K::OptionalNumber'): 
        r = re.search(r'min: ([-\d.]+), max: ([-\d.]+)', k); return {'kind': 'optnum', 'min': r.group(1) if r else None, 'max': r.group(2) if r else None}
    if k.startswith('K::Number'):
        r = re.search(r'min: ([-\d.]+), max: ([-\d.]+),.*?default: ([-\d.]+)', k, re.S)
        return {'kind': 'number', 'min': r.group(1), 'max': r.group(2), 'default': r.group(3)} if r else {'kind': 'number'}
    if k.startswith('K::Color'): return {'kind': 'color'}
    if k.startswith('K::Text'): return {'kind': 'text'}
    if k.startswith('K::Segments'): return {'kind': 'segments'}
    return {'kind': k}

def parse(body):
    out = []
    for m in re.finditer(r'\b(opt|chart_opt|series_opt)\(', body):
        # skip the const fn definitions
        if body[max(0, m.start()-9):m.start()].endswith('const fn '): continue
        try: inner, end = call_at(body, m.start())
        except Exception: continue
        a = split_args(inner)
        fn = m.group(1)
        if fn == 'opt': oid, comp, group, label, hint, kind = a[:6]
        elif fn == 'chart_opt': oid, group, label, hint, kind = a[:5]; comp = None
        else: oid, group, label, hint, kind = a[:5]; comp = 'Series'
        tail = body[end:end+400]
        ty = re.match(r'\s*\.for_types\(\s*(&?[\w:\[\], ]+?)\s*\)', tail)
        types = []
        if ty:
            raw = ty.group(1).lstrip('&')
            if raw.startswith('['): types = re.findall(r'ChartTypeV1::(\w+)', raw)
            else: types = TYPE_CONSTS.get(raw, re.findall(r'ChartTypeV1::(\w+)', raw))
        oid = IDS.get(oid, s(oid))
        out.append({'id': oid, 'component': comp[3:] if comp and comp.startswith('C::') else comp, 'group': s(group), 'label': s(label), 'hint': s(hint), 'info': kind_info(kind), 'types': types})
    return out

i = t.index('pub(crate) static OPTIONS'); j = t.index('pub(crate) static SERIES_OPTIONS')
OPTIONS = parse(t[i:j])
k = t.index('pub(crate) static SERIES_OPTIONS'); SERIES = parse(t[k:k+6000])
if __name__ == '__main__':
    print(len(OPTIONS), len(SERIES))
    for o in OPTIONS[:8] + SERIES[:3]: print(o)

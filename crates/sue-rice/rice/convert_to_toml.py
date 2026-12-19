import re, json, sys, pathlib
ROOT = pathlib.Path(__file__).resolve().parent

LINE = re.compile(r'^(\s*)([A-Za-z_][A-Za-z0-9_]*)\s*:\s*')
def parse_value(rest):
    """Returns (literal_text, python_value, remainder_after_semicolon)."""
    rest = rest.lstrip()
    if rest.startswith('"'):
        m = re.match(r'"([^"]*)"', rest)
        if not m: raise ValueError('bad string: ' + rest[:60])
        lit, val = m.group(0), m.group(1)
        after = rest[m.end():]
    else:
        m = re.match(r'(true|false|-?\d+(?:\.\d+)?)', rest)
        if not m: raise ValueError('bad value: ' + rest[:60])
        lit = m.group(1)
        val = {'true': True, 'false': False}.get(lit) if lit in ('true','false') else (float(lit) if '.' in lit else int(lit))
        after = rest[m.end():]
    after = after.lstrip()
    if not after.startswith(';'): raise ValueError('no ;: ' + rest[:60])
    return lit, val, after[1:]

def parse_meta(comment):
    """Returns dict with optional doc, range, choices, kind."""
    out = {}
    c = comment.strip()
    m = re.match(r'@(text|keybind|color|shader)\b\s*(.*)$', c)
    if m:
        out['kind'] = m.group(1); c = m.group(2).strip()
    m = re.match(r'\[(-?[\d.]+)\.\.(-?[\d.]+)\]\s*(.*)$', c)
    if m:
        out['range'] = (m.group(1), m.group(2)); c = m.group(3).strip()
    m = re.match(r'\{([^}]*)\}\s*(.*)$', c)
    if m:
        out['choices'] = m.group(1).split('|'); c = m.group(2).strip()
    if c: out['doc'] = c
    return out

def num(text):
    return text  # kept as written; TOML accepts 0, 1.0, -100, 0.0

def toml_str(s):
    return json.dumps(s, ensure_ascii=False)

def convert_default(src_files):
    settings = []   # (section, key, lit, val, meta)
    for path in src_files:
        section = None
        for raw in path.read_text(encoding='utf-8').split('\n'):
            s = raw.strip()
            if not s or s.startswith('#'): continue
            if s.endswith('{') and not LINE.match(raw):
                section = s[:-1].strip(); continue
            if s == '}': section = None; continue
            m = LINE.match(raw)
            if not m: raise ValueError(f'unparsed: {path}: {raw}')
            if section is None: raise ValueError(f'outside section: {raw}')
            key = m.group(2)
            lit, val, after = parse_value(raw[m.end():])
            comment = ''
            after = after.strip()
            cm = re.match(r'/\*\s*(.*?)\s*\*/\s*$', after)
            if after and not cm: raise ValueError(f'trailing junk: {raw}')
            if cm: comment = cm.group(1)
            settings.append((section, key, lit, val, parse_meta(comment)))
    return settings

def render_default(settings):
    out = ['# Sue\'s rice: every setting, its value, and how Settings shows it.',
           '# Generated from default.suerice and appearance.conf.',
           '#   value    the setting\'s value',
           '#   doc      the description Settings shows',
           '#   range    [least, most] for a slider',
           '#   choices  the options of a dropdown',
           '#   kind     text, keybind, color or shader: forces that widget', '']
    current = None
    for section, key, lit, val, meta in settings:
        if section != current:
            out.append(f'[{section}]') if False else None
            current = section
        out.append(f'[{section}.{key}]')
        out.append(f'value = {lit}')
        if 'kind' in meta: out.append(f'kind = "{meta["kind"]}"')
        if 'range' in meta: out.append(f'range = [{meta["range"][0]}, {meta["range"][1]}]')
        if 'choices' in meta: out.append('choices = [' + ', '.join(toml_str(c) for c in meta['choices']) + ']')
        if 'doc' in meta: out.append(f'doc = {toml_str(meta["doc"])}')
        out.append('')
    return '\n'.join(out).rstrip() + '\n'

def convert_preset(path):
    lines = [l for l in path.read_text(encoding='utf-8').split('\n')]
    section=None; body=[]; pairs=[]
    for raw in lines:
        s=raw.strip()
        if not s or s.startswith('#'): continue
        if s.endswith('{') and not LINE.match(raw):
            section=s[:-1].strip(); continue
        if s=='}': section=None; continue
        m=LINE.match(raw); lit,val,after=parse_value(raw[m.end():])
        pairs.append((section,m.group(2),lit))
    return pairs

def render_preset(header, pairs):
    out=[l for l in header.split('\n')]
    cur=None
    for section,key,lit in pairs:
        if section!=cur:
            out.append(''); out.append(f'[{section}]'); cur=section
        out.append(f'{key} = {lit}')
    return '\n'.join(out).rstrip()+'\n'

if __name__=='__main__':
    settings = convert_default([ROOT/'default.suerice', ROOT/'appearance.conf'])
    (ROOT/'default.toml').write_text(render_default(settings), encoding='utf-8')
    print('settings:', len(settings))
    (ROOT/'presets').mkdir(exist_ok=True)
    for name in ['void','paper','graphite','gray']:
        p = ROOT/'presets'/f'{name}.suerice'
        header=[l for l in p.read_text(encoding='utf-8').split('\n') if l.startswith('#')]
        pairs=convert_preset(p)
        (ROOT/'presets'/f'{name}.toml').write_text(render_preset('\n'.join(header), pairs), encoding='utf-8')
        print(name, 'pairs:', len(pairs))

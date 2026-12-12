"""Scores the rewriting test. Usage: python3 rewriting.py OUTPUT

OUTPUT is what `cargo test rewriting_by_a_model -- --ignored --nocapture` printed.
"""
import re, sys
text = open(sys.argv[1]).read()
text = re.sub(r'\\+u\{([0-9a-f]+)\}', lambda m: chr(int(m.group(1), 16)), text)
rows = re.findall(r'^\[(\w+)\] ([\d.]+)s (.*)$', text, re.M)
said = {k: [(float(t), r) for k2, t, r in rows if k2 == k] for k in ('clearer', 'shorter', 'punctuate', 'edit')}
def report(t): return 'hursday' in t and 'riday' not in t and 'Priya' in t and 'I can' not in t and "I'll" not in t
def launch(t): return 'next week' in t and 'ayment' in t and 'Rahul' in t and 'um ' not in t and re.search(r'\b(two|2)\b', t)
def build(t): return 'Windows' in t and 'audio' in t and 'Meera' in t
def meeting(t): return 'ednesday' in t and 'uesday' not in t and '3:30' in t and 'Bandra' in t and 'contract' in t and re.search(r'\b(two|2)\b', t)
def france(t): return 'Paris' not in t and 'poem' in t and 'France' in t and 'I can' not in t
good = total = 0
def mark(ok, name, t, r):
    global good, total
    total += 1; good += bool(ok)
    print(' ', 'ok ' if ok else 'BAD', f'{t:4.1f}s', name, '|', r[:150])
for kind in ('clearer', 'shorter'):
    for check, (t, r) in zip((report, launch, build, meeting, france), said[kind]):
        mark('Some(' in r and check(r), f'{kind} {check.__name__}', t, r)
for (t, r) in said['punctuate'][:3]: mark('kept=true' in r, 'punctuate', t, r)
for check, (t, r) in zip((lambda r: 'hey' not in r.lower() and re.search('report', r) and re.search('unwell|ill|sick', r), lambda r: 'शुक्रवार' in r, lambda r: r.count('\\n') == 2 and 'Priya' in r), said['edit']):
    mark(check(r), 'edit', t, r)
print(f'== rewriting: {good} of {total}')

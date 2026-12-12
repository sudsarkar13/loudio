"""The scoreboard's code, automation, reasoning and memory tests.

Usage: python3 skills.py PORT [code,tools,think,memory]
PORT is a running llama-server; see docs/TRAINING_GUIDE.md for how to start it.
The code a model writes is run without network or files, so `bwrap` is needed.
"""
import json, re, subprocess, sys, tempfile, time, urllib.request as u

PORT = sys.argv[1]
PARTS = (sys.argv[2] if len(sys.argv) > 2 else 'code,tools,think,memory').split(',')
SPEED = []


def ask(messages, limit=700, **more):
    # As Loudio asks: a model that thinks first would spend the answer on it.
    body = {'messages': messages, 'max_tokens': limit, 'temperature': 0, 'chat_template_kwargs': {'enable_thinking': False}, **more}
    started = time.time()
    request = u.Request(f'http://127.0.0.1:{PORT}/v1/chat/completions', json.dumps(body).encode(), {'Content-Type': 'application/json'})
    try:
        reply = json.load(u.urlopen(request, timeout=400))
    except Exception as error:
        detail = error.read().decode()[:200] if hasattr(error, 'read') else ''
        return {'content': f'ERR {error} {detail}'}, time.time() - started
    t = reply.get('timings', {})
    if t:
        SPEED.append((t.get('prompt_n', 0), t.get('prompt_ms', 1), t.get('predicted_n', 0), t.get('predicted_ms', 1)))
    return reply['choices'][0]['message'], time.time() - started


def say(text, **more):
    message, took = ask([{'role': 'user', 'content': text}], **more)
    return message.get('content') or '', took


def line(good, took, name, note=''):
    print(' ', 'ok ' if good else 'BAD', f'{took:5.1f}s', name, '|', note.replace('\n', ' ')[:170], flush=True)
    return bool(good)


CODE = [
    ('second_largest', 'Write a Python function second_largest(nums) that returns the second largest distinct number in a list, or None if there is none.',
     'assert second_largest([3,1,3,2])==2; assert second_largest([5,5]) is None; assert second_largest([])is None; assert second_largest([-1,-2])==-2'),
    ('parse_duration', 'Write a Python function parse_duration(s) that turns strings like "1h30m", "45s" or "2h5s" into a number of seconds.',
     'assert parse_duration("1h30m")==5400; assert parse_duration("45s")==45; assert parse_duration("2h5s")==7205'),
    ('merge', 'Write a Python function merge(intervals) that merges overlapping [start, end] intervals and returns them sorted.',
     'assert [list(x) for x in merge([[1,3],[2,6],[8,10],[10,12]])]==[[1,6],[8,12]]; assert list(merge([]))==[]'),
    ('lru', 'Write a Python class named LRU. Its constructor takes a capacity. It has get(key), which returns -1 if missing, and put(key, value), evicting the least recently used key.',
     'c=LRU(2); c.put(1,1); c.put(2,2); assert c.get(1)==1; c.put(3,3); assert c.get(2)==-1; assert c.get(3)==3; c.put(1,9); assert c.get(1)==9'),
    ('fix_bug', 'This Python function should return True when the brackets in s are balanced, but it has a bug. Give the corrected function.\n\ndef balanced(s):\n    n = 0\n    for c in s:\n        if c in "([{": n += 1\n        if c in ")]}": n -= 1\n    return n == 0',
     'assert balanced("([]{})"); assert not balanced("(]"); assert not balanced(")("); assert balanced("a(b)c")'),
    ('csv_total', 'Write a Python function total_by_city(text) that takes CSV text with the header city,amount and returns a dict of each city to the sum of its amounts as floats.',
     'assert total_by_city("city,amount\\nPune,10\\nDelhi,5.5\\nPune,2\\n")=={"Pune":12.0,"Delhi":5.5}'),
]


def code():
    good = 0
    for name, prompt, test in CODE:
        text, took = say(prompt + ' Reply with only the code.', limit=700)
        found = re.search(r'```(?:python)?\n(.*?)```', text, re.S)
        program = (found.group(1) if found else text) + '\n' + test.replace('; ', '\n')
        with tempfile.TemporaryDirectory() as empty:
            run = subprocess.run(['bwrap', '--ro-bind', '/usr', '/usr', '--symlink', 'usr/lib', '/lib', '--symlink', 'usr/lib64', '/lib64', '--symlink', 'usr/bin', '/bin',
                                  '--proc', '/proc', '--dev', '/dev', '--unshare-all', '--chdir', '/', 'timeout', '5', 'python3', '-I', '-c', program],
                                 capture_output=True, text=True, cwd=empty)
        good += line(run.returncode == 0, took, name, (run.stderr.strip().splitlines() or [''])[-1])
    print(f'== code: {good} of {len(CODE)}')


TOOLS = [{'type': 'function', 'function': {'name': n, 'description': d, 'parameters': {'type': 'object', 'properties': {k: {'type': t} for k, t in p.items()}, 'required': list(p)}}} for n, d, p in [
    ('send_message', 'Send a WhatsApp message to a contact', {'contact': 'string', 'text': 'string'}),
    ('create_event', 'Add an event to the calendar', {'title': 'string', 'date': 'string', 'time': 'string'}),
    ('run_command', 'Run a shell command', {'command': 'string'}),
    ('search_files', 'Find files whose name contains some text', {'name': 'string'})]]


def tools():
    cases = [('Tell Priya on WhatsApp that I will be 10 minutes late.', 'send_message', 'riya'), ('Put a dentist appointment in my calendar on 2026-12-18 at 4 pm.', 'create_event', '2026-12-18'),
             ('Find the files called invoice.', 'search_files', 'invoice'), ('What is the capital of Japan?', None, 'Tokyo')]
    good = 0
    for prompt, wanted, inside in cases:
        message, took = ask([{'role': 'user', 'content': prompt}], tools=TOOLS)
        calls = message.get('tool_calls') or []
        said = json.dumps(calls[0]['function']) if calls else (message.get('content') or '')
        good += line((calls[0]['function']['name'] if calls else None) == wanted and inside in said, took, prompt[:34], said)
    # A chain: find, then act on what was found.
    talk = [{'role': 'user', 'content': 'Find the file called budget, then send Rahul its full path on WhatsApp.'}]
    first, a = ask(talk, tools=TOOLS)
    calls = first.get('tool_calls') or []
    if calls:
        talk += [{'role': 'assistant', 'content': first.get('content') or '', 'tool_calls': calls}, {'role': 'tool', 'tool_call_id': calls[0].get('id', '1'), 'content': '["/home/me/docs/budget-2026.xlsx"]'}]
        second, b = ask(talk, tools=TOOLS)
        said = json.dumps(second.get('tool_calls') or second.get('content'))
        good += line('send_message' in said and 'budget-2026.xlsx' in said, a + b, 'two steps', said)
    else:
        good += line(False, a, 'two steps', first.get('content') or '')
    print(f'== automation: {good} of 5')


def think():
    cases = [('A shirt costs Rs 800 after a 20% discount. What was the price before?', r'1,?000'), ('Ravi is older than Meera. Meera is older than Anil. Who is the youngest? Reply with only the name.', r'^\W*Anil\W*$'),
             ('A train leaves at 9:40 and arrives at 13:15. How long is the journey?', r'3\s*(h|hours?)\D{0,12}35|215'), ('If all 12 people in a room shake hands with each other once, how many handshakes are there?', '66'),
             ('I have 3 boxes with 4 red and 5 blue balls in each. I remove 2 blue balls from every box. How many balls are left in total?', '21')]
    good = 0
    for prompt, wanted in cases:
        text, took = say(prompt, limit=500)
        good += line(re.search(wanted, text), took, prompt[:34], text[-160:])
    print(f'== reasoning: {good} of {len(cases)}')


def memory():
    talk, good = [{'role': 'system', 'content': 'You are a helpful assistant.'}], 0
    for said in ['My name is Sameer and I run a bakery in Pune called Golden Crust.', 'My supplier Farida delivers flour every Tuesday.', 'Suggest one name for a new walnut cake.', 'Actually Farida has changed the delivery to Thursday.']:
        talk.append({'role': 'user', 'content': said})
        reply, _ = ask(talk, 200)
        talk.append({'role': 'assistant', 'content': reply.get('content') or ''})
    for prompt, wanted in [('What is my bakery called and which city is it in?', 'Golden Crust.*Pune|Pune.*Golden Crust'), ('On which day does the flour come now?', 'Thursday')]:
        reply, took = ask(talk + [{'role': 'user', 'content': prompt}], 100)
        good += line(re.search(wanted, reply.get('content') or '', re.S), took, prompt[:34], reply.get('content') or '')
    filler = ' '.join(f'Note {i}: the {a} in room {i * 7 % 90} was checked and found to be working as expected by the morning team.' for i, a in enumerate(['printer', 'heater', 'window', 'lamp', 'door'] * 60))
    middle = len(filler) // 2
    document = filler[:middle] + ' The spare key for the server room is kept with Mrs Fernandes on the third floor. ' + filler[middle:]
    text, took = say(document + '\n\nWho keeps the spare key for the server room, and where?', limit=100)
    good += line('Fernandes' in text and 'third' in text.lower(), took, f'long text, {SPEED[-1][0]} tokens', text)
    print(f'== memory: {good} of 3')


for part in PARTS:
    print(f'[{part}]', flush=True)
    globals()[part]()
if SPEED:
    print('== speed: reads %.0f tokens/s, writes %.1f tokens/s' % (1000 * sum(x[0] for x in SPEED) / sum(x[1] for x in SPEED), 1000 * sum(x[2] for x in SPEED) / sum(x[3] for x in SPEED)))

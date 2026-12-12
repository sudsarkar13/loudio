"""Turns Loudio's exported examples into chats to train a rewriting model on.

Usage: python3 scripts/training/to_chat.py loudio-examples.jsonl OUT_FOLDER
Writes train.jsonl, and held-out.jsonl to check the trained model with.
"""
import hashlib, json, pathlib, re, sys

# Their licences limit training on what they wrote: Qwen2.5 3B's is for research
# only, and Llama's asks for "Llama" in the new model's name.
NOT_FROM = {'qwen2.5-3b', 'llama3.2-3b'}


def instructions(tone):
    """What Loudio itself tells the model, so training matches real use."""
    source = (pathlib.Path(__file__).parents[2] / 'src-tauri/src/rewrite.rs').read_text()
    found = re.search(r'Self::%s => \{\s*"((?:[^"\\]|\\.)*)"' % tone.capitalize(), source, re.S)
    return re.sub(r'\\\n\s*', '', found.group(1)).replace('\\"', '"')


out = pathlib.Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
system = {tone: instructions(tone) for tone in ('clearer', 'shorter')}
kept, skipped, seen = {'train': [], 'held-out': []}, 0, set()
for line in open(sys.argv[1], encoding='utf-8'):
    row = json.loads(line)
    key = (row['said'], row['tone'])
    if row['tone'] not in system or row['model'] in NOT_FROM or key in seen:
        skipped += 1
        continue
    seen.add(key)
    chat = {'messages': [
        {'role': 'system', 'content': system[row['tone']]},
        {'role': 'user', 'content': f"<text>{row['said']}</text>"},
        {'role': 'assistant', 'content': row['written']},
    ]}
    # By what was said, so the same words never land on both sides.
    tenth = int(hashlib.sha256(row['said'].encode()).hexdigest(), 16) % 10 == 0
    kept['held-out' if tenth else 'train'].append(chat)
for name, chats in kept.items():
    (out / f'{name}.jsonl').write_text(''.join(json.dumps(chat, ensure_ascii=False) + '\n' for chat in chats), encoding='utf-8')
print(f"train {len(kept['train'])}, held out {len(kept['held-out'])}, skipped {skipped}")

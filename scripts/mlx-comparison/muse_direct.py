"""Derive a direct-answer template from the Muse 1.5 GGUF, leaving weights intact."""
import hashlib
import sys
from pathlib import Path

def direct_template(path):
    # For this revision, tokenizer.chat_template is in the first 13 MiB.
    with path.open('rb') as f:
        header = f.read(16 * 1024**2)
    key = b'tokenizer.chat_template'
    marker = len(key).to_bytes(8, 'little') + key + (8).to_bytes(4, 'little')
    if not header.startswith(b'GGUF') or header.count(marker) != 1:
        raise ValueError("Expected a Muse GGUF with one embedded chat template")
    i = header.index(marker) + len(marker)
    size = int.from_bytes(header[i:i+8], 'little')
    if not 0 < size <= len(header)-i-8:
        raise ValueError("Invalid template length")
    template = header[i+8:i+8+size].decode()
    prefix = "'<|start|>assistant'"
    if template.count(prefix) != 1 or "to=self<|message|>" not in template:
        raise ValueError("Unrecognized Muse generation prompt")
    return template.replace(prefix, "'<|start|>assistant to=user<|message|>'")

if __name__ == "__main__":
    data = direct_template(Path(sys.argv[1])).encode()
    with Path(sys.argv[2]).open("xb") as output:
        output.write(data)
    print(hashlib.sha256(data).hexdigest())

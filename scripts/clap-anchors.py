"""Regenerate the offline CLAP reference vectors with the matching text encoder.

Input: tokenizer.json and onnx/text_model_quantized.onnx (as text.onnx) from
Xenova/clap-htsat-unfused @ c28f2883575e590e04d3146ff0713c2448d691ba.
Requires tokenizers, numpy, onnxruntime. No music or user data is used.
"""
import hashlib
import json
from pathlib import Path
import sys

import numpy as np
import onnxruntime as ort
from tokenizers import Tokenizer

root = Path(sys.argv[1])
model = root / 'text.onnx'
with model.open('rb') as stream:
    if hashlib.file_digest(stream, 'sha256').hexdigest() != '1a3df8b197e249816e08415fd040434c44762b2eea7eb7bf8a48a0f0bf3c14e5':
        raise ValueError('Incorrect text encoder')
raw = (root / 'tokenizer.json').read_bytes()
if hashlib.sha1(f'blob {len(raw)}\0'.encode() + raw).hexdigest() != '15cffb1a334cf27ccef68b0b6e2bc6f74f1be219':
    raise ValueError('Incorrect tokenizer')
encoder = ort.InferenceSession(str(model), providers=['CPUExecutionProvider'])
tokenizer = Tokenizer.from_file(str(root / 'tokenizer.json'))


def embed(description):
    ids = tokenizer.encode('This is a recording of ' + description + '.').ids
    vector = encoder.run(['text_embeds'], {'input_ids': np.array([ids], dtype=np.int64)})[0][0]
    assert vector.shape == (512,) and np.isfinite(vector).all() and np.linalg.norm(vector) > 0
    return [round(float(x), 7) for x in vector / np.linalg.norm(vector)]


axes = dict(valence_pos='happy uplifting music', valence_neg='sad melancholic music',
            energy_high='intense fast high energy music', energy_low='calm slow relaxing music',
            instrumental='instrumental music without vocals', vocal='music with a singer singing lyrics')
tags = {'eufórico': 'euphoric dance', 'tenso': 'tense dramatic', 'chill': 'chill ambient',
        'acoustic': 'acoustic guitar', 'electronic': 'electronic synthesizer', 'piano': 'solo piano',
        'rock': 'rock guitar and drums', 'jazz': 'jazz', 'orchestral': 'orchestral classical'}
result = {name: embed(text) for name, text in axes.items()}
result['tags'] = {name: embed(text + ' music') for name, text in tags.items()}
Path(sys.argv[2]).write_text(json.dumps(result, separators=(',', ':'), allow_nan=False) + '\n', encoding='utf8')

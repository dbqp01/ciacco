"""Reference implementation of the Kim_Vocal_2 MDX pipeline, checked against
audio-separator's own output for the same track. Uses the first seconds only."""

import sys

import numpy as np
import onnxruntime as ort
import soundfile as sf
import torch

MODEL = sys.argv[1]
MIX = sys.argv[2]
STEM = sys.argv[3]

N_FFT = 7680
HOP = 1024
DIM_F = 3072
DIM_T = 256
TRIM = N_FFT // 2
GEN = HOP * (DIM_T - 1) - 2 * TRIM
OVERLAP = 0.25

wave, rate = sf.read(MIX, dtype="float32", always_2d=True)
assert rate == 44100
wave = wave.T
peak = float(np.abs(wave).max())
if peak > 0.9:
    wave *= 0.9 / peak
wave = wave[:, : 44100 * 20]

session = ort.InferenceSession(MODEL, providers=["CPUExecutionProvider"])
hann = torch.hann_window(N_FFT, periodic=True)

step = int((1 - OVERLAP) * (TRIM * 2 + GEN))
pad = GEN + TRIM - (wave.shape[-1] % GEN)
mixture = np.concatenate(
    (np.zeros((2, TRIM), np.float32), wave, np.zeros((2, pad), np.float32)), 1
)
result = np.zeros((2, mixture.shape[-1]), np.float32)
divider = np.zeros((2, mixture.shape[-1]), np.float32)

for start in range(0, mixture.shape[-1], step):
    end = min(start + TRIM * 2 + GEN, mixture.shape[-1])
    chunk = mixture[:, start:end]
    actual = chunk.shape[-1]
    window = np.hanning(actual).astype(np.float32)
    if actual < TRIM * 2 + GEN:
        chunk = np.concatenate(
            (chunk, np.zeros((2, TRIM * 2 + GEN - actual), np.float32)), 1
        )
    x = torch.from_numpy(chunk)
    spec = torch.stft(
        x, N_FFT, HOP, window=hann, center=True, return_complex=False
    )
    planes = spec[:, :DIM_F, :, :].permute(0, 3, 1, 2).reshape(1, 4, DIM_F, -1)
    planes[:, :, :3, :] = 0
    out = session.run(None, {"input": planes.numpy()})[0]
    out = torch.from_numpy(out).reshape(2, 2, DIM_F, -1)
    spec_out = torch.complex(out[:, 0], out[:, 1])
    padded = torch.zeros(2, N_FFT // 2 + 1, spec_out.shape[-1], dtype=torch.complex64)
    padded[:, :DIM_F] = spec_out
    vocals = torch.istft(padded, N_FFT, HOP, window=hann, center=True).numpy()
    result[:, start:end] += vocals[:, :actual] * window
    divider[:, start:end] += window

vocals = result / np.maximum(divider, 1e-8)
vocals = vocals[:, TRIM:-TRIM][:, : wave.shape[-1]] * peak
stem_peak = float(np.abs(vocals).max())
if stem_peak > 0.9:
    vocals *= 0.9 / stem_peak

ref, _ = sf.read(STEM, dtype="float32", always_2d=True)
ref = ref.T[:, : wave.shape[-1]]
n = 44100 * 4
print("peak out", float(np.abs(vocals).max()), "peak ref", float(np.abs(ref).max()))
error = vocals[:, :n] - ref[:, :n]
print("rms ref", float(np.sqrt((ref[:, :n] ** 2).mean())))
print("rms err", float(np.sqrt((error**2).mean())))
for shift in range(-16, 17):
    if shift >= 0:
        a = vocals[:, shift : shift + n]
        b = ref[:, :n]
    else:
        a = vocals[:, :n]
        b = ref[:, -shift : -shift + n]
    corr = float(
        (a * b).sum() / (np.sqrt((a**2).sum()) * np.sqrt((b**2).sum()))
    )
    if abs(shift) <= 4 or corr > 0.99:
        print("shift", shift, "corr", corr)

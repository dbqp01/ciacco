#!/bin/bash
set -euo pipefail

LIBS=$(python3 - <<'PY'
import os
parts = []
for mod, sub in (
    ("nvidia.cublas", "cublas/lib"),
    ("nvidia.cudnn", "cudnn/lib"),
    ("nvidia.cuda_runtime", "cuda_runtime/lib"),
):
    try:
        m = __import__(mod, fromlist=["x"])
        parts.append(os.path.dirname(m.__path__[0]) + "/" + sub)
    except Exception:
        pass
print(":".join(parts))
PY
)

export LD_LIBRARY_PATH="$LIBS${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
python3 /content/make_lrc.py

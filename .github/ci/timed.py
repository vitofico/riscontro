"""Bound smoke processes including their browser descendants."""
import os
import signal
import subprocess
import sys
import time

start = time.monotonic()
proc = subprocess.Popen(sys.argv[1:], start_new_session=True)
try:
    sys.exit(proc.wait(timeout=int(os.environ.get("SMOKE_TIMEOUT", "180"))))
except subprocess.TimeoutExpired:
    print("Timed out", sys.argv[2], file=sys.stderr)
    os.killpg(proc.pid, signal.SIGTERM)
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        os.killpg(proc.pid, signal.SIGKILL)
        proc.wait()
    sys.exit(124)
finally:
    print(sys.argv[2], "elapsed seconds", round(time.monotonic()-start, 2))

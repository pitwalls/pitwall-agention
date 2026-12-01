#!/usr/bin/env python3
"""Run Cargo with portable paths; runtime test child builds inherit the same flags."""
import subprocess
import sys
from build_env import ROOT, environment

if __name__ == '__main__':
    env, _ = environment()
    raise SystemExit(subprocess.call(['cargo', *sys.argv[1:]], cwd=ROOT, env=env))

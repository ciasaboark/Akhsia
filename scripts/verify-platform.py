#!/usr/bin/env python3
"""Build and run platform-boundary regression checks on a configured native host.

Run with Python 3 after configuring native dependencies and PATH. Linux hosts
without a desktop can use xvfb-run -a python3 scripts/verify-platform.py.
The same entry point can run on a native Windows or macOS CI runner.
"""

import json
import os
from pathlib import Path
import subprocess
import sys


def main():
    """Compile once and reuse Cargo's reported test executables for focused checks."""
    root = Path(__file__).resolve().parent.parent
    os.chdir(root)
    command = ["cargo", "test", "--no-run", "--message-format=json",
               "--bin", "akhsia", "--bin", "package_windows_portable"]
    process = subprocess.Popen(command, stdout=subprocess.PIPE, text=True)
    artifacts = {}
    for line in process.stdout:
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message.get("executable"):
            artifacts[message["target"]["name"]] = message["executable"]
        elif message.get("reason") == "compiler-message":
            rendered = message["message"].get("rendered")
            if rendered:
                print(rendered, file=sys.stderr, end="")
    if process.wait():
        raise RuntimeError("Native test compilation failed")
    environment = dict(os.environ, GSETTINGS_BACKEND="memory", PYTHONDONTWRITEBYTECODE="1")
    for selector in ["platform::tests", "fonts::tests", "i18n::tests",
                     "windows_path_tests",
                     "query_execution::odbc_text::tests::wide_results_preserve_unicode_and_reject_malformed_text"]:
        subprocess.run([artifacts["akhsia"], selector, "--test-threads=1"],
                       env=environment, check=True)
    # The report file container and the thumbnail code are in the shared core crate, which the thumbnailers use too.
    subprocess.run(["cargo", "test", "-p", "akhsia-core", "--", "--test-threads=1"],
                   env=environment, check=True)
    subprocess.run([artifacts["package_windows_portable"], "--test-threads=1"],
                   env=environment, check=True)
    subprocess.run([sys.executable, "-m", "unittest", "discover", "-s", "scripts",
                    "-p", "test_macos_runtime.py"], env=environment, check=True)


if __name__ == "__main__":
    main()

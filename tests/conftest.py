import subprocess

import pytest


@pytest.fixture
def plz(tmp_path):
    def run(*args, data=None, status=0):
        result = subprocess.run(
            ["plz", *args], cwd=tmp_path, input=data, capture_output=True, check=False
        )
        assert result.returncode == status, (result.stdout, result.stderr)
        if status == 2:
            assert result.stderr and not result.stdout
            return result.stderr.decode("utf-8", errors="replace")
        return result.stdout

    return run

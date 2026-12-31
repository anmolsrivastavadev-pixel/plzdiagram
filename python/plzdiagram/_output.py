"""Write a drawing without damaging the input or an existing file."""

import os
import stat
from pathlib import Path


def write_output(output, source, data):
    from tempfile import TemporaryDirectory

    try:
        dest = output.lstat()
    except FileNotFoundError:
        dest = None
    if dest is not None:
        from .workspace import DATABASE

        if (
            not stat.S_ISREG(dest.st_mode)
            or not dest.st_mode & 0o222
            or not os.access(output, os.W_OK)
        ):
            raise ValueError(f"{output}: choose a writable regular file for output")
        if source is not None and os.path.samestat(dest, os.stat(source)):
            raise ValueError(
                f"{output}: choose an output path different from the input"
            )
        if DATABASE.exists() and output.samefile(DATABASE):
            raise ValueError(f"choose an output path different from {DATABASE}")

    # A private directory lets the OS apply the normal file creation mask.
    with TemporaryDirectory(dir=output.parent) as directory:
        temp = Path(directory) / "drawing"
        temp.write_bytes(data)
        if dest is not None and os.name == "posix":
            temp.chmod(dest.st_mode & 0o777)
        temp.replace(output)

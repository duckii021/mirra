"""Compile runtime QSB assets with the pinned Qt Shader Baker, not at app startup."""
from pathlib import Path
import subprocess


def build() -> None:
    import PySide6
    root = Path(__file__).resolve().parents[1]
    qsb = Path(PySide6.__file__).parent / 'qsb.exe'
    if not qsb.is_file():
        raise RuntimeError('Install requirements-dev.txt: Qt Shader Baker is missing')
    folder = root / 'mirra/modes/fog_mirror/shaders'
    for source in sorted(folder.iterdir()):
        if source.suffix not in ('.vert', '.frag'): continue
        destination = source.with_suffix(source.suffix + '.qsb')
        subprocess.run([str(qsb), '--hlsl', '50', '-o', str(destination), str(source)],
                       check=True, capture_output=True, timeout=30)
        print('Compiled', destination.name)


if __name__ == '__main__':
    build()

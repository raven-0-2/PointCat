"""Archive only the files needed to build PointCat on a Mac. No target or user data."""
from pathlib import Path
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
import json
import stat

root = Path(__file__).resolve().parent.parent
version = json.loads((root/'src-tauri/tauri.conf.json').read_text(encoding='utf8'))['version']
folder = f'PointCat-{version}-macOS'
dest = root/'dist'/f'{folder}-source.zip'
dest.parent.mkdir(exist_ok=True)
files = ['USER_GUIDE.md', 'build-macos.command', 'src-tauri/Cargo.lock', 'src-tauri/build.rs',
         'src-tauri/Cargo.toml', 'src-tauri/tauri.conf.json']
for directory in ['ui','screenshots','src-tauri/icons','src-tauri/src']:
    files += sorted(p.relative_to(root).as_posix() for p in (root/directory).rglob('*')
                    if p.is_file() and p.suffix in {'.png','.ico','.icns','.js','.html','.css','.rs'})
with ZipFile(dest, 'w') as out:
    for key in files:
        entry = ZipInfo(f'{folder}/{key}')
        entry.create_system = 3
        mode = 0o755 if key.endswith('.command') else 0o644
        entry.external_attr = (stat.S_IFREG | mode) << 16
        raw = (root/key).read_bytes()
        if key.endswith('.command'):
            raw = raw.replace(b'\r\n', b'\n')
        out.writestr(entry, raw, compress_type=ZIP_DEFLATED)
with ZipFile(dest) as result:
    assert result.testzip() is None
    assert result.getinfo(f'{folder}/build-macos.command').external_attr >> 16 & stat.S_IXUSR
    assert f'{folder}/src-tauri/src/desktop/macos.rs' in result.namelist()
    assert all('/target/' not in key for key in result.namelist())
    print(dest, len(result.namelist()), 'verified entries')

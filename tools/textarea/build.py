"""Build the styled composer without editing Cargo's sources or the project's lock.

Run python3 tools/textarea/build.py check --features offscreen, or replace
check with test or build. For a bundle, prepare prints a reusable Cargo override file. Fetch the locked dependencies first. The patches add styles
to gpui-base 0.8.1 (Apache-2.0) and fix block boundaries in markdown 1.0.0 (MIT).
"""
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
PROJECT = HERE.parent.parent
PATCHES = (
    ('gpui-base', '0.8.1', 'd862bc8f2e27710039013d075ac4995892e9687ff207fa530f880cbcd513936f'),
    ('markdown', '1.0.0', 'a5cab8f2cadc416a82d2e783a1946388b31654d391d1c7d92cc1f03e295b1deb'),
)

# Digests of the files in the exact archives above, for an offline Cargo directory source.
# Ignore only the metadata that Cargo generates after extraction.
UNPACKED = {
    'gpui-base-0.8.1': '388aebac500567b782fcd358dd4db3de6b3bee007189c80d51c2f30436ed0bb8',
    'markdown-1.0.0': 'd1fdd8cde27d601f3387521a3169fe43247233d4938c2fbe2b0e223e6bc1b149',
}


def cached_crate(cargo_home, name, version, checksum):
    expected = {f'name = "{name}"', f'version = "{version}"', f'checksum = "{checksum}"'}
    packages = (PROJECT / 'Cargo.lock').read_text(encoding='utf-8').split('[[package]]')
    if not any(expected.issubset(package.splitlines()) for package in packages):
        raise SystemExit(f'Review the textarea patch against the new {name} before building.')
    paths = list((cargo_home / 'registry' / 'cache').glob(f'*/{name}-{version}.crate'))
    if not paths:
        raise FileNotFoundError(f'No verified {name}-{version} archive. Run cargo fetch --locked first.')
    for path in paths:
        archive = path.read_bytes()
        if hashlib.sha256(archive).hexdigest() == checksum:
            return archive
    raise SystemExit(f'No verified {name}-{version} archive. Run cargo fetch --locked first.')


def unpack(directory, crate, archive):
    # A fresh extraction has no symlinks or hard links back to a shared Cargo cache.
    with tarfile.open(fileobj=io.BytesIO(archive), mode='r:gz') as package:
        for member in package:
            path = Path(member.name)
            if path.parts[:1] != (crate,) or '..' in path.parts or not member.isfile():
                raise SystemExit('Unexpected path or link in the crate archive.')
            output = directory / path
            output.parent.mkdir(parents=True, exist_ok=True)
            with package.extractfile(member) as source, output.open('xb') as dest:
                shutil.copyfileobj(source, dest)


def prepare(directory, cargo_home, name, version, checksum, directories=None):
    crate = f'{name}-{version}'
    source_dir = directory / crate
    try:
        archive = cached_crate(cargo_home, name, version, checksum)
    except FileNotFoundError:
        if not directories or crate not in directories:
            raise
        # Directory sources have no .crate archive. Check the copy before applying
        # anything, including when Cargo's own checksum manifest is present.
        source = directories[crate]
        for path in source.rglob('*'):
            rel = path.relative_to(source)
            if path.is_symlink() or getattr(path, 'is_junction', lambda: False)():
                raise SystemExit('A link was found in the draft dependency.')
            if rel.as_posix() in ('.cargo-checksum.json', '.cargo-ok') or path.is_dir():
                continue
            if not path.is_file():
                raise SystemExit('Unexpected file in a draft source directory.')
            output = source_dir / rel
            output.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, output)
    else:
        unpack(directory, crate, archive)
    if digest(source_dir).hex() != UNPACKED[crate]:
        raise SystemExit(f'Unverified contents of {crate}. Use the locked sources.')

    # Keep git apply outside any parent checkout, even with TMPDIR under that checkout.
    subprocess.run(['git', 'apply', '--no-index', str(HERE / f'{crate}.diff')], cwd=source_dir, check=True,
                   env={**os.environ, 'GIT_CEILING_DIRECTORIES': str(directory)})
    return source_dir


def digest(folder):
    """Check all of a reused override, including unexpected files or links."""
    result = hashlib.sha256()
    for path in sorted(folder.rglob('*'), key=lambda p: p.relative_to(folder).as_posix()):
        if path.is_symlink() or not (path.is_dir() or path.is_file()):
            raise SystemExit('Unexpected path in a draft source override.')
        if path.is_file():
            result.update(path.relative_to(folder).as_posix().encode() + b'\0')
            result.update(hashlib.sha256(path.read_bytes()).digest())
    return result.digest()


def for_bundle(cargo_home):
    # Reuse the exact same paths for the release's compile and bundle steps.
    # A release remaps its Cargo home to /cargo. Keep these out of the registry.
    base = cargo_home if os.environ.get('CURSIO_RELEASE_REPO') else Path(os.environ.get('CARGO_TARGET_DIR', 'target'))
    root = base.resolve() / 'cursio-textarea'
    if root.is_symlink():
        raise SystemExit('The draft build directory must not be a symbolic link.')
    root.mkdir(exist_ok=True, parents=True)
    directories = {}
    try:
        for patch in PATCHES:
            cached_crate(cargo_home, *patch)
    except FileNotFoundError:
        # A first build has no local archives. Respect Cargo's usual offline and source rules.
        data = subprocess.check_output(['cargo', 'metadata', '--locked', '--format-version', '1'], cwd=PROJECT)
        directories = {p['name'] + '-' + p['version']: Path(p['manifest_path']).parent
                       for p in json.loads(data)['packages'] if (p.get('source') or '').startswith('registry+')
                       and p['name'] + '-' + p['version'] in UNPACKED}
    with tempfile.TemporaryDirectory(dir=root) as scratch:
        new = Path(scratch) / 'src'
        sources = [prepare(new, cargo_home, *patch, directories=directories) for patch in PATCHES]
        dest = root / digest(new).hex()[:24]
        paths = [str(dest / source.name) for source in sources]
        (new / 'paths.toml').write_text('paths=' + json.dumps(paths, ensure_ascii=False), encoding='utf-8')
        if not dest.exists():
            try:
                new.rename(dest)
            except OSError:
                if not dest.is_dir():
                    raise
        if dest.is_symlink() or (new.exists() and digest(new) != digest(dest)):
            raise SystemExit('The cached draft source override has changed. Choose a clean build directory.')
        return dest / 'paths.toml'


def main(args):
    if not args or args[0] not in ('build', 'check', 'test', 'prepare'):
        raise SystemExit(__doc__)
    cargo_home = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo'))
    if args[0] == 'prepare':
        if args[1:] not in ([], ['--json']):
            raise SystemExit(__doc__)
        path = str(for_bundle(cargo_home))
        # Windows PowerShell may decode a child process's output in a legacy code page.
        print(json.dumps(path) if args[1:] else path)
        return 0
    if '--offline' in args or '--frozen' in args:
        os.environ['CARGO_NET_OFFLINE'] = 'true'
    config = for_bundle(cargo_home)
    return subprocess.call(['cargo', args[0], '--locked', '--release', '--features', 'kit-styles',
                            '--config', str(config), *args[1:]], cwd=PROJECT)


if __name__ == '__main__':
    try:
        sys.exit(main(sys.argv[1:]))
    except FileNotFoundError as e:
        raise SystemExit(str(e))

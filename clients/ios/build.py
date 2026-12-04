"""Build the isolated Agbrio UIKit container on Windows; no uploads or credentials.

Reuses an owner-installed LLVM clang/ld64.lld and iPhoneOS SDK. The output is
ad-hoc signed for package integrity, NOT provisioned for a physical iPhone.
The owner must re-sign/install it with AltStore or an equivalent tool.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import plistlib
import struct
import subprocess
import shutil
import sys
import zipfile

SOURCE = Path(__file__).resolve().parent
ROOT = SOURCE.parents[1]
VERSION = '0.2.13'
BUILD = '16'


def verify_code_pages(data, start, length):
    magic, total, count = struct.unpack_from('>III', data, start)
    if magic != 0xFADE0CC0 or total > length or 12 + count * 8 > total:
        raise ValueError('Invalid embedded signature container')
    for i in range(count):
        slot, relative = struct.unpack_from('>II', data, start + 12 + i * 8)
        if slot != 0:
            continue
        at = start + relative
        magic, cd_length, _version, flags, hashes, _ident, _special, pages, limit, size, kind, _platform, power = struct.unpack_from('>9I4B', data, at)
        if (magic != 0xFADE0C02 or kind != 2 or size != 32 or power > 16 or
                not flags & 2 or limit != start or relative + cd_length > total or
                hashes + pages * size > cd_length):
            raise ValueError('Unsupported or invalid ad-hoc CodeDirectory')
        page_size = 1 << power
        if pages != (limit + page_size - 1) // page_size:
            raise ValueError('CodeDirectory does not cover executable bytes')
        for page in range(pages):
            expected = data[at + hashes + page * size:at + hashes + (page + 1) * size]
            actual = hashlib.sha256(data[page * page_size:min((page + 1) * page_size, limit)]).digest()
            if actual != expected:
                raise ValueError('Executable code-page digest mismatch')
        return pages
    raise ValueError('Missing CodeDirectory')


def inspect_macho(data):
    if len(data) < 32 or struct.unpack_from('<II', data) != (0xFEEDFACF, 0x0100000C):
        raise ValueError('Expected a 64-bit ARM Mach-O executable')
    _, _, _, kind, count, size, _, _ = struct.unpack_from('<8I', data)
    if kind != 2 or 32 + size > len(data):
        raise ValueError('Not a complete Mach-O executable')
    offset, platform, signature, dependencies, verified_pages = 32, None, False, [], 0
    for _ in range(count):
        command, length = struct.unpack_from('<II', data, offset)
        if length < 8 or offset + length > 32 + size:
            raise ValueError('Invalid Mach-O load command')
        if command == 0x32:  # LC_BUILD_VERSION
            platform, minimum, sdk, _tools = struct.unpack_from('<4I', data, offset + 8)
        if command == 0x1D:  # LC_CODE_SIGNATURE (linker ad-hoc only)
            start, length_ = struct.unpack_from('<II', data, offset + 8)
            signature = length_ > 0 and start + length_ <= len(data)
            if signature:
                verified_pages = verify_code_pages(data, start, length_)
        if command in (0xC, 0x80000018, 0x8000001F):
            name = struct.unpack_from('<I', data, offset + 8)[0]
            dependencies.append(data[offset + name:offset + length].split(b'\0')[0].decode())
        offset += length
    if platform != 2 or not signature:
        raise ValueError('Expected an iPhoneOS target and linker ad-hoc signature')
    if any(not p.startswith(('/System/Library/', '/usr/lib/')) for p in dependencies):
        raise ValueError('Unexpected non-system runtime dependency')
    version = lambda n: f'{n >> 16}.{(n >> 8) & 255}.{n & 255}'
    return {'architecture': 'arm64', 'platform': 'iPhoneOS',
            'minimumOS': version(minimum), 'sdk': version(sdk),
            'linkerAdHocSignaturePresent': signature, 'verifiedCodePages': verified_pages,
            'dependencies': dependencies}


def verify_package(path):
    with zipfile.ZipFile(path) as archive:
        expected = {'Payload/Agbrio.app/Agbrio', 'Payload/Agbrio.app/Info.plist',
                    'Payload/Agbrio.app/AppIcon.png', 'Payload/Agbrio.app/BoardHost.js',
                    'Payload/Agbrio.app/PublishedFrame.js', 'Payload/Agbrio.app/MobileInputs.css',
                    'Payload/Agbrio.app/LegacyFrame.js', 'Payload/Agbrio.app/BoardShell.html',
                    'Payload/Agbrio.app/NativeEnglish.json', 'Payload/Agbrio.app/NativeTraditional.json',
                    'Payload/Agbrio.app/Timeline.js', 'Payload/Agbrio.app/AvatarAtlas.png',
                    'Payload/Agbrio.app/AvatarAtlas.json'}
        if set(archive.namelist()) != expected or archive.testzip() is not None:
            raise ValueError('Unexpected package entry or CRC failure')
        executable = archive.getinfo('Payload/Agbrio.app/Agbrio')
        if (executable.external_attr >> 16) & 0o111 != 0o111:
            raise ValueError('Missing Unix executable bits')
        plist = plistlib.loads(archive.read('Payload/Agbrio.app/Info.plist'))
        if plist.get('NSAppTransportSecurity') or plist.get('UIBackgroundModes'):
            raise ValueError('Unexpected transport exception or background privilege')
        if plist['CFBundleExecutable'] != 'Agbrio' or plist['CFBundlePackageType'] != 'APPL':
            raise ValueError('Invalid app bundle identity')
        proof = inspect_macho(archive.read('Payload/Agbrio.app/Agbrio'))
        proof.update(bundleId=plist['CFBundleIdentifier'], version=plist['CFBundleShortVersionString'],
                     build=plist['CFBundleVersion'])
    proof.update(ipaSha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                 ipaBytes=path.stat().st_size, deviceProvisioned=False,
                 requiresOwnerResigning=True, realDeviceAcceptance=False)
    return proof


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    installed = Path(os.environ.get('LOCALAPPDATA', str(Path.home() / 'AppData/Local'))) / 'NS Port Builder'
    parser.add_argument('--clang', type=Path, default=installed / 'tools/llvm-mingw-20261020/bin/clang.exe')
    parser.add_argument('--sdk', type=Path, default=installed / 'sdks/iPhoneOS27.2.sdk')
    parser.add_argument('--output', type=Path)
    parser.add_argument('--verify', type=Path)
    args = parser.parse_args()
    if args.verify:
        print(json.dumps(verify_package(args.verify), indent=2))
        return
    if not args.output or not args.output.is_absolute():
        parser.error('--output must be an absolute, new directory')
    out = args.output.resolve()
    if os.name == 'nt' and out.drive.casefold() == Path(os.environ.get('SystemRoot', 'C:/Windows')).drive.casefold():
        parser.error('Build output must be off the system drive')
    if out.exists():
        parser.error('Preserve the existing build; choose another output directory')
    clang, sdk = args.clang.resolve(strict=True), args.sdk.resolve(strict=True)
    if not (sdk / 'System/Library/Frameworks/UIKit.framework/Headers/UIKit.h').is_file():
        parser.error('Existing iPhoneOS SDK headers are required')
    if not (clang.parent / 'ld64.lld.exe').is_file():
        parser.error('Existing Windows ld64.lld is required')
    out.mkdir(parents=True)
    app = out / 'Payload/Agbrio.app'
    app.mkdir(parents=True)
    temporary = out / 'compiler-temp'
    temporary.mkdir()
    environment = dict(os.environ, TEMP=str(temporary), TMP=str(temporary))
    # Bundle the existing pure ordering/merge rules, never another web UI.
    timeline = SOURCE / 'presentation.ts'
    esbuild = ROOT / 'node_modules/esbuild/bin/esbuild'
    node = shutil.which('node')
    if not node or not esbuild.is_file():
        parser.error('Existing local Node/esbuild is required; no download is attempted')
    subprocess.run([node, str(esbuild), str(timeline), '--bundle', '--format=iife', '--target=safari17',
                    '--global-name=AGTimeline', '--platform=neutral', '--define:process.env.NODE_ENV="production"',
                    '--outfile='+str(app / 'Timeline.js')], check=True,
                   capture_output=True, env=environment)
    version = subprocess.run([str(clang), '--version'], check=True, capture_output=True,
                             text=True, env=environment).stdout.strip()
    command = [str(clang), '-target', 'arm64-apple-ios17.0', '-isysroot', str(sdk),
               '-fobjc-arc', '-fblocks', '-fuse-ld=lld', '-Os', '-Wall',
               '-Werror=implicit-function-declaration', str(SOURCE / 'Agbrio.m'),
               '-o', str(app / 'Agbrio'), '-framework', 'UIKit', '-framework', 'Foundation',
               '-framework', 'WebKit', '-framework', 'CoreGraphics',
               '-framework', 'UniformTypeIdentifiers', '-framework', 'QuickLook',
               '-framework', 'PhotosUI', '-framework', 'ImageIO', '-framework', 'QuartzCore',
               '-framework', 'JavaScriptCore',
               '-lobjc', '-lSystem', '-Wl,-adhoc_codesign']
    result = subprocess.run(command, capture_output=True, text=True, encoding='utf-8',
                            errors='replace', env=environment)
    (out / 'compile.log').write_text(result.stdout + result.stderr, encoding='utf-8')
    if result.returncode:
        print(result.stdout + result.stderr, file=sys.stderr)
        raise SystemExit(result.returncode)
    plist = {
        'CFBundleDevelopmentRegion': 'zh_CN', 'CFBundleDisplayName': 'Agbrio预览',
        'CFBundleExecutable': 'Agbrio', 'CFBundleIdentifier': 'cc.geoffreygroup.agbrio.preview',
        'CFBundleName': 'Agbrio', 'CFBundlePackageType': 'APPL',
        'CFBundleShortVersionString': VERSION, 'CFBundleVersion': BUILD,
        'CFBundleSupportedPlatforms': ['iPhoneOS'], 'MinimumOSVersion': '17.0',
        'CFBundleLocalizations': ['zh-Hans', 'zh-Hant', 'en'],
        'UIDeviceFamily': [1, 2], 'LSRequiresIPhoneOS': True,
        'UIApplicationSupportsIndirectInputEvents': True, 'UILaunchScreen': {},
        'UIApplicationShortcutItems': [
            {'UIApplicationShortcutItemType': 'agbrio.connection',
             'UIApplicationShortcutItemTitle': '连接设置',
             'UIApplicationShortcutItemIconSymbolName': 'gearshape'},
            {'UIApplicationShortcutItemType': 'agbrio.reload',
             'UIApplicationShortcutItemTitle': '重新加载',
             'UIApplicationShortcutItemIconSymbolName': 'arrow.clockwise'},
        ],
        'UIApplicationSceneManifest': {'UIApplicationSupportsMultipleScenes': False,
            'UISceneConfigurations': {'UIWindowSceneSessionRoleApplication': [{
                'UISceneConfigurationName': 'Agbrio', 'UISceneDelegateClassName': 'AGSceneDelegate'}]}},
        'CFBundleIcons': {'CFBundlePrimaryIcon': {'CFBundleIconFiles': ['AppIcon']}},
        'UISupportedInterfaceOrientations': ['UIInterfaceOrientationPortrait',
            'UIInterfaceOrientationLandscapeLeft', 'UIInterfaceOrientationLandscapeRight'],
        'UIFileSharingEnabled': True, 'LSSupportsOpeningDocumentsInPlace': True,
        'CFBundleURLTypes': [{'CFBundleURLName': 'cc.geoffreygroup.agbrio.navigation',
                              'CFBundleTypeRole': 'Editor', 'CFBundleURLSchemes': ['agbrio']}],
        'NSCameraUsageDescription': '仅在你选择拍照附件时使用相机。',
        'NSPhotoLibraryUsageDescription': '仅在你选择图片附件时读取所选照片。',
        'NSMicrophoneUsageDescription': '仅在你主动选择录音或视频附件时使用麦克风。',
    }
    (app / 'Info.plist').write_bytes(plistlib.dumps(plist, fmt=plistlib.FMT_BINARY))
    # Reuse the owner's existing app icon byte-for-byte; no new artwork is generated.
    icon = ROOT / 'src-tauri/icons/128x128.png'
    (app / 'AppIcon.png').write_bytes(icon.read_bytes())
    for name, source in {
        'AvatarAtlas.png': SOURCE / 'native/AvatarAtlas.png',
        'AvatarAtlas.json': SOURCE / 'native/AvatarAtlas.json',
        'BoardHost.js': SOURCE / 'native/BoardHost.js',
        'BoardShell.html': SOURCE / 'native/BoardShell.html',
        'NativeEnglish.json': SOURCE / 'native/NativeEnglish.json',
        'NativeTraditional.json': SOURCE / 'native/NativeTraditional.json',
        'PublishedFrame.js': ROOT / 'src/features/character-board/published-board-frame.js',
        'LegacyFrame.js': ROOT / 'src/features/character-board/board-frame.js',
        'MobileInputs.css': ROOT / 'src/styles/mobile-inputs.css',
    }.items():
        (app / name).write_bytes(source.read_bytes())
    ipa = out / f'Agbrio-iPhone-{VERSION}-preview.ipa'
    with zipfile.ZipFile(ipa, 'x', zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(app.iterdir()):
            entry = zipfile.ZipInfo(path.relative_to(out).as_posix())
            entry.create_system = 3
            entry.external_attr = ((0o100755 if path.name == 'Agbrio' else 0o100644) << 16)
            archive.writestr(entry, path.read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
    receipt = verify_package(ipa)
    receipt.update(state='BUILT_LOCALLY_REQUIRES_OWNER_RESIGNING', compiler=version,
                   clangSha256=hashlib.sha256(clang.read_bytes()).hexdigest(), sdkPath=str(sdk),
                   sourceSha256=hashlib.sha256((SOURCE / 'Agbrio.m').read_bytes()).hexdigest(),
                   timelineSourceSha256=hashlib.sha256(timeline.read_bytes()).hexdigest(),
                   nativeSources={str(p.relative_to(SOURCE)): hashlib.sha256(p.read_bytes()).hexdigest()
                                  for p in sorted((SOURCE / 'native').iterdir()) if p.is_file()},
                   sourceUpload=False, hostRestart=False)
    (out / 'build-receipt.json').write_text(json.dumps(receipt, indent=2), encoding='utf-8')
    print(json.dumps({'ipa': str(ipa), **receipt}, indent=2))


if __name__ == '__main__':
    main()

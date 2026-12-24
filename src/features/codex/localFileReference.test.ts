import {expect,it} from 'vitest';
import {localFileReference,localFileHref,isLocalReference,copyFileReference,copyFileDirectory} from './localFileReference';
it.each(['/D:/资料/a.md','D:/资料/a.md','file:///D:/资料/a.md','http://tauri.localhost/D:/资料/a.md'])('normalizes only a local drive reference: %s',source=>{expect(localFileReference(source)).toBe('D:/资料/a.md');expect(localFileHref(source)).toBe('file:///D:/资料/a.md');expect(isLocalReference(source)).toBe(true);});
it('preserves external origins and safely copies malformed escapes',()=>{const remote='https://example.com/D:/a.md';expect(localFileReference(remote)).toBe(remote);expect(isLocalReference(remote)).toBe(false);expect(copyFileReference('/D:/100%/a.md')).toBe('D:\\100%\\a.md');});
it('copies a Chinese file URI as a usable Windows path, decoding only once',()=>{
 expect(copyFileReference('file:///D:/desktop/%E4%B8%B4%E6%97%B6%E5%A4%84%E7%90%86/report%2520.md')).toBe('D:\\desktop\\临时处理\\report%20.md');
});
it('preserves literal metadata paths, encoded punctuation and drive roots',()=>{
 expect(copyFileReference('D:/资料/100%25.md',true)).toBe('D:\\资料\\100%25.md');
 expect(copyFileReference('file:///D:/资料/a%23b%3F%20c.md')).toBe('D:\\资料\\a#b? c.md');
 expect(copyFileDirectory('file:///D:/资料/a.md:12')).toBe('D:\\资料');
 expect(copyFileDirectory('D:/a.md')).toBe('D:\\');
 expect(copyFileReference('/tmp/中文.txt')).toBe('/tmp/中文.txt');
 expect(copyFileDirectory('https://example.invalid/a.md')).toBeNull();
});

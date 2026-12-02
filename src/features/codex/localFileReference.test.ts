import {expect,it} from 'vitest';
import {localFileReference,localFileHref,isLocalReference,copyFileReference} from './localFileReference';
it.each(['/D:/资料/a.md','D:/资料/a.md','file:///D:/资料/a.md','http://tauri.localhost/D:/资料/a.md'])('normalizes only a local drive reference: %s',source=>{expect(localFileReference(source)).toBe('D:/资料/a.md');expect(localFileHref(source)).toBe('file:///D:/资料/a.md');expect(isLocalReference(source)).toBe(true);});
it('preserves external origins and safely copies malformed escapes',()=>{const remote='https://example.com/D:/a.md';expect(localFileReference(remote)).toBe(remote);expect(isLocalReference(remote)).toBe(false);expect(copyFileReference('/D:/100%/a.md')).toBe('D:/100%/a.md');});

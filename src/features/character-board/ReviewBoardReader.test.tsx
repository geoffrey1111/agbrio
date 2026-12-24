import {act,cleanup,fireEvent,render,screen} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
const core=vi.hoisted(()=>({invoke:vi.fn()}));
vi.mock('@tauri-apps/api/core',()=>({isTauri:()=>true,invoke:core.invoke}));
import {ReviewBoardReader} from './ReviewBoardReader';
afterEach(()=>{cleanup();vi.useRealTimers();core.invoke.mockReset();});
const settle=()=>act(async()=>{await Promise.resolve();await Promise.resolve();});

it('replaces a chain page that met its service restarting, then reopens it without a click',async()=>{
 vi.useFakeTimers();
 core.invoke.mockResolvedValueOnce('http://127.0.0.1:47817/').mockRejectedValueOnce('PRODUCTION_CHAIN_UNAVAILABLE').mockResolvedValue('http://127.0.0.1:47817/');
 const {container}=render(<ReviewBoardReader id="production-chain" kind="CHAIN" active/>);await settle();
 fireEvent.load(container.querySelector('iframe')!);await settle();
 expect(container.querySelector('iframe')).toBeNull();
 expect(screen.getByRole('status').textContent).toContain('正在自动重试');
 await act(async()=>{await vi.advanceTimersByTimeAsync(5000);});await settle();
 fireEvent.load(container.querySelector('iframe')!);await settle();
 expect(container.querySelector('iframe')).not.toBeNull();
});
it('does not ask again for an ordinary review board',async()=>{
 core.invoke.mockResolvedValue('http://127.0.0.1:47816/board/');
 const {container}=render(<ReviewBoardReader id="aa" active/>);await settle();
 fireEvent.load(container.querySelector('iframe')!);await settle();
 expect(core.invoke).toHaveBeenCalledOnce();expect(container.querySelector('iframe')).not.toBeNull();
});

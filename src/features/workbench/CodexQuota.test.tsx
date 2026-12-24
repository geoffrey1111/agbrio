import {act,cleanup,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {CodexQuota,type CodexQuotaSnapshot} from './CodexQuota';
import {setLanguagePreference} from '../../i18n';
const native:CodexQuotaSnapshot={status:'AVAILABLE',reason:null,observedAt:1791540000000,buckets:[{id:'codex',windows:[{slot:'primary',usedPercent:36,remainingPercent:64,windowDurationMins:10080,resetsAt:1791543600}]}]};
afterEach(()=>{cleanup();setLanguagePreference('zh-CN');});
it('shows actual weekly remaining and converts native reset seconds, without inventing a secondary window',async()=>{
 const read=vi.fn().mockResolvedValue(native);render(<CodexQuota api={{read}}/>);expect(await screen.findByText('每周剩余 64%')).toBeVisible();fireEvent.click(screen.getByRole('button',{name:'查看 Codex 额度'}));expect(screen.getByRole('meter')).toHaveAttribute('aria-valuenow','64');expect(screen.queryByText('5 小时')).toBeNull();expect(screen.getByText(/重置于/).textContent).not.toContain('1970');expect(read).toHaveBeenCalledOnce();
});
it('deduplicates refresh while pending and keeps zero distinct from unavailable',async()=>{
 let resolve!:(data:CodexQuotaSnapshot)=>void;const read=vi.fn().mockImplementation(()=>new Promise(r=>{resolve=r;}));render(<CodexQuota api={{read}}/>);fireEvent.click(screen.getByRole('button',{name:'查看 Codex 额度'}));expect(screen.getByRole('button',{name:'读取中…'})).toBeDisabled();expect(read).toHaveBeenCalledOnce();
 await act(async()=>resolve({...native,buckets:[{id:'codex',windows:[{...native.buckets[0].windows[0],remainingPercent:0,usedPercent:100}]}]}));expect(screen.getByRole('meter')).toHaveAttribute('aria-valuenow','0');
});
it('labels a failed refresh as last read, but clears data if the account is changed or unsupported',async()=>{
 const read=vi.fn().mockResolvedValueOnce(native).mockRejectedValueOnce(Error('offline')).mockResolvedValue({status:'UNAVAILABLE',reason:'ACCOUNT_CHANGED',observedAt:1,buckets:[]});render(<CodexQuota api={{read}}/>);await screen.findByText('每周剩余 64%');fireEvent.click(screen.getByRole('button',{name:'查看 Codex 额度'}));fireEvent.click(screen.getByRole('button',{name:'刷新额度'}));await screen.findByText('连接暂不可用，以下为上次读取结果。');fireEvent.click(screen.getByRole('button',{name:'刷新额度'}));await waitFor(()=>expect(screen.queryByRole('meter')).toBeNull());expect(screen.queryByText(/64%/)).toBeNull();
});
it.each(['en','zh-TW'] as const)('uses consistent %s chrome for multi-window native data',async language=>{
 setLanguagePreference(language);render(<CodexQuota api={{read:async()=>({...native,buckets:[{id:'codex',windows:[...native.buckets[0].windows,{slot:'secondary',usedPercent:0,remainingPercent:100,windowDurationMins:300,resetsAt:null}]}]})}}/>);fireEvent.click(screen.getByRole('button',{name:language==='en'?'View Codex usage':'查看 Codex 額度'}));await waitFor(()=>expect(screen.getAllByRole('meter')).toHaveLength(2));if(language==='en')expect(screen.getByRole('dialog').textContent).not.toMatch(/[\u3400-\u9fff]/);
});
it('ignores a late response from a replaced API instance',async()=>{
 let resolve!:(d:CodexQuotaSnapshot)=>void;const first={read:()=>new Promise<CodexQuotaSnapshot>(r=>{resolve=r;})};const {rerender}=render(<CodexQuota api={first}/>);rerender(<CodexQuota api={{read:async()=>({status:'UNAVAILABLE',reason:'ACCOUNT_UNSUPPORTED',observedAt:1,buckets:[]})}}/>);await screen.findByText('暂不可读取');await act(async()=>resolve(native));expect(screen.queryByText(/64%/)).toBeNull();
});
it('closes a hidden quota sheet while retaining its last reading and refresh clock',async()=>{
 const api={read:vi.fn().mockResolvedValue(native)};const{rerender}=render(<CodexQuota api={api} active/>);await screen.findByText('每周剩余 64%');fireEvent.click(screen.getByRole('button',{name:'查看 Codex 额度'}));expect(screen.getByRole('dialog')).toBeVisible();rerender(<CodexQuota api={api} active={false}/>);expect(screen.queryByRole('dialog')).toBeNull();rerender(<CodexQuota api={api} active/>);expect(screen.getByText('每周剩余 64%')).toBeVisible();expect(api.read).toHaveBeenCalledTimes(1);
});

it('shows Claude Desktop subscription percentages independently of token counts',async()=>{
 const data:CodexQuotaSnapshot={status:'AVAILABLE',reason:'DESKTOP_APP',observedAt:1793244008338,buckets:[{id:'claude',windows:[{slot:'primary',usedPercent:5,remainingPercent:95,windowDurationMins:300,resetsAt:null},{slot:'secondary',usedPercent:15,remainingPercent:85,windowDurationMins:10080,resetsAt:null}]}]};
 render(<CodexQuota provider="Claude Code" api={{read:async()=>data}}/>);
 await screen.findByText('5 小时剩余 95%');
 fireEvent.click(screen.getByRole('button',{name:'查看 Claude Code 额度'}));
 expect(screen.getAllByRole('meter').map(m=>m.getAttribute('aria-valuenow'))).toEqual(['95','85']);
 expect(screen.queryByText(/在终端或 IDE/)).toBeNull();
});

it('explains unavailable Claude percentages instead of presenting token counts as quota',async()=>{
 render(<CodexQuota provider="Claude Code" api={{read:async()=>({status:'AVAILABLE',reason:'LOCAL_ESTIMATE',observedAt:1,buckets:[{id:'claude',windows:[{slot:'primary',usedPercent:0,remainingPercent:0,usedTokens:1000,windowDurationMins:300,resetsAt:null}]}]})}}/>);
 await screen.findByText('等待 Claude 更新额度');fireEvent.click(screen.getByRole('button',{name:'查看 Claude Code 额度'}));expect(screen.getByText(/尚未读到 Claude 的最新额度/)).toBeVisible();expect(screen.queryByRole('meter')).toBeNull();
});

it('shows AGY model group quotas and preserves the last reading on a native refresh failure',async()=>{
 const data:CodexQuotaSnapshot={status:'AVAILABLE',reason:'NATIVE_CLI',observedAt:1791540000000,buckets:[{id:'Gemini Models',windows:[{slot:'primary',usedPercent:25,remainingPercent:75,windowDurationMins:300,resetsAt:null},{slot:'secondary',usedPercent:13,remainingPercent:87,windowDurationMins:10080,resetsAt:1791543600}]},{id:'Claude and GPT models',windows:[{slot:'primary',usedPercent:0,remainingPercent:100,windowDurationMins:300,resetsAt:null}]}]};
 const read=vi.fn().mockResolvedValueOnce(data).mockResolvedValue({status:'UNAVAILABLE',reason:'CLI_USAGE_UNAVAILABLE',observedAt:2,buckets:[]});
 render(<CodexQuota provider="Antigravity" api={{read}}/>);
 await screen.findByText('5 小时剩余 75%');fireEvent.click(screen.getByRole('button',{name:'查看 Antigravity 额度'}));
 const sheet=within(screen.getByRole('dialog'));expect(sheet.getByText('Gemini Models')).toBeVisible();expect(sheet.getByText('Claude and GPT models')).toBeVisible();expect(screen.getAllByRole('meter')).toHaveLength(3);
 fireEvent.click(screen.getByRole('button',{name:'刷新额度'}));await screen.findByText('以下为上次读取结果，可手动刷新。');expect(screen.getAllByRole('meter')[0]).toHaveAttribute('aria-valuenow','75');
});
it('does not infer expired AGY login from a failed quota read',async()=>{
 render(<CodexQuota provider="Antigravity" api={{read:async()=>({status:'UNAVAILABLE',reason:'CLI_USAGE_UNAVAILABLE',observedAt:1,buckets:[]})}}/>);
 fireEvent.click(screen.getByRole('button',{name:'查看 Antigravity 额度'}));await screen.findByText('点击刷新读取本机 AGY 额度。自动检查只读缓存；查询失败不代表登录失效。');expect(screen.queryByRole('meter')).toBeNull();
});

it('keeps AGY last success visibly stale when profile validation blocks refresh',async()=>{
 const data:CodexQuotaSnapshot={...native,reason:'NATIVE_CLI',buckets:[{id:'Gemini Models',windows:native.buckets[0].windows}]};
 const read=vi.fn().mockResolvedValueOnce(data).mockResolvedValue({...data,reason:'QUOTA_PROFILE_UNSAFE'});
 render(<CodexQuota provider="Antigravity" api={{read}}/>);
 await screen.findByText('每周剩余 64%');fireEvent.click(screen.getByRole('button',{name:'查看 Antigravity 额度'}));
 fireEvent.click(screen.getByRole('button',{name:'刷新额度'}));
 await screen.findByText(/暂时没能更新/);expect(screen.getByText('每周剩余 64%')).toBeInTheDocument();
 expect(screen.getByRole('meter')).toHaveAttribute('aria-valuenow','64');
 expect(screen.queryByText(/登录状态不可用/)).toBeNull();
});

it('distinguishes disabled AGY quota integration from expired login and prevents futile refreshes',async()=>{
 const read=vi.fn().mockResolvedValue({status:'UNAVAILABLE',reason:'NATIVE_USAGE_PROBE_DISABLED',observedAt:1,buckets:[]});
 render(<CodexQuota provider="Antigravity" api={{read}}/>);
 await screen.findByText('暂未支持');fireEvent.click(screen.getByRole('button',{name:'查看 Antigravity 额度'}));
 expect(screen.getByText('当前版本暂不支持读取 Antigravity 额度。无需重新登录，刷新也无法恢复。')).toBeVisible();
 expect(screen.queryByText(/请确认电脑上的 agy CLI/)).toBeNull();expect(screen.queryByRole('meter')).toBeNull();
 expect(screen.getByRole('button',{name:'刷新额度'})).toBeDisabled();fireEvent.click(screen.getByRole('button',{name:'刷新额度'}));expect(read).toHaveBeenCalledOnce();
});

it('uses cache reads on opening and reserves AGY engine refresh for the explicit button',async()=>{
 const read=vi.fn().mockResolvedValue({status:'UNAVAILABLE',reason:'NOT_REFRESHED',observedAt:1,buckets:[]});
 const refresh=vi.fn().mockResolvedValue({...native,reason:'NATIVE_CLI'});
 render(<CodexQuota provider="Antigravity" api={{read,refresh}}/>);
 await screen.findByText('暂不可读取');fireEvent.click(screen.getByRole('button',{name:'查看 Antigravity 额度'}));
 expect(refresh).not.toHaveBeenCalled();expect(read).toHaveBeenCalledOnce();
 fireEvent.click(screen.getByRole('button',{name:'刷新额度'}));await screen.findByRole('meter');
 expect(refresh).toHaveBeenCalledOnce();expect(read).toHaveBeenCalledOnce();
});

it('retries a transient failure without opening the sheet and preserves last success',async()=>{
 vi.useFakeTimers();
 const read=vi.fn().mockResolvedValueOnce({status:'UNAVAILABLE',reason:'BACKEND_BUSY',observedAt:1,buckets:[]}).mockResolvedValueOnce(native).mockResolvedValue({status:'UNAVAILABLE',reason:'USAGE_UNAVAILABLE',observedAt:2,buckets:[]});
 render(<CodexQuota api={{read}}/>);
 await act(async()=>{await Promise.resolve()});
 await act(async()=>{vi.advanceTimersByTime(15000)});
 expect(read).toHaveBeenCalledTimes(2);
 expect(screen.getByText('每周剩余 64%')).toBeVisible();
 await act(async()=>{vi.advanceTimersByTime(60000)});
 expect(screen.getByText(/暂时没能更新/)).toBeInTheDocument();expect(screen.getByText('每周剩余 64%')).toBeInTheDocument();
 cleanup();vi.useRealTimers();
});

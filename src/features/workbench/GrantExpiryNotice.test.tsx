import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {GrantExpiryNotice,grantAlert} from './GrantExpiryNotice';
import type {AssistantSettingsApi} from './AssistantSettings';
const DAY=86_400_000,now=Date.now();
const row=(id:string,days:number,over={})=>({id,scope:'INSTANCE',approvalMode:'CONVERSATION_REVIEW',label:id,workstreamId:'',sourceRole:'BOTH',rules:[],createdAt:now-20*DAY,expiresAt:now+days*DAY,revokedAt:null,...over});
beforeEach(()=>localStorage.clear());afterEach(cleanup);
it('speaks only about connections in use that end within a week, or ended without a newer one',()=>{
 expect(grantAlert([row('a',20)],['a'],now)).toBeNull();
 expect(grantAlert([row('a',3)],[],now)).toBeNull();
 expect(grantAlert([row('a',3,{revokedAt:now})],['a'],now)).toBeNull();
 expect(grantAlert([row('a',3),row('b',20)],['a','b'],now)).toMatchObject({kind:'SOON',rows:[{id:'a'}]});
 expect(grantAlert([row('a',-1)],['a'],now)).toMatchObject({kind:'ENDED',rows:[{id:'a'}]});
 expect(grantAlert([row('a',-1),row('b',29,{createdAt:now})],['a','b'],now)).toBeNull();
 expect(grantAlert([row('a',-9)],['a'],now)).toBeNull();
});
const make=(first:ReturnType<typeof row>,renewed=30)=>{
 let grant=first;const api={view:vi.fn(async()=>({mcpUrl:null,bridges:[],grants:[grant],grantsInUse:[grant.id]})),create:vi.fn(),revoke:vi.fn(),renew:vi.fn(async()=>{grant=row(grant.id,renewed);})};
 return api as unknown as AssistantSettingsApi&typeof api;
};
it('one press renews and the notice goes away',async()=>{
 const api=make(row('claude',2));render(<GrantExpiryNotice api={api} onReconnect={vi.fn()}/>);
 expect(await screen.findByText(/“claude”的授权还剩 2 天/)).toBeVisible();fireEvent.click(screen.getByRole('button',{name:'续期 30 天'}));
 await waitFor(()=>expect(screen.queryByText(/claude/)).toBeNull());expect(api.renew).toHaveBeenCalledExactlyOnceWith('claude');
});
it('stays with a retry when renewing fails',async()=>{
 const api=make(row('claude',2));api.renew.mockRejectedValueOnce(Error('X'));render(<GrantExpiryNotice api={api} onReconnect={vi.fn()}/>);
 fireEvent.click(await screen.findByRole('button',{name:'续期 30 天'}));expect(await screen.findByRole('alert')).toHaveTextContent('没有续上');expect(screen.getByRole('button',{name:'续期 30 天'})).toBeEnabled();
});
it('leads to the connection page once it has ended, and can be put off until tomorrow',async()=>{
 const open=vi.fn(),api=make(row('claude',-1));const {unmount}=render(<GrantExpiryNotice api={api} onReconnect={open}/>);
 fireEvent.click(await screen.findByRole('button',{name:'去重新连接'}));expect(open).toHaveBeenCalledOnce();expect(screen.queryByRole('button',{name:'续期 30 天'})).toBeNull();
 fireEvent.click(screen.getByRole('button',{name:'今天不再提醒'}));expect(screen.queryByText(/已到期/)).toBeNull();
 unmount();const calls=api.view.mock.calls.length;render(<GrantExpiryNotice api={api} onReconnect={open}/>);await waitFor(()=>expect(api.view.mock.calls.length).toBeGreaterThan(calls));expect(screen.queryByText(/已到期/)).toBeNull();
});

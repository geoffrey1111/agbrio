import {afterEach,expect,it,vi} from 'vitest';
import {cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {ClaudeAgentPage} from './ClaudeAgentPage';
import {AGENTS_CHANGED} from './AgentPage';
import type {FirstRunApi} from '../onboarding/firstRunApi';
afterEach(cleanup);
const make=(over:Partial<FirstRunApi>={})=>{
 let granted=false;
 const api={snapshot:vi.fn(async()=>({claudeLoaded:false,hasGrant:granted,mcpUrl:null})),installClaude:vi.fn(async()=>({phase:'WAITING_SESSION'})),grant:vi.fn(async()=>{granted=true;}),setupMcp:vi.fn(async()=>({phase:'AUTHORIZED',endpoint:'http://127.0.0.1/mcp'})),mcpStatus:vi.fn().mockResolvedValueOnce({phase:'NONE',endpoint:''}).mockResolvedValue({phase:'AUTHORIZED',endpoint:''}),configure:vi.fn(),retryConnection:vi.fn(),pairCode:vi.fn(),...over};
 return api as unknown as FirstRunApi&typeof api;
};
it('one press installs, allows and signs in, then says what an open chat still needs',async()=>{
 const api=make(),changed=vi.fn();window.addEventListener(AGENTS_CHANGED,changed);
 render(<ClaudeAgentPage api={api}/>);const press=await screen.findByRole('button',{name:'一键连接'});
 expect(api.installClaude).not.toHaveBeenCalled();expect(api.grant).not.toHaveBeenCalled();
 fireEvent.click(press);
 expect(await screen.findByRole('heading',{name:'装好了，还差一步'},{timeout:4000})).toBeVisible();
 for(const step of [api.installClaude,api.grant,api.setupMcp])expect(step).toHaveBeenCalledTimes(1);
 expect(screen.getByRole('button',{name:'复制重载命令'})).toBeEnabled();await waitFor(()=>expect(changed).toHaveBeenCalled());
 window.removeEventListener(AGENTS_CHANGED,changed);
});
it('says when Claude is already connected, with nothing left to press',async()=>{
 render(<ClaudeAgentPage api={make({snapshot:vi.fn(async()=>({claudeLoaded:true,hasGrant:true,mcpUrl:null}))})}/>);
 expect(await screen.findByRole('heading',{name:'已连好'})).toBeVisible();expect(screen.getAllByRole('button')).toHaveLength(1);expect(screen.getByRole('button',{name:'重新连接'})).toBeEnabled();
});
it('offers another try and the manual way when it fails',async()=>{
 const api=make({installClaude:vi.fn(async()=>{throw Error('X');})});
 render(<ClaudeAgentPage api={api}/>);fireEvent.click(await screen.findByRole('button',{name:'一键连接'}));
 expect(await screen.findByRole('heading',{name:'没有连上'})).toBeVisible();
 expect(screen.getByRole('button',{name:'再连一次'})).toBeEnabled();expect(screen.getByRole('button',{name:'复制接入指令'})).toBeEnabled();
});
it('keeps every earlier setting, one level down',async()=>{
 render(<ClaudeAgentPage api={make()} switches={<p>开关</p>}><p>完整设置</p></ClaudeAgentPage>);
 expect(await screen.findByText('开关')).toBeVisible();expect(screen.queryByText('完整设置')).toBeNull();
 const more=screen.getByText('更多').closest('details')!;more.open=true;fireEvent(more,new Event('toggle'));
 expect(await screen.findByText('完整设置')).toBeInTheDocument();
});

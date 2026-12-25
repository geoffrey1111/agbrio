import {StrictMode} from 'react';
import {act,cleanup,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {FirstRunWizard,phoneUrl} from './FirstRunWizard';
import {DesktopFirstRun} from './DesktopFirstRun';
import {OPEN_SETUP_EVENT,SETUP_STORAGE_KEY,readSetupPreference,setupPlan,type SetupSnapshot} from './firstRunModel';
import type {FirstRunApi} from './firstRunApi';
import type {ManagementChange,ManagementSnapshot} from '../workbench/managementZoneApi';
import {readManagerCreation} from './setupTeam';
import {appliedAgents,type AgentSetupApi,type FoundAgent,type RulesRow} from './agentSetup';
afterEach(()=>{cleanup();localStorage.clear();});
function storage(){const values=new Map<string,string>();return {getItem:(key:string)=>values.get(key)??null,setItem:(key:string,value:string)=>{values.set(key,value);}};}
export function setupFixture(missingAddress=false){
 const state:SetupSnapshot={shared:{enabled:true,ready:true,desktopConnected:true,state:'LIGHT_CONNECTED'},claudeLoaded:false,hasGrant:false,mcpUrl:missingAddress?null:'https://phone.fixture.invalid/mcp',origin:missingAddress?null:'https://phone.fixture.invalid',publicReady:!missingAddress,devices:[],existingUse:false,hosted:{available:true,enabled:false,state:'DISABLED',origin:null,expiresAt:null,trialAvailable:true}};
 const watched:{threadId:string;enabled:boolean}[]=[];
 const api:FirstRunApi={candidates:vi.fn(async()=>[{id:'demo-codex',label:'Codex 测试对话'},{id:'claude_code:demo',label:'Claude 测试对话'}]),watches:vi.fn(async()=>watched.slice()),watch:vi.fn(async threadId=>{watched.push({threadId,enabled:true});}),snapshot:vi.fn(async()=>({...state,devices:state.devices?.slice()})),devices:vi.fn(async()=>state.devices?.slice()),installClaude:vi.fn(async()=>({phase:'WAITING_SESSION' as const,writesEnabled:false})),connect:vi.fn(async()=>{state.origin='https://phone.fixture.invalid';state.mcpUrl=state.origin+'/mcp';state.publicReady=true;return state.hosted={available:true,enabled:true,state:'READY',origin:state.origin,expiresAt:null,kind:'FREE',trialAvailable:false};}),redeem:vi.fn(),configure:vi.fn(),retryConnection:vi.fn(),pairCode:vi.fn(async()=>({code:'123456',expiresAt:Date.now()/1000+180})),grant:vi.fn(async()=>{state.hasGrant=true;})};return {state,api};
}
function areas(rows:{id:string;enabled?:boolean}[]){
 const data:ManagementSnapshot={zones:[],legacyAssignments:[],candidates:rows.map(row=>({threadId:row.id,label:row.id,provider:row.id.startsWith('claude_code:')?'CLAUDE_CODE' as const:'CODEX' as const,cwd:'D:/demo',generation:1,state:'IDLE',checkedAt:0,available:true,watchEnabled:!!row.enabled}))};
 const change=vi.fn(async(input:ManagementChange)=>{if(input.action==='CREATE')data.zones.push({id:'z',name:input.name!,managerId:input.managerId!,manager:null,revision:1,updatedAt:0,members:[]});if(input.action==='ADD'){const zone=data.zones[0];expect(input.revision).toBe(zone.revision);zone.revision++;zone.members.push({threadId:input.threadId!,generation:1,conversation:null});}return {};});
 return {data,change,management:{read:vi.fn(async()=>structuredClone(data)),change}};
}
function computer(ids:string[]=['CLAUDE_CODE','CODEX','OPENCODE'],signedOut:string[]=[]){
 const row=(id:string,installed:boolean):FoundAgent=>({id,installed,version:installed?'1.0.0':null,signedIn:installed?!signedOut.includes(id):null,installing:false,source:id==='CURSOR'?'PAGE':'NPM',package:'pkg',page:'https://example.invalid/'+id});
 const apps=['CLAUDE_CODE','CODEX','ANTIGRAVITY','OPENCODE','GEMINI','CURSOR','NODE'].map(id=>row(id,ids.includes(id)||id==='NODE')),written=new Map<string,string>(),states=new Map<string,string>();
 const rows=(text:string):RulesRow[]=>apps.filter(item=>item.id!=='NODE').map(item=>({id:item.id,state:states.get(item.id)??(!written.has(item.id)?'MISSING':written.get(item.id)===text?'CURRENT':'OUTDATED'),skills:written.has(item.id)?'CURRENT':'MISSING',path:null}));
 const setup={scan:vi.fn(async()=>structuredClone(apps)),install:vi.fn(async(id:string)=>{const item=apps.find(value=>value.id===id)!;item.installed=true;return {...item};}),open:vi.fn(async()=>{}),
  rules:vi.fn(async rules=>rows(rules.text)),applyRules:vi.fn(async(list:string[],rules)=>{for(const id of list)if(!states.has(id))written.set(id,rules.text);return rows(rules.text).filter(item=>list.includes(item.id));}),removeRules:vi.fn(async()=>{written.clear();}),addOwn:vi.fn(async()=>'ADDED_My_Agent'),removeOwn:vi.fn(async()=>{})} satisfies AgentSetupApi;
 return {setup,apps,written,states};
}
const primary=()=>document.querySelector('.first-run-primary') as HTMLButtonElement;
async function clickPrimary(){await act(async()=>{fireEvent.click(primary());});}
function oneAction(){expect(document.querySelectorAll('.first-run-primary')).toHaveLength(1);}
it('shows automatically for a new desktop profile, skips once and can reopen without remounting the workbench',async()=>{
 const s=storage(),f=setupFixture(),child=vi.fn();function Workbench(){child();return <p>Workbench ready</p>;}
 const view=render(<StrictMode><DesktopFirstRun native api={f.api} storage={s}><Workbench/></DesktopFirstRun></StrictMode>);
 expect(await screen.findByRole('dialog')).toBeVisible();expect(child).not.toHaveBeenCalled();oneAction();expect(f.api.installClaude).not.toHaveBeenCalled();expect(f.api.connect).not.toHaveBeenCalled();expect(f.api.pairCode).not.toHaveBeenCalled();
 fireEvent.click(screen.getByRole('button',{name:'跳过引导'}));expect(await screen.findByText('Workbench ready')).toBeVisible();expect(readSetupPreference(s)?.disposition).toBe('SKIPPED');view.unmount();
 render(<DesktopFirstRun native api={f.api} storage={s}><p>Existing workbench</p></DesktopFirstRun>);expect(screen.queryByRole('dialog')).toBeNull();act(()=>{window.dispatchEvent(new Event(OPEN_SETUP_EVENT));});expect(await screen.findByRole('dialog')).toBeVisible();expect(screen.getByText('Existing workbench')).toBeInTheDocument();
});
it('does not nag an existing configured installation or change its connections',async()=>{
 const f=setupFixture(),s=storage();f.state.existingUse=true;render(<DesktopFirstRun native api={f.api} storage={s}><p>Existing user</p></DesktopFirstRun>);expect(await screen.findByText('Existing user')).toBeVisible();expect(screen.queryByRole('dialog')).toBeNull();expect(readSetupPreference(s)?.disposition).toBe('EXISTING');expect(f.api.connect).not.toHaveBeenCalled();
});
it('keeps skip available when the initial native read does not return',async()=>{
 vi.useFakeTimers();try{const f=setupFixture();f.api.eligibility=()=>new Promise(()=>{});render(<DesktopFirstRun native api={f.api} storage={storage()}><p>Main</p></DesktopFirstRun>);await act(async()=>{await vi.advanceTimersByTimeAsync(3000);});expect(screen.getByRole('button',{name:'跳过引导'})).toBeVisible();fireEvent.click(screen.getByRole('button',{name:'跳过引导'}));expect(screen.getByText('Main')).toBeVisible();}finally{vi.useRealTimers();}
});
it('rejects non-HTTPS, credential-bearing and path/query-bearing phone URLs',()=>{for(const value of ['http://host.invalid','https://user:secret@host.invalid','https://host.invalid/path','https://host.invalid/?token=x','javascript:alert(1)'])expect(phoneUrl(value)).toBeNull();expect(phoneUrl('https://phone.fixture.invalid')).toBe('https://phone.fixture.invalid/mobile');});
const at=(agents:('CLAUDE_CODE'|'CODEX'|'ANTIGRAVITY')[],step:'CONNECT'|'RULES'|'TEAM'|'PHONE',extras:string[]=[])=>({version:1 as const,disposition:'PENDING' as const,agents,extras,step});
const LOCAL='http://127.0.0.1:47114/mcp';
function claudeFixture(automatic=true){const f=setupFixture(true),pc=computer();f.api.setup=pc.setup;let phase='NOT_STARTED';f.api.mcpStatus=vi.fn(async()=>({phase,endpoint:LOCAL,automatic}));f.api.setupMcp=vi.fn(async()=>{phase=automatic?'AUTHORIZED':'AUTHORIZING';return {phase:'AUTHORIZING',endpoint:LOCAL,automatic};});f.api.authorizations=vi.fn(async()=>phase==='AUTHORIZING'?[{requestId:'a'.repeat(64),clientName:'Claude Code fixture',redirectUri:'http://127.0.0.1:4567/callback',resource:LOCAL,expiresAt:Date.now()+60000}]:[]);f.api.openAuthorization=vi.fn().mockResolvedValue(undefined);f.api.copyText=vi.fn().mockResolvedValue(undefined);return {...f,pc,allow:()=>{phase='AUTHORIZED';}};}
it('starts with one button, looks only when asked, then ticks everything found and names a main app',async()=>{
 const f=setupFixture(),pc=computer();f.api.setup=pc.setup;const s=storage();render(<FirstRunWizard api={f.api} storage={s} onExit={vi.fn()}/>);
 expect(screen.getByRole('heading',{name:'一个人，也能带一支 AI 团队'})).toBeVisible();expect(pc.setup.scan).not.toHaveBeenCalled();expect(primary()).toHaveTextContent('开始查找');
 await clickPrimary();expect(screen.getByRole('heading',{name:'找到 3 个 Agent'})).toBeVisible();for(const name of [/Claude Code/,/Codex/,/OpenCode/])expect(screen.getByRole('checkbox',{name})).toBeChecked();
 expect(screen.getByRole('radio',{name:'主 Agent'})).toBeChecked();fireEvent.click(screen.getByRole('radio',{name:'设为主 Agent'}));expect(readSetupPreference(s)).toMatchObject({manager:'CODEX',agents:['CLAUDE_CODE','CODEX'],extras:['OPENCODE']});
 fireEvent.click(screen.getByRole('checkbox',{name:/Codex/}));expect(readSetupPreference(s)?.manager).toBe('CLAUDE_CODE');expect(primary()).toHaveTextContent('用这 2 个，继续');
 fireEvent.click(screen.getByRole('checkbox',{name:/Claude Code/}));expect(primary()).toBeDisabled();expect(screen.getByText(/主 Agent 要从/)).toBeVisible();
});
it('downloads an app only after the owner confirms the source, then opens its own sign-in',async()=>{
 const f=setupFixture(),pc=computer([]);pc.apps.find(row=>row.id==='NODE')!.installed=false;f.api.setup=pc.setup;render(<FirstRunWizard api={f.api} storage={storage()} onExit={vi.fn()}/>);
 await clickPrimary();expect(screen.getByRole('heading',{name:'还没有找到 Agent'})).toBeVisible();
 fireEvent.change(screen.getByRole('searchbox',{name:'搜索 Agent'}),{target:{value:'claude'}});fireEvent.click(screen.getByRole('button',{name:'下载'}));expect(screen.getByText(/npm 官方包 pkg/)).toBeVisible();expect(pc.setup.install).not.toHaveBeenCalled();
 await act(async()=>{fireEvent.click(screen.getByRole('button',{name:'确认安装'}));});
 expect(pc.setup.install.mock.calls).toEqual([['NODE'],['CLAUDE_CODE']]);expect(pc.setup.open).toHaveBeenCalledWith('CLAUDE_CODE',false);expect(screen.getByRole('checkbox',{name:/Claude Code/})).toBeChecked();
});
it('offers Pi in plain sight, without opening the list of other agents',async()=>{
 const f=setupFixture(),pc=computer(['CLAUDE_CODE','CODEX','ANTIGRAVITY']);pc.apps.splice(3,0,{...pc.apps[0],id:'PI',installed:false,version:null,signedIn:null});f.api.setup=pc.setup;render(<FirstRunWizard api={f.api} storage={storage()} onExit={vi.fn()}/>);
 await clickPrimary();expect(screen.queryByRole('searchbox',{name:'搜索 Agent'})).toBeNull();
 fireEvent.click(within(screen.getByRole('region',{name:'还没装，可以直接下载'})).getByRole('button',{name:'下载'}));await act(async()=>{fireEvent.click(screen.getByRole('button',{name:'确认安装'}));});
 expect(pc.setup.install.mock.calls).toEqual([['PI']]);expect(screen.getByRole('checkbox',{name:/Pi.*能接子任务/})).toBeChecked();expect(screen.queryByRole('region',{name:'还没装，可以直接下载'})).toBeNull();
});
it('recognises the Antigravity window app and adds the command line that is missing',async()=>{
 const f=setupFixture(),pc=computer();Object.assign(pc.apps.find(row=>row.id==='ANTIGRAVITY')!,{windowOnly:true,source:'WINGET'});f.api.setup=pc.setup;render(<FirstRunWizard api={f.api} initial={f.state} storage={storage()} onExit={vi.fn()}/>);
 await clickPrimary();const almost=within(screen.getByRole('region',{name:'差一步就能用'}));expect(almost.getByText(/桌面版已经装了/)).toBeVisible();expect(screen.queryByRole('region',{name:'还没装，可以直接下载'})).toBeNull();
 fireEvent.click(almost.getByRole('button',{name:'装命令行版'}));expect(pc.setup.install).not.toHaveBeenCalled();await act(async()=>{fireEvent.click(screen.getByRole('button',{name:'确认安装'}));});
 expect(pc.setup.install.mock.calls).toEqual([['ANTIGRAVITY']]);expect(screen.getByRole('checkbox',{name:/Antigravity/})).toBeChecked();expect(screen.queryByRole('region',{name:'差一步就能用'})).toBeNull();
});
it('offers the official site when a download fails and never retries by itself',async()=>{
 const f=setupFixture(),pc=computer(['CODEX']);pc.setup.install.mockRejectedValue(Error('AGENT_SETUP_INSTALL_FAILED:EACCES'));f.api.setup=pc.setup;render(<FirstRunWizard api={f.api} storage={storage()} onExit={vi.fn()}/>);
 await clickPrimary();fireEvent.click(screen.getByRole('button',{name:'添加别的 Agent'}));fireEvent.click(screen.getAllByRole('button',{name:'下载'})[0]);await act(async()=>{fireEvent.click(screen.getByRole('button',{name:'确认安装'}));});
 expect(screen.getByRole('alert')).toHaveTextContent('没有装上（EACCES）');expect(pc.setup.install).toHaveBeenCalledOnce();fireEvent.click(within(screen.getByRole('alert')).getByRole('button',{name:'打开官网'}));expect(pc.setup.open).toHaveBeenCalledWith('CLAUDE_CODE',true);
});
it('one press connects every chosen app without a phone address, a code or a consent click',async()=>{
 const f=claudeFixture();render(<FirstRunWizard api={f.api} initial={f.state} preference={at(['CLAUDE_CODE','CODEX'],'CONNECT',['OPENCODE'])} storage={storage()} onExit={vi.fn()}/>);
 expect(screen.getByRole('heading',{name:'一次连好 2 个 Agent'})).toBeVisible();expect(f.api.installClaude).not.toHaveBeenCalled();expect(primary()).toHaveTextContent('一键连接');await clickPrimary();
 await waitFor(()=>expect(primary()).toHaveTextContent('继续'));for(const step of [f.api.installClaude,f.api.grant,f.api.setupMcp])expect(step).toHaveBeenCalledOnce();
 for(const never of [f.api.openAuthorization,f.api.pairCode,f.api.connect,f.api.copyText])expect(never).not.toHaveBeenCalled();
 await clickPrimary();expect(screen.getByRole('heading',{name:'所有 Agent 守同一套规范'})).toBeVisible();
});
it('repairs the independently missing plugin and checks an earlier sign-in again',async()=>{
 const f=claudeFixture();f.allow();f.state.hasGrant=true;render(<FirstRunWizard api={f.api} initial={f.state} preference={at(['CLAUDE_CODE'],'CONNECT')} storage={storage()} onExit={vi.fn()}/>);
 await clickPrimary();await waitFor(()=>expect(primary()).toHaveTextContent('继续'));expect(f.api.installClaude).toHaveBeenCalledOnce();expect(f.api.setupMcp).toHaveBeenCalledOnce();expect(f.api.grant).not.toHaveBeenCalled();
});
it('opens the exact consent page once when Starling could not finish the sign-in alone',async()=>{
 const f=claudeFixture(false);render(<FirstRunWizard api={f.api} initial={f.state} preference={at(['CLAUDE_CODE'],'CONNECT')} storage={storage()} onExit={vi.fn()}/>);await clickPrimary();
 await waitFor(()=>expect(f.api.openAuthorization).toHaveBeenCalledWith('a'.repeat(64)));expect(await screen.findByText(/点一次“允许并连接”/)).toBeVisible();f.allow();
 await waitFor(()=>expect(primary()).toHaveTextContent('继续'),{timeout:4000});expect(f.api.openAuthorization).toHaveBeenCalledOnce();expect(f.api.setupMcp).toHaveBeenCalledOnce();
},10000);
it('asks the owner to pick between several authorization requests instead of opening one',async()=>{
 const f=claudeFixture(false);vi.mocked(f.api.authorizations!).mockResolvedValue([1,2].map(n=>({requestId:String(n).repeat(64),clientName:`Claude ${n}`,redirectUri:'http://127.0.0.1/cb',resource:LOCAL,expiresAt:Date.now()+60000})));
 render(<FirstRunWizard api={f.api} initial={f.state} preference={at(['CLAUDE_CODE'],'CONNECT')} storage={storage()} onExit={vi.fn()}/>);await clickPrimary();const row=(await screen.findByText('Claude 2')).closest('p')!;expect(f.api.openAuthorization).not.toHaveBeenCalled();
 await act(async()=>{fireEvent.click(within(row).getByRole('button',{name:'打开授权页'}));});expect(f.api.openAuthorization).toHaveBeenCalledWith('2'.repeat(64));
});
it('keeps a differently configured starling server, offers the manual way and leaves the others connected',async()=>{
 const f=claudeFixture();vi.mocked(f.api.setupMcp!).mockRejectedValue(Error('CLAUDE_MCP_DIFFERENT_SERVER_PRESERVED'));vi.mocked(f.api.copyText!).mockRejectedValue(Error('clipboard denied'));render(<FirstRunWizard api={f.api} initial={f.state} preference={at(['CLAUDE_CODE','CODEX'],'CONNECT')} storage={storage()} onExit={vi.fn()}/>);await clickPrimary();
 expect(screen.getByRole('alert')).toHaveTextContent('已保留而未覆盖');expect(screen.getByText('Codex').closest('li')).toHaveAttribute('data-state','DONE');expect(primary()).toHaveTextContent('再连一次');
 await act(async()=>{fireEvent.click(screen.getByRole('button',{name:'复制接入指令'}));});expect((screen.getByRole('textbox',{name:'手动复制接入指令'}) as HTMLTextAreaElement).value).toContain('MCP');
});
it('sends a signed-out Codex to its own sign-in and holds while the old backend is closing',async()=>{
 const f=setupFixture(),pc=computer(['CODEX'],['CODEX']);f.api.setup=pc.setup;render(<FirstRunWizard api={f.api} initial={f.state} preference={at(['CODEX'],'CONNECT')} storage={storage()} onExit={vi.fn()}/>);
 await clickPrimary();fireEvent.click(screen.getByRole('button',{name:'去登录'}));expect(pc.setup.open).toHaveBeenCalledWith('CODEX',false);pc.apps.find(row=>row.id==='CODEX')!.signedIn=true;
 f.state.shared={enabled:true,ready:false,desktopConnected:false,state:'SHARED_RETIRING'};await clickPrimary();expect(screen.getByRole('alert')).toHaveTextContent('旧的共享后台还在关闭');
 f.state.shared={enabled:true,ready:true,desktopConnected:false,state:'LIGHT_WAITING'};await clickPrimary();expect(primary()).toHaveTextContent('继续');
});
it('writes the same rules to every chosen app and stays when one could not be written',async()=>{
 const f=setupFixture(),pc=computer();f.api.setup=pc.setup;pc.states.set('OPENCODE','RULES_FILE_CHANGED');render(<FirstRunWizard api={f.api} initial={f.state} preference={at(['CLAUDE_CODE','CODEX'],'RULES',['OPENCODE'])} storage={storage()} onExit={vi.fn()}/>);
 await screen.findByRole('heading',{name:'会写进这些 Agent'});expect(pc.setup.applyRules).not.toHaveBeenCalled();await clickPrimary();
 expect(pc.setup.applyRules.mock.calls[0][0]).toEqual(['CLAUDE_CODE','CODEX','OPENCODE']);expect(screen.getByRole('alert')).toHaveTextContent('OpenCode 没有写进去，其他的已经好了');expect(appliedAgents()).toEqual(['CLAUDE_CODE','CODEX']);
 pc.states.clear();await clickPrimary();expect(screen.getByRole('heading',{name:'聊几句，团队就搭好了'})).toBeVisible();expect(appliedAgents()).toEqual(['CLAUDE_CODE','CODEX','OPENCODE']);
});
it('never overwrites a rules section the owner edited',async()=>{
 const f=setupFixture(),pc=computer();f.api.setup=pc.setup;pc.states.set('CODEX','EDITED');render(<FirstRunWizard api={f.api} initial={f.state} preference={at(['CLAUDE_CODE','CODEX'],'RULES')} storage={storage()} onExit={vi.fn()}/>);
 await screen.findByText('里面的内容被改过');await clickPrimary();expect(pc.setup.applyRules.mock.calls[0][0]).toEqual(['CLAUDE_CODE']);expect(screen.getByRole('heading',{name:'聊几句，团队就搭好了'})).toBeVisible();
});
it('needs an explicit trial choice, then shows the QR code on the same screen',async()=>{
 const f=setupFixture(true);render(<FirstRunWizard api={f.api} initial={f.state} preference={{version:1,disposition:'PENDING',agents:['CLAUDE_CODE'],step:'PHONE'}} storage={storage()} onExit={vi.fn()}/>);
 expect(f.api.connect).not.toHaveBeenCalled();expect(primary()).toHaveTextContent('免费连接作者服务器');await clickPrimary();
 expect(f.api.connect).toHaveBeenCalledOnce();expect(f.api.pairCode).toHaveBeenCalledOnce();expect(screen.getByRole('img',{name:'手机扫码打开 Starling'})).toBeVisible();expect(screen.getByText('123456')).toBeVisible();
});
it('preserves goal order',()=>{
 expect(setupPlan()).toEqual(['CHOOSE','CONNECT','RULES','TEAM','PHONE','DONE']);
});
it('resumes an older saved step on its goal screen and never stores the one-use pairing code',async()=>{
 const f=setupFixture(),s=storage();s.setItem(SETUP_STORAGE_KEY,JSON.stringify({version:1,disposition:'PENDING',agents:['CODEX'],step:'PHONE_PAIR'}));expect(readSetupPreference(s)?.step).toBe('PHONE');
 render(<DesktopFirstRun native api={f.api} storage={s}><p>Main</p></DesktopFirstRun>);expect(await screen.findByRole('heading',{name:'绑定手机'})).toBeVisible();await waitFor(()=>expect(f.api.pairCode).toHaveBeenCalled());
 expect(s.getItem(SETUP_STORAGE_KEY)).not.toContain('123456');
});
it('offers optional home-screen guidance after pairing and a fresh sign-in code without retaining it',async()=>{
 const f=setupFixture(),s=storage();f.state.devices=[{id:'phone',label:'iPhone'}];render(<FirstRunWizard api={f.api} initial={f.state} preference={{version:1,disposition:'PENDING',agents:['CODEX'],step:'PHONE'}} storage={s} onExit={vi.fn()}/>);
 expect(screen.getByText(/已收到手机登录/)).toBeVisible();expect(f.api.pairCode).not.toHaveBeenCalled();fireEvent.click(screen.getByText('可选：添加到手机桌面并开启通知'));
 await act(async()=>{fireEvent.click(screen.getByRole('button',{name:'生成新的手机登录码'}));});expect(f.api.pairCode).toHaveBeenCalledOnce();expect(screen.getByText('123456')).toBeVisible();expect(s.getItem(SETUP_STORAGE_KEY)).not.toContain('123456');
});
const TEAM={version:1 as const,disposition:'PENDING' as const,agents:['CODEX' as const,'CLAUDE_CODE' as const],manager:'CLAUDE_CODE' as const,step:'TEAM' as const};
const pickOwn=async()=>{fireEvent.click(await screen.findByRole('button',{name:'不聊，自己选对话'}));};
it('adds the picked conversations and reconciles an uncertain follow before any retry',async()=>{
 const f=setupFixture(),m=areas([{id:'claude_code:demo'}]);f.api.management=m.management;vi.mocked(f.api.watch!).mockRejectedValue(Error('WATCH_UNCONFIRMED'));render(<FirstRunWizard api={f.api} initial={f.state} preference={TEAM} storage={storage()} onExit={vi.fn()}/>);
 await pickOwn();fireEvent.click(await screen.findByLabelText(/Claude 测试对话/));fireEvent.click(screen.getByLabelText(/Codex 测试对话/));
 await clickPrimary();expect(m.change).toHaveBeenCalledOnce();expect(f.api.watch).toHaveBeenCalledOnce();await clickPrimary();expect(f.api.watch).toHaveBeenCalledOnce();expect(m.change).toHaveBeenCalledOnce();expect(screen.getByRole('alert')).toHaveTextContent('不会自动重复执行');
 vi.mocked(f.api.watches!).mockResolvedValue([{threadId:'demo-codex',enabled:true}]);m.data.candidates.push(...areas([{id:'demo-codex',enabled:true}]).data.candidates);
 await clickPrimary();expect(f.api.watch).toHaveBeenCalledOnce();expect(m.change.mock.calls.map(([input])=>input.action)).toEqual(['CREATE','ADD']);
});
it('repeats an uncertain area creation with the same request id',async()=>{
 const f=setupFixture(),m=areas([{id:'claude_code:demo'}]);f.api.management=m.management;m.change.mockRejectedValueOnce(Error('fetch failed'));render(<FirstRunWizard api={f.api} initial={f.state} preference={TEAM} storage={storage()} onExit={vi.fn()}/>);
 await pickOwn();fireEvent.click(await screen.findByLabelText(/Claude 测试对话/));await clickPrimary();expect(screen.getByRole('alert')).toBeVisible();await clickPrimary();
 expect(m.change).toHaveBeenCalledTimes(2);expect(m.change.mock.calls[1][0]).toEqual(m.change.mock.calls[0][0]);expect(screen.getByRole('heading',{name:'绑定手机'})).toBeVisible();
});
it('hands the talk to Claude Code and shows the team that the talk builds, as it grows',async()=>{
 const f=setupFixture(),m=areas([]),pc=computer();f.api.management=m.management;f.api.setup=pc.setup;f.api.openLink=vi.fn();f.api.copyText=vi.fn(async()=>{});m.data.zones.push({id:'old',name:'旧团队',managerId:'claude_code:old',manager:null,revision:1,updatedAt:0,members:[]});
 render(<FirstRunWizard api={f.api} initial={f.state} preference={{...TEAM,step:'RULES'}} storage={storage()} onExit={vi.fn()}/>);await screen.findByRole('heading',{name:'会写进这些 Agent'});await clickPrimary();
 await waitFor(()=>expect(primary()).toHaveTextContent('去 Claude Code 里聊'));await clickPrimary();expect(f.api.copyText).not.toHaveBeenCalled();
 const url=new URL(vi.mocked(f.api.openLink).mock.calls[0][0]);expect(url.protocol).toBe('claude:');expect(url.searchParams.get('q')).toContain('starling-setup');expect(m.change).not.toHaveBeenCalled();expect(screen.getByText(/到 Claude Code 里按回车/)).toBeVisible();
 m.data.zones.push({id:'new',name:'官网小队',managerId:'claude_code:new',manager:null,revision:1,updatedAt:0,members:[]});expect(await screen.findByText('官网小队 已经建好',{},{timeout:6000})).toBeVisible();
 await clickPrimary();m.data.zones[1].members.push({threadId:'codex-build',generation:1,conversation:null});f.state.devices=[{id:'p',label:'Phone'}];await waitFor(()=>expect(primary()).toHaveTextContent('继续'),{timeout:6000});await clickPrimary();
 await waitFor(()=>expect(screen.getByRole('figure',{name:'团队预览'})).toHaveTextContent('Codex'),{timeout:6000});expect(screen.getByText('以后只打开 Claude Code')).toBeVisible();expect(m.change).not.toHaveBeenCalled();
},25000);
it('copies the whole prompt instead of a link when the skill is not on this computer',async()=>{
 const f=setupFixture();f.api.openLink=vi.fn();f.api.copyText=vi.fn(async()=>{});render(<FirstRunWizard api={f.api} initial={f.state} preference={TEAM} storage={storage()} onExit={vi.fn()}/>);
 await clickPrimary();expect(vi.mocked(f.api.copyText).mock.calls[0][0]).toMatch(/一次只问一个[\s\S]*ChangeManagementZone[\s\S]*其他 Agent 都通过 Starling 用/);expect(vi.mocked(f.api.openLink).mock.calls[0][0]).not.toContain('q=');expect(screen.getByText(/提示词已复制/)).toBeVisible();expect(screen.queryByRole('alert')).toBeNull();
});
it('never creates a second manager conversation while the first result is unknown, even after reopening',async()=>{
 const f=setupFixture(),m=areas([]);f.api.management=m.management;f.api.candidates=vi.fn(async()=>[]);const pref={...TEAM,agents:['CODEX' as const],manager:'CODEX' as const};
 const creation={options:vi.fn(async()=>({providers:[],projects:['D:/demo'],models:[]})),create:vi.fn().mockRejectedValue(Error('timeout')),receipt:vi.fn(async(requestId:string)=>({requestId,status:'EXECUTING'}))};f.api.creation=creation;
 const view=render(<FirstRunWizard api={f.api} initial={f.state} preference={pref} storage={storage()} onExit={vi.fn()}/>);
 await waitFor(()=>expect(primary()).toBeEnabled());await clickPrimary();expect(creation.create).toHaveBeenCalledOnce();const id=readManagerCreation();expect(creation.create.mock.calls[0][0]).toMatchObject({requestId:id,provider:'CODEX',directory:'D:/demo'});expect(primary()).toHaveTextContent('检查创建结果');view.unmount();
 render(<FirstRunWizard api={f.api} initial={f.state} preference={pref} storage={storage()} onExit={vi.fn()}/>);await waitFor(()=>expect(primary()).toHaveTextContent('检查创建结果'));await waitFor(()=>expect(primary()).toBeEnabled());await clickPrimary();
 expect(creation.create).toHaveBeenCalledOnce();expect(creation.receipt).toHaveBeenCalledWith(id);
});
it('lets the owner put connecting off and says so again before the talk',async()=>{
 const f=claudeFixture();render(<FirstRunWizard api={f.api} initial={f.state} preference={at(['CLAUDE_CODE'],'CONNECT')} storage={storage()} onExit={vi.fn()}/>);
 fireEvent.click(screen.getByRole('button',{name:'以后再说'}));await screen.findByRole('heading',{name:'会写进这些 Agent'});await clickPrimary();expect(f.api.installClaude).not.toHaveBeenCalled();expect(screen.getByText('Claude Code 还没连好，先连上再聊。')).toBeVisible();
 fireEvent.click(screen.getByRole('button',{name:'去连接'}));expect(screen.getByRole('heading',{name:'一次连好 1 个 Agent'})).toBeVisible();
});
it('does not reconnect after an uncertain connection, including after reopening',async()=>{
 const f=setupFixture(true),s=storage();vi.mocked(f.api.connect!).mockRejectedValue(Error('HOSTED_ACTIVATION_UNKNOWN'));const pref={version:1 as const,disposition:'PENDING' as const,agents:['CODEX' as const],step:'PHONE' as const};
 const view=render(<FirstRunWizard api={f.api} initial={f.state} preference={pref} storage={s} onExit={vi.fn()}/>);await clickPrimary();expect(f.api.connect).toHaveBeenCalledOnce();expect(readSetupPreference(s)?.needsCheck).toBe('PHONE');await clickPrimary();expect(f.api.connect).toHaveBeenCalledOnce();view.unmount();
 render(<FirstRunWizard api={f.api} initial={f.state} preference={readSetupPreference(s)} storage={s} onExit={vi.fn()}/>);await clickPrimary();expect(f.api.connect).toHaveBeenCalledOnce();
});
it('serializes rapid clicks on a mutating action',async()=>{
 const f=setupFixture(true);let finish!:()=>void;vi.mocked(f.api.connect!).mockImplementation(()=>new Promise(resolve=>{finish=()=>resolve({available:true,enabled:true,state:'READY',origin:'https://phone.fixture.invalid',expiresAt:Date.now()+1000,kind:'FREE',trialAvailable:false});}));render(<FirstRunWizard api={f.api} initial={f.state} preference={{version:1,disposition:'PENDING',agents:['CODEX'],step:'PHONE'}} storage={storage()} onExit={vi.fn()}/>);
 const button=primary();act(()=>{fireEvent.click(button);fireEvent.click(button);});await waitFor(()=>expect(f.api.connect).toHaveBeenCalledOnce());expect(screen.getByRole('button',{name:'跳过引导'})).toBeDisabled();
 await act(async()=>{finish();});expect(f.api.connect).toHaveBeenCalledOnce();
});

it('on a Mac a chosen Codex says plainly that it cannot be connected, and setup can go on',async()=>{
 const f=setupFixture(true);f.state.platform='macos';f.state.shared={enabled:false,ready:false,desktopConnected:false,state:'UNSUPPORTED'};
 render(<FirstRunWizard api={f.api} initial={f.state} preference={{version:1,disposition:'PENDING',agents:['CODEX'],step:'CONNECT'}} storage={storage()} onExit={vi.fn()}/>);
 await clickPrimary();expect(await screen.findByText('这台电脑的系统暂时不支持。')).toBeVisible();
 expect(screen.getByRole('button',{name:'跳过引导'})).toBeEnabled();
});

it('on a Mac Claude Code gets the manual steps, never the Windows-only automatic setup',async()=>{
 const f=setupFixture();f.state.platform='macos';f.api.setupMcp=vi.fn();f.api.mcpStatus=vi.fn();
 render(<FirstRunWizard api={f.api} initial={f.state} preference={{version:1,disposition:'PENDING',agents:['CLAUDE_CODE'],step:'CONNECT'}} storage={storage()} onExit={vi.fn()}/>);
 await clickPrimary();expect(await screen.findByText('手动连 Claude Code')).toBeVisible();
 expect(f.api.installClaude).not.toHaveBeenCalled();expect(f.api.setupMcp).not.toHaveBeenCalled();expect(f.api.mcpStatus).not.toHaveBeenCalled();
});

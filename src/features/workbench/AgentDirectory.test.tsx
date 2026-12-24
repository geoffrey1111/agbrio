import {cleanup,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import type {AgentSetupApi,FoundAgent} from '../onboarding/agentSetup';
import {AgentDirectory} from './AgentDirectory';
import {CodexRecovery,type CodexRecoveryApi} from './CodexRecovery';
import {UsageBoard} from './UsageBoard';
afterEach(cleanup);
const app=(id:string,installed:boolean,signedIn:boolean|null=null):FoundAgent=>({id,installed,version:installed?'1.2.3':null,signedIn,installing:false,source:'NPM',package:'demo',page:'https://example.invalid'});
const setup=(rows:FoundAgent[]):AgentSetupApi=>({scan:vi.fn(async()=>rows),install:vi.fn(),open:vi.fn(async()=>{}),rules:vi.fn(),applyRules:vi.fn(),removeRules:vi.fn()});
const section=(name:string)=>within(screen.getByRole('region',{name}));

it('lists every installed app once, by what it can do, and offers the rest',async()=>{
 const api=setup([app('CLAUDE_CODE',true),app('CODEX',false),app('OPENCODE',true),app('GEMINI',true,false),app('KIMI',false),app('NODE',true)]);
 render(<AgentDirectory active setup={api} access={{mcp:async()=>'https://owner.example/mcp'}} panels={[{id:'CLAUDE_CODE',anchor:'a',panel:<p>claude panel</p>},{id:'CODEX',anchor:'b',status:'未就绪',tone:'need',panel:<p>codex panel</p>}]}/>);
 expect(await screen.findByText('OpenCode')).toBeVisible();
 expect(section('能派活的 Agent').getByText('Claude Code')).toBeVisible();
 expect(section('能派活的 Agent').getByText('未安装')).toBeVisible();
 expect(section('能派活的 Agent').getByText('还没登录')).toBeVisible();
 expect(section('可以添加').getByText('Kimi Code')).toBeVisible();
 expect(section('可以添加').queryByText('Codex')).toBeNull();
 expect(section('能派活的 Agent').getByText('可以派活')).toBeVisible();
 fireEvent.click(screen.getByText('OpenCode'));
 fireEvent(screen.getByText('OpenCode').closest('details')!,new Event('toggle'));
 await waitFor(()=>expect(screen.getByRole('button',{name:'复制连接提示词'})).toBeEnabled());
});
it('keeps the saved settings reachable without a scan, as on the phone',()=>{
 render(<AgentDirectory active panels={[{id:'CLAUDE_CODE',anchor:'a',panel:<p>claude panel</p>}]}/>);
 expect(screen.getByText('Claude Code')).toBeVisible();expect(screen.queryByRole('button',{name:'重新查找'})).toBeNull();
});
it('shows platforms without a readable limit instead of leaving them out',async()=>{
 const api=setup([app('CODEX',true),app('KIMI',true),app('QWEN',false)]);
 render(<UsageBoard active setup={api} sources={[{id:'CODEX',provider:'Codex',api:{read:async()=>({status:'AVAILABLE',reason:null,observedAt:1,buckets:[{id:'codex',windows:[{slot:'primary',usedPercent:9,remainingPercent:91,windowDurationMins:300,resetsAt:null},{slot:'secondary',usedPercent:88,remainingPercent:12,windowDurationMins:10080,resetsAt:null}]}]})}}]}/>);
 expect(await screen.findByText('5 小时剩余 91%')).toBeVisible();expect(screen.getByText('每周剩余 12%')).toBeVisible();
 fireEvent.click(await screen.findByRole('button',{name:'打开 Kimi Code'}));expect(api.open).toHaveBeenCalledWith('KIMI',false);
 expect(screen.queryByText('Qwen Code')).toBeNull();
});
it('gives a new app its place by itself and leaves out one that is not installed',async()=>{
 const reads=vi.fn(async()=>({status:'UNAVAILABLE' as const,reason:null,observedAt:1,buckets:[]}));
 render(<UsageBoard active setup={setup([app('CODEX',false),app('CLAUDE_CODE',true)])} sources={[{id:'CODEX',provider:'Codex',api:{read:reads}},{id:'CLAUDE_CODE',provider:'Claude Code',api:{read:reads}}]}/>);
 await waitFor(()=>expect(screen.queryByRole('button',{name:'查看 Codex 额度'})).toBeNull());
 expect(screen.getByRole('button',{name:'查看 Claude Code 额度'})).toBeVisible();
});
it('changes only the recovery switch and returns the rest of the record untouched',async()=>{
 const settings={recoveryEnabled:true,alertTarget:null,fallbackTargets:[]};
 const api:CodexRecoveryApi={read:vi.fn(async()=>({settings,recent:[]})),save:vi.fn(async next=>({settings:next,recent:[]}))};
 render(<CodexRecovery api={api}/>);fireEvent.click(await screen.findByRole('switch',{name:'自动恢复 Codex 模型故障'}));
 await waitFor(()=>expect(screen.getByRole('switch')).not.toBeChecked());expect(api.save).toHaveBeenCalledWith({...settings,recoveryEnabled:false});
});

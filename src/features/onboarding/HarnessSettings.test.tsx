import {afterEach,expect,it,vi} from 'vitest';
import {act,cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {HarnessSettings} from './HarnessPicker';
import {appliedAgents,rememberApplied,syncRules,type AgentSetupApi,type FoundAgent,type RulesRow} from './agentSetup';
afterEach(()=>{cleanup();localStorage.clear();});
const path=async()=>'C:/cli.ps1';
function files(start:Record<string,string>){
 const written=new Map(Object.entries(start)),row=(id:string,text:string):RulesRow=>({id,state:!written.has(id)?'MISSING':written.get(id)==='EDITED'?'EDITED':written.get(id)===text?'CURRENT':'OUTDATED',skills:'CURRENT',path:null});
 const ids=['CLAUDE_CODE','CODEX','GEMINI'];
 const api={scan:vi.fn(async()=>ids.map(id=>({id,installed:id!=='GEMINI'}) as FoundAgent)),install:vi.fn(),open:vi.fn(),addOwn:vi.fn(),removeOwn:vi.fn(),rules:vi.fn(async rules=>ids.map(id=>row(id,rules.text))),applyRules:vi.fn(async(list:string[],rules)=>{for(const id of list)written.set(id,rules.text);return list.map(id=>row(id,rules.text));}),removeRules:vi.fn(async()=>{written.clear();})} satisfies AgentSetupApi;
 return {api,written};
}
const state=(name:string)=>screen.getByText(name).closest('li')!;
it('shows only installed apps, writes on request, follows a changed rule and can take everything out again',async()=>{
 const f=files({});render(<HarnessSettings readPath={path} api={f.api}/>);await screen.findByText('Claude Code');expect(screen.queryByText('Gemini CLI')).toBeNull();expect(f.api.applyRules).not.toHaveBeenCalled();expect(screen.getByRole('status')).toHaveTextContent('还没有生效');
 await act(async()=>{fireEvent.click(screen.getByRole('button',{name:'写进这些 Agent'}));});await waitFor(()=>expect(state('Codex')).toHaveAttribute('data-state','DONE'));expect(appliedAgents()).toEqual(['CLAUDE_CODE','CODEX']);expect(screen.getByRole('status')).toHaveTextContent('正在生效：Claude Code、Codex');
 fireEvent.click(screen.getByRole("switch",{name:/汇报格式/}));await waitFor(()=>expect(f.api.applyRules).toHaveBeenCalledTimes(2),{timeout:3000});expect(f.written.get('CODEX')).not.toContain('第一行只能以这几个标记');
 await act(async()=>{fireEvent.click(screen.getByRole('button',{name:'全部撤掉'}));});expect(appliedAgents()).toEqual([]);await waitFor(()=>expect(state('Codex')).toHaveAttribute('data-state','TODO'));expect(screen.getByRole('status')).toHaveTextContent('还没有生效');
});
it('leaves a section the owner edited until they ask to restore it',async()=>{
 rememberApplied(['CLAUDE_CODE','CODEX']);const f=files({CODEX:'EDITED',CLAUDE_CODE:'old'});
 render(<HarnessSettings readPath={path} api={f.api}/>);const restore=await screen.findByRole('button',{name:'恢复成这套'});expect(f.api.applyRules.mock.calls.map(call=>call[0])).toEqual([['CLAUDE_CODE']]);
 await act(async()=>{fireEvent.click(restore);});expect(f.api.applyRules.mock.lastCall![0]).toEqual(['CODEX']);
});
it('touches nothing on start when the owner never had the rules written',async()=>{const f=files({});expect(await syncRules(f.api,null)).toEqual([]);expect(f.api.rules).not.toHaveBeenCalled();});

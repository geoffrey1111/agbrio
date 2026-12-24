import {readFileSync,readdirSync} from 'node:fs';
import {resolve} from 'node:path';
import {afterEach,expect,it} from 'vitest';
import {cleanup,render} from '@testing-library/react';
import {ACP_AGENTS,acpAgent,canBeWoken} from './acpAgents';
import {AgentMark,badgeLogo} from './AgentLogo';
import {ConversationAvatar} from './ConversationHome';
afterEach(cleanup);
const APPS=['CLAUDE_CODE','CODEX','PI',...ACP_AGENTS.map(agent=>agent.id)];
it('shows a mark of its own for every app Starling lists',()=>{
 const seen=new Set(APPS.map(id=>{const {container}=render(<AgentMark id={id}/>);const mark=container.querySelector<HTMLElement>('.agent-mark')!;expect(mark.dataset.logo).toBe('true');expect(mark.textContent).toBe('');return mark.style.backgroundImage;}));
 expect(seen.size).toBe(APPS.length);
});
it('falls back to letters for an app it has no mark for',()=>{
 const {container}=render(<AgentMark id="NEWAPP"/>);expect(container.querySelector('.agent-mark')).toHaveTextContent('NE');
});
it('puts the platform mark on every conversation avatar, and only a link on a pair',()=>{
 const marks=(['claude','codex','ANTIGRAVITY','pi'] as const).map(kind=>{const {container}=render(<ConversationAvatar id={`x:${kind}`} kind={kind}/>);return container.querySelector<HTMLElement>('.v6-badge')!.style.backgroundImage;});
 expect(marks.every(Boolean)).toBe(true);expect(new Set(marks).size).toBe(4);
 const {container}=render(<ConversationAvatar id="x" kind="bridge"/>);expect(container.querySelector('.v6-badge svg')).not.toBeNull();
});
it('no blanket checkbox size reaches a switch',()=>{
 const root=resolve(process.cwd(),'src/styles');
 for(const file of readdirSync(root).filter(name=>name.endsWith('.css')))for(const rule of readFileSync(resolve(root,file),'utf8').matchAll(/([^{}]*\.r2-settings[^{}]*input\[type="?checkbox"?\][^{}]*)\{([^}]*)\}/g))if(/(^|;)\s*(width|flex-direction)/.test(rule[2]))expect(rule[1],file).toContain(':not([role=switch])');
});
it('names an app the owner added from its id, and shows its letters instead of a missing mark',()=>{
 expect(acpAgent('added_My_Agent:ses_1')).toEqual({id:'ADDED_My_Agent',prefix:'added_My_Agent:',label:'My Agent'});expect(acpAgent('added_:x')).toBeUndefined();expect(acpAgent('claude_code:x')).toBeUndefined();
 expect(canBeWoken('ADDED_My_Agent')).toBe(true);expect(canBeWoken('CLAUDE_CODE')).toBe(false);expect(badgeLogo('ADDED_My_Agent')).toBeUndefined();
 const {container}=render(<AgentMark id="ADDED_My_Agent"/>);expect(container.querySelector('.agent-mark')).toHaveTextContent('MY');
});

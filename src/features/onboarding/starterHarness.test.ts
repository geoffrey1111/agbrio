import {expect,it} from 'vitest';
import {REQUIRED,RULES,agentRules,harnessText,readHarness} from './starterHarness';
import {teamSetupOpening,teamSetupPrompt} from './teamSetupPrompt';
import {claudeSessionLink} from '../workbench/claudeNewSession';
import {ring} from './SetupTeamMap';
it('always keeps the CLI rule, whatever the owner switches off',()=>{
 const off=RULES.map(rule=>rule.id);
 for(const source of ['BUILTIN','OWN'] as const){const text=harnessText({source,off,extra:''},"C:/it's/cli.ps1");expect(text).toContain("pwsh -NoProfile -File 'C:/it''s/cli.ps1' -Command Capabilities");expect(text).not.toContain('【卡住】');}
 expect(harnessText({source:'BUILTIN',off:[],extra:' 用中文 '},null)).toMatch(/【卡住】[\s\S]*用中文$/);
 expect(readHarness({getItem:()=>JSON.stringify({source:'OWN',off:['CLI','ROUTE','ROLES'],extra:''})}).off).toEqual(['ROLES']);
});
it('gives every platform the routing rule and skills whose names and descriptions the installer accepts',()=>{
 for(const source of ['BUILTIN','OWN'] as const){const rules=agentRules({source,off:[],extra:''},'C:/cli.ps1');expect(rules.text).toContain('其他 Agent 都通过 Starling 用');for(const skill of rules.skills){expect(rules.text).toContain(skill.name);expect(skill.description).not.toMatch(/[:<#\n]/);expect(new TextEncoder().encode(skill.description).length).toBeLessThanOrEqual(1024);}}
 expect(agentRules({source:'OWN',off:[],extra:''},null).skills.map(skill=>skill.name)).toEqual(['starling-cli','starling-setup']);expect(REQUIRED).toEqual(['ROUTE','CLI']);
});
it('the prompt stands alone: questions, consent before building, skills, routing, area and a first real task',()=>{
 const text=teamSetupPrompt({source:'BUILTIN',off:[],extra:''},'C:/cli.ps1');for(const part of ['一次只问一个','之前，什么都不要创建','team-router','CLAUDE_CODE_SESSION_ID','CODEX_THREAD_ID','"action":"CREATE"','跑通一件小事','C:/cli.ps1','【卡住】'])expect(text).toContain(part);
});
it('fits the opening text into the Claude link',()=>{expect(claudeSessionLink('D:/work/示例项目',teamSetupOpening()).prefilled).toBe(true);});
it('places members symmetrically around the manager',()=>{for(let n=1;n<=8;n++){const x=ring(n).map(p=>Math.round(p.x)).sort((a,b)=>a-b);expect(x).toEqual(x.map(v=>100-v).sort((a,b)=>a-b));}});

import {act,fireEvent,screen,waitFor} from '@testing-library/react';
import {expect,it} from 'vitest';
/** Drives the isolated preview entry end to end; demo windows stand in for the phone, browser and Claude Code. */
it('the preview entry goes from choosing AI apps to a working team, doing each real action once',async()=>{
 document.body.innerHTML='<div id="root"></div>';
 await act(async()=>{await import('../../../tests/first-run/fixture');});
 const primary=()=>document.querySelector('.first-run-primary') as HTMLButtonElement;
 const next=async(label:string|RegExp)=>{await waitFor(()=>{expect(primary()).toHaveTextContent(label);expect(primary()).toBeEnabled();},{timeout:6000});await act(async()=>{fireEvent.click(primary());});};
 const demo=async(name:RegExp)=>{const button=await screen.findByRole('button',{name},{timeout:6000});await act(async()=>{fireEvent.click(button);});};
 const at=(name:string)=>screen.findByRole('heading',{name});
 await at('一个人，也能带一支 AI 团队');await next('开始查找');await at('找到 3 个 Agent');await next('用这 3 个，继续');
 await at('一次连好 2 个 Agent');await next('一键连接');await next('继续');
 await at('所有 Agent 守同一套规范');await screen.findByRole('heading',{name:'会写进这些 Agent'});await next('就用这套');
 await at('聊几句，团队就搭好了');await next('去 Claude Code 里聊');await demo(/聊完并搭好/);await screen.findByText('官网小队 已经建好',{},{timeout:6000});await next('继续');
 await at('绑定手机');await next('免费连接作者服务器');await demo(/在演示手机登录/);await next('继续');
 await at('团队搭好了');expect(screen.getByRole('figure',{name:'团队预览'})).toHaveTextContent('写代码');await next('进入管理区');
 expect(await screen.findByText('完整引导体验结束')).toBeVisible();
 const events=(window as unknown as {firstRunDemo:{events:string[]}}).firstRunDemo.events;
 for(const once of ['CONNECT','CLAUDE_INSTALL','GRANT','MCP_CONFIGURED','RULES_WRITTEN','CLAUDE_LINK','PAIR_CODE'])expect(events.filter(e=>e===once),once).toHaveLength(1);
},30000);

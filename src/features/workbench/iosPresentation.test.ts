import {beforeEach,expect,it} from 'vitest';
import {nativeDirectory,nativeTimeline,nativeMessageBlocks} from '../../../clients/ios/presentation';
import {conversationRows} from './conversationRows';
import {deriveTodoCards} from './todoCards';
import {resetAvatarMemoryForTests} from './avatarPool';
import type {CodexWatch} from './CodexNotifications';
const now=1_800_000_000_000;
const watch=(id:string,state:string,age=1000):CodexWatch=>({threadId:id,label:id,cwd:'D:/project',lastMessageAt:now-age,changedAt:now-age,checkedAt:now,enabled:true,generation:2,errorCode:null,runtime:{model:'gpt-6.2-sol',modelLabel:'GPT-6.2-Sol',effort:'high'},snapshot:{state,turnId:'turn:'+id,itemId:'item:'+id,text:'**原有内容** [交付](D:/report.md)'}});
beforeEach(()=>{localStorage.clear();resetAvatarMemoryForTests();});
it('keeps original execution groups, recency, model effort, clean previews and three-day folding',()=>{
 const watches=[watch('old','RESULT_READY',4*86400000),watch('complete','RESULT_READY'),watch('ask','ACTION_REQUIRED',2000),watch('run','RUNNING',10000)];
 const data=nativeDirectory({watches,bridges:[],now,filter:0,avatars:{'w:run':12}})[0];
 expect(data.active.map(r=>r.key)).toEqual(['w:run','w:ask']);expect(data.rest.map(r=>r.key)).toEqual(['w:complete']);expect(data.quiet.map(r=>r.key)).toEqual(['w:old']);
 expect(data.active[0]).toMatchObject({model:'GPT-6.2-Sol · high',avatar:'sprouts-07',preview:'原有内容 交付'});
});
it('native and PWA use the exact same row and actionable-to-do derivation',()=>{
 const watches=[watch('run','THINKING'),watch('failed','FAILED'),watch('ask','ACTION_REQUIRED')];
 const input={watches,bridges:[],activity:{},activityClock:now,now,isDismissed:()=>false,seen:()=>false};
 const pwa=conversationRows(input),native=nativeDirectory({...input,seen:[],filter:0})[0];
 expect([...native.active,...native.rest].map(r=>[r.key,r.state,r.tone,r.at])).toEqual(pwa.map(r=>[r.key,r.state,r.tone,r.at]));
 expect(native.todos.map(c=>[c.key,c.group,c.text,c.action])).toEqual(deriveTodoCards(input).map(c=>[c.key,c.group,c.text,c.action]));
});
it('keeps AGY live prompt/paused-watch truth and native deep-link filtering',()=>{
 const live={...watch('antigravity:live','RESULT_READY'),enabled:false,progress:{transportConnected:true,promptPending:true}} as CodexWatch;
 expect(nativeDirectory({watches:[live],now,filter:1})[0].active[0].state).toBe('执行中 · 监听已暂停');
 expect(nativeDirectory({watches:[watch('exact-id','RESULT_READY')],now,filter:0,query:'codex://threads/exact-id'})[0].rest).toHaveLength(1);
});
it('retains independently pending native questions and dismisses only the exact failed identity',()=>{
 const w=watch('ask','ACTION_REQUIRED');w.pending=[{kind:'QUESTION',generation:2,requestId:'one',revision:1,childId:null,canRespond:true,prompt:'请确认原问题',since:now},{kind:'QUESTION',generation:2,requestId:'two',revision:1,childId:null,canRespond:true,prompt:'另一个问题',since:now}];
 const view=nativeDirectory({watches:[w],now,filter:0})[0];expect(view.todos.map(c=>c.text)).toEqual(expect.arrayContaining(['请确认原问题','另一个问题']));
 expect(new Set(view.todos.map(c=>c.key)).size).toBe(2);
});
it('preserves rich table columns, local images, code examples and full text order',()=>{
 const text='交付\n\n|名称|文件|\n|---|---|\n|A|[查看](D:/a.md)|\n\n![原图](D:/picture.png)\n\n```md\n![示例](not-an-image)\n```\n尾部';
 const blocks=nativeMessageBlocks(text);expect(blocks.map(b=>b.type)).toEqual(['text','table','image','text']);
 expect(blocks[1].cells[1][1]).toContain('[查看](D:/a.md)');expect(blocks[2].source).toBe('D:/picture.png');expect(blocks[3].text).toContain('not-an-image');expect(blocks[3].text).toContain('尾部');
});
it('attaches a SENT receipt by exact native identity once and preserves UNKNOWN in chronological context',()=>{
 const w=watch('native','RESULT_READY');w.snapshot={state:'RESULT_READY',turnId:'t',itemId:'a',text:'完成'};
 const history=[{id:'u',turnId:'t',role:'user',text:'指令'},{id:'a',turnId:'t',role:'assistant',text:'完成'}];
 const receipt={id:'r',status:'SENT',text:'指令',nativeMessageId:'u',turnId:'t',mode:'SEND',createdAt:now,options:{attachments:[]}};
 const timeline=nativeTimeline({watch:w,replies:[receipt],publicMessages:[]},history,[]);
 expect(timeline).toHaveLength(2);expect(timeline[0].receipt?.id).toBe('r');
 const uncertain=nativeTimeline({watch:w,replies:[{...receipt,id:'uncertain',status:'UNKNOWN',nativeMessageId:null,turnId:null,text:'新指令'}]},history,['uncertain']);
 expect(uncertain.filter(m=>m.receipt?.status==='UNKNOWN')).toHaveLength(1);expect(uncertain.find(m=>m.receipt?.status==='UNKNOWN')?.text).toBe('新指令');
});

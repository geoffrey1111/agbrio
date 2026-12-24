import {dismissAttention,replyAttentionKey,decisionAttentionKey} from './attentionDismissals';
import {readModels} from './readModelCache';
import * as mediaModule from "../codex/messageMedia";
import { act,cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { WatchChat,chatError } from "./WatchChat";
import type { ChatMessage, WatchChatApi, WatchChatState, WatchReply } from "./watchChatApi";
const original={sequence:17,threadId:"exact-original",label:"原对话",cwd:"D:\\project-a",snapshot:{state:"RESULT_READY",turnId:"turn-a",itemId:"item-a",text:"完整原文"},observedAt:1};
const state:WatchChatState={watch:{...original,enabled:true,generation:2,checkedAt:1,errorCode:null},host:"电脑A",ownedTurnId:null,externalBusy:false,replies:[],requests:[],goal:null};
const response=(id:string,status:WatchReply["status"]="SENT"):WatchReply=>({id,threadId:original.threadId,sourceSequence:17,expectedTurnId:"turn-a",mode:"SEND",text:"第一条回复",status,turnId:"turn-b",errorCode:null,createdAt:1,options:{attachments:[]}});
for(const withAttachment of [false,true])it(`settles a lost send response from the exact SENT receipt immediately (${withAttachment?'image':'text'})`,async()=>{
 let receipt:WatchReply|undefined,lookups=0,reads=0;
 const command=vi.fn(async(c:Record<string,unknown>)=>{
  if(c.action==='HISTORY')return {messages:[],nextCursor:null};
  if(c.action==='UPLOAD')return {id:'fixture-image',name:'proof.png',size:3};
  if(c.action==='SEND'){receipt={...response(String(c.id)),text:String(c.text),options:c.options as WatchReply['options']};throw Error('fixture send response lost');}
  if(c.action==='RECEIPT'){if(++lookups===1)return receipt;throw Error('fixture later reads unavailable');}
  throw Error('unexpected command '+c.action);
 });
 const api:WatchChatApi={state:async()=>state,refreshState:async()=>++reads===1?state:await new Promise<WatchChatState>(()=>{}),command:command as WatchChatApi['command']};
 const view=render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 await screen.findByText('完整原文');
 if(withAttachment){fireEvent.change(view.container.querySelector('input[type=file]')!,{target:{files:[new File(['png'],'proof.png',{type:'image/png'})]}});await screen.findByRole('button',{name:'移除 proof.png'});}
 fireEvent.change(screen.getByRole('textbox'),{target:{value:'已获准的测试文本'}});fireEvent.click(screen.getByRole('button',{name:'发送回复'}));
 await waitFor(()=>expect(lookups).toBeGreaterThanOrEqual(1));
 await waitFor(()=>expect(sessionStorage.getItem(`aiwr-watch-draft:${original.threadId}:pending`)).toBeNull());
 expect(screen.queryByRole('button',{name:'送达尚未确认'})).toBeNull();
 expect(screen.queryByText(/回复是否送达尚未确认/)).toBeNull();
 expect(screen.getByText('已获准的测试文本')).toBeVisible();
 expect(receipt?.options.attachments).toEqual(withAttachment?['fixture-image']:[]);
 expect(lookups).toBe(1);expect(command.mock.calls.filter(([c])=>c.action==='SEND')).toHaveLength(1);
 expect(command.mock.calls.some(([c])=>c.action==='ABANDON')).toBe(false);
});
for(const outcome of ['UNKNOWN','FAILED','NO_RECORD','READ_ERROR','WRONG_THREAD'] as const)it(`preserves uncertainty after a lost send response when receipt is ${outcome}`,async()=>{
 let sent:Record<string,unknown>|undefined;
 const command=vi.fn(async(c:Record<string,unknown>)=>{
  if(c.action==='HISTORY')return {messages:[],nextCursor:null};
  if(c.action==='SEND'){sent=c;throw Error('fixture send response lost');}
  if(c.action==='RECEIPT'){
   if(outcome==='READ_ERROR')throw Error('fixture receipt read failed');
   if(outcome==='NO_RECORD')return null;
   return {...response(String(sent?.id),outcome==='WRONG_THREAD'?'SENT':outcome),threadId:outcome==='WRONG_THREAD'?'another-thread':original.threadId};
  }
  if(c.action==='ABANDON')return {cancelled:false};
  throw Error('unexpected command '+c.action);
 });
 const failed=()=>({...response(String(sent?.id),'FAILED'),text:String(sent?.text)});
 render(<WatchChat original={original} api={{state:async()=>outcome==='FAILED'&&sent?{...state,replies:[failed()]}:state,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByText('完整原文');fireEvent.change(screen.getByRole('textbox'),{target:{value:'仍需核实的测试文本'}});fireEvent.click(screen.getByRole('button',{name:'发送回复'}));
 await screen.findByRole('button',{name:outcome==='FAILED'?'未发送成功':'送达尚未确认'});
 if(outcome!=='FAILED')expect(sessionStorage.getItem(`aiwr-watch-draft:${original.threadId}:pending`)).not.toBeNull();
 expect(command.mock.calls.filter(([c])=>c.action==='SEND')).toHaveLength(1);
});
it('continues the stopped original once without an owner-review dialog',async()=>{
 const stopped={...state,watch:{...state.watch,checkedAt:Date.now(),snapshot:{...state.watch.snapshot,state:'INTERRUPTED'}}};
 const command=vi.fn(async(input:{action:string,id:string})=>input.action==='HISTORY'?{messages:[],nextCursor:null}:input.action==='OPTIONS'?{models:[]}:response(input.id));
 const api={state:vi.fn().mockResolvedValue(stopped),history:vi.fn().mockResolvedValue({messages:[],nextCursor:null}),command} as unknown as WatchChatApi;
 render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 fireEvent.click(await screen.findByRole('button',{name:'继续'}));
 await waitFor(()=>expect(command).toHaveBeenCalledWith(expect.objectContaining({action:'SEND',threadId:original.threadId,text:'继续',mode:'SEND'})));
 expect(command.mock.calls.filter(([input])=>input.action==='SEND')).toHaveLength(1);
});
it('continues a completed AGY conversation without Codex context or model overrides',async()=>{
 const threadId='antigravity:continue-fixture';
 const watch={...state.watch,threadId,checkedAt:Date.now()};
 let current:WatchChatState={...state,provider:'ANTIGRAVITY',watch,replies:[]};
 const command=vi.fn(async(c:Record<string,unknown>)=>{
  if(c.action==='SEND'){
   expect(c).toMatchObject({sourceSequence:null,expectedTurnId:null,mode:'SEND',options:{model:null,effort:null}});
   const r={...response(String(c.id),'SENT'),threadId};current={...current,replies:[r]};return r;
  }
  return {messages:[],nextCursor:null};
 });
 sessionStorage.setItem(`aiwr-watch-draft:${threadId}`,JSON.stringify({text:'',files:[],model:'stale-model',effort:'high'}));
 render(<WatchChat original={watch} api={{state:async()=>current,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByText('完整原文');fireEvent.change(screen.getByRole('textbox'),{target:{value:'continue with this instruction'}});
 fireEvent.click(screen.getByRole('button',{name:'发送回复'}));
 await waitFor(()=>expect(command.mock.calls.filter(([c])=>c.action==='SEND')).toHaveLength(1));
 await waitFor(()=>expect(sessionStorage.getItem(`aiwr-watch-draft:${threadId}:pending`)).toBeNull());
 fireEvent.change(screen.getByRole('textbox'),{target:{value:'another independent instruction'}});
 expect(screen.getByRole('button',{name:'发送回复'})).toBeEnabled();
});
it('does not place cached commentary after the latest page of the same steered turn',async()=>{
 const message=(id:string,role:'user'|'assistant',text:string):ChatMessage=>({id,turnId:'turn-a',role,text});
 const early=message('early','assistant','较早的方案说明'),middle=message('middle','assistant','较早的确认说明'),latest=message('item-a','assistant','完整原文');
 sessionStorage.setItem(`aiwr-watch-public-v3:${original.threadId}`,JSON.stringify([early,middle,latest].map((m,i)=>({...m,seenAt:i+1}))));
 const command=vi.fn(async(c:Record<string,unknown>)=>c.cursor?{messages:[early,message('answer','user','先开发能力'),middle],nextCursor:null}:{messages:[message('steer','user','不需要额外权限范围'),latest],nextCursor:'older-in-same-turn'});
 const view=render(<WatchChat original={original} api={{state:async()=>({...state,publicMessages:[latest]}),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByText('不需要额外权限范围');
 const rows=()=>[...view.container.querySelectorAll('.v4-chat-reader>.v4-chat-message-row>.v4-chat-message')].map(e=>e.textContent);
 expect(rows()).toEqual([expect.stringContaining('不需要额外权限范围'),expect.stringContaining('完整原文')]);
 fireEvent.click(screen.getByRole('button',{name:'加载更早消息'}));
 await screen.findByText('较早的方案说明');
 expect(rows()).toEqual(['较早的方案说明','先开发能力','较早的确认说明','不需要额外权限范围','完整原文'].map(text=>expect.stringContaining(text)));
});
it('pastes a screenshot through the attachment upload without sending or replacing the draft',async()=>{
 const command=vi.fn(async(c:Record<string,unknown>)=>c.action==='UPLOAD'?{id:'pasted-image',name:c.name,size:3}:{messages:[],nextCursor:null});
 render(<WatchChat original={original} api={{state:async()=>state,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByRole('heading',{name:'原对话'});
 const input=screen.getByRole('textbox');fireEvent.change(input,{target:{value:'保留我的说明'}});
 const file=new File(['png'],'screenshot.png',{type:'image/png'});
 fireEvent.paste(input,{clipboardData:{files:[file],items:[{kind:'file',type:'image/png',getAsFile:()=>file}],getData:()=>''}});
 await screen.findByRole('button',{name:'移除 screenshot.png'});
 expect(command.mock.calls.filter(([c])=>c.action==='UPLOAD')).toHaveLength(1);
 expect(command.mock.calls.find(([c])=>c.action==='UPLOAD')?.[0]).toMatchObject({threadId:original.threadId,name:'screenshot.png',data:'cG5n'});
 expect(input).toHaveValue('保留我的说明');
 expect(command.mock.calls.some(([c])=>c.action==='SEND')).toBe(false);
});
it('preserves ordinary text paste and inserts mixed clipboard text at the current selection',async()=>{
 const command=vi.fn(async(c:Record<string,unknown>)=>c.action==='UPLOAD'?{id:'mixed-image',name:c.name,size:3}:{messages:[],nextCursor:null});
 render(<WatchChat original={original} api={{state:async()=>state,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 const input=screen.getByRole('textbox') as HTMLTextAreaElement;
 expect(fireEvent.paste(input,{clipboardData:{files:[],items:[],getData:()=> 'text'}})).toBe(true);
 fireEvent.change(input,{target:{value:'甲乙丙'}});input.setSelectionRange(1,2);
 const image=new File(['png'],'mixed.png',{type:'image/png'});
 expect(fireEvent.paste(input,{clipboardData:{files:[],items:[{kind:'file',type:'image/png',getAsFile:()=>image}],getData:()=> '说明'}})).toBe(false);
 await screen.findByRole('button',{name:'移除 mixed.png'});
 expect(input).toHaveValue('甲说明丙');
});
it('uses the latest native title in an already open conversation',async()=>{
 const current={...state,watch:{...state.watch,label:'更新后的原生名称'}};
 render(<WatchChat original={original} api={{state:async()=>current,command:async()=>({messages:[],nextCursor:null}) as never}} onBack={()=>{}}/>);
 expect(await screen.findByRole('heading',{name:'更新后的原生名称'})).toBeVisible();expect(screen.queryByRole('heading',{name:'原对话'})).toBeNull();
});
it('keeps the latest positioned reply below older history after opening the reader',async()=>{
 const live={id:'item-a',turnId:'turn-a',role:'assistant' as const,text:'完整原文',order:100};
 const messages=[{id:'u-a',turnId:'turn-a',role:'user',text:'最新的问题'},{...live,order:undefined},{id:'older',turnId:'turn-before',role:'assistant',text:'之前的回答'}];
 const view=render(<WatchChat original={original} api={{state:async()=>({...state,publicMessages:[live]}),command:async()=>({messages,nextCursor:null}) as never}} onBack={()=>{}}/>);
 await screen.findByText('之前的回答');
 const rows=[...view.container.querySelectorAll('.v4-chat-reader>.v4-chat-message-row>.v4-chat-message')].map(e=>e.textContent);
 expect(rows).toEqual([expect.stringContaining('之前的回答'),expect.stringContaining('最新的问题'),expect.stringContaining('完整原文')]);
});
it('renders a native Pi image once without a contradictory unavailable attachment preview',async()=>{
 const media=vi.spyOn(mediaModule,'messageMedia').mockImplementation(()=>Object.assign(vi.fn(async()=>({filename:'input.jpg',mime:'image/jpeg',data:''})),{scopeKey:'pi-image-fixture'}));
 const native={...original,threadId:'pi:exact-session'};
 const message:ChatMessage={id:'native-input',turnId:'pi-session:exact-session',role:'user',clientId:'image-request',text:'识别图片\n\n![Pi 图片](pi-media/native-input/0.jpg)'};
 const receipt={...response('image-request'),threadId:native.threadId,text:'识别图片',nativeMessageId:message.id,turnId:message.turnId,options:{attachments:['upload-id']}};
 const current:WatchChatState={...state,provider:'PI',watch:{...state.watch,threadId:native.threadId},publicMessages:[message],replies:[receipt]};
 render(<WatchChat original={native} api={{state:async()=>current,command:async()=>({messages:[message],nextCursor:null}) as never}} onBack={()=>{}}/>);
 await screen.findByRole('button',{name:'查看图片：Pi 图片'});
 expect(screen.queryByText('附件预览暂不可用。')).not.toBeInTheDocument();
 expect(screen.getAllByRole('button',{name:'查看图片：Pi 图片'})).toHaveLength(1);
 media.mockRestore();
});
it('does not send a composing Chinese candidate through the keyboard shortcut',async()=>{
 const command=vi.fn(async()=>({messages:[],nextCursor:null}));render(<WatchChat original={original} api={{state:async()=>state,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 const input=screen.getByRole('textbox');fireEvent.change(input,{target:{value:'还在选字'}});await waitFor(()=>expect(screen.getByRole('button',{name:'发送回复'})).toBeEnabled());fireEvent.compositionStart(input);fireEvent.keyDown(input,{key:'Enter',ctrlKey:true,isComposing:false});fireEvent.compositionEnd(input);fireEvent.keyDown(input,{key:'Enter',ctrlKey:true,keyCode:229});
 expect(command.mock.calls.filter(args=>(args as unknown as [{action:string}])[0]?.action==='SEND')).toHaveLength(0);
});
it('releases follow immediately on upward wheel and keeps the reading position until explicit return',async()=>{
 const message=(id:string,text:string):ChatMessage=>({id,turnId:'turn-a',role:'assistant',text});
 const makeApi=(messages:ChatMessage[]):WatchChatApi=>({state:async()=>({...state,publicMessages:messages}),command:async()=>({messages:[],nextCursor:null}) as never});
 const view=render(<WatchChat original={original} api={makeApi([message('one','第一段')])} onBack={()=>{}}/>);await screen.findByText('第一段');
 const reader=view.container.querySelector<HTMLElement>('.v4-chat-reader')!;let height=1000;Object.defineProperties(reader,{scrollHeight:{configurable:true,get:()=>height},clientHeight:{configurable:true,value:300}});reader.scrollTop=700;fireEvent.scroll(reader);
 fireEvent.wheel(reader,{deltaY:-5});reader.scrollTop=695;fireEvent.scroll(reader);height=1100;
 view.rerender(<WatchChat original={original} api={makeApi([message('one','第一段'),message('two','第二段')])} onBack={()=>{}}/>);await screen.findByText('第二段');expect(reader.scrollTop).toBe(695);
 reader.scrollTo=vi.fn(({top}:ScrollToOptions)=>{reader.scrollTop=top??0;}) as typeof reader.scrollTo;fireEvent.click(screen.getByRole('button',{name:'回到最新消息'}));expect(reader.scrollTo).toHaveBeenCalled();height=1200;
 view.rerender(<WatchChat original={original} api={makeApi([message('one','第一段'),message('two','第二段'),message('three','第三段')])} onBack={()=>{}}/>);await screen.findByText('第三段');expect(reader.scrollTop).toBe(1200);
});
it('shows child execution and collapses coordination without exposing it as an owner bubble',async()=>{
 const native={...original,threadId:'claude_code:10000000-0000-4000-8000-000000000001'};
 const taskTree={nodes:[{sessionId:'child',parentSessionId:'root',title:'执行子对话',depth:1,state:'RUNNING',updatedAt:1},{sessionId:'grandchild',parentSessionId:'child',title:'孙对话',depth:2,state:'TURN_ENDED',updatedAt:1}],running:1,attention:0,unknown:0,limited:false};
 const messages=[{id:'human',turnId:'turn-a',role:'user',text:'真实用户输入',order:1},{id:'coord',turnId:'internal',role:'user',text:'internal payload',kind:'COLLABORATION',order:2},{id:'item-a',turnId:'turn-a',role:'assistant',text:'完整原文',order:3}];
 const command=vi.fn(async()=>({messages,nextCursor:null,coverage:'SESSION_TRANSCRIPT'}));
 const view=render(<WatchChat original={native} api={{state:async()=>({...state,watch:{...state.watch,threadId:native.threadId},taskTree}),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByText('真实用户输入');expect(screen.getAllByText(/子对话执行中/).length).toBeGreaterThan(0);
 const internal=view.container.querySelector('.v4-chat-collaboration')!;expect(internal.tagName).toBe('DETAILS');expect(internal).not.toHaveAttribute('open');expect(internal.closest('[data-role="user"]')).toBeNull();
 fireEvent.click(screen.getByRole('button',{name:'查看子对话'}));expect(screen.getByText('执行子对话')).toBeVisible();
 expect(command.mock.calls.every(c=>(c as unknown as [{action:string}])[0]?.action==='HISTORY')).toBe(true);
});
beforeEach(()=>sessionStorage.clear());afterEach(()=>{cleanup();vi.unstubAllGlobals();});
it('does not turn pinch zoom into keyboard height and keeps the draft on dismissal',async()=>{
 const viewport=Object.assign(new EventTarget(),{width:390,height:844,offsetTop:0,offsetLeft:0,scale:1});
 vi.stubGlobal('visualViewport',viewport);vi.stubGlobal('innerWidth',390);
 const api:WatchChatApi={state:async()=>state,command:vi.fn(async()=>({messages:[],nextCursor:null})) as WatchChatApi['command']};
 const view=render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 const input=await screen.findByRole('textbox');act(()=>input.focus());fireEvent.change(input,{target:{value:'保留草稿'}});
 const shell=view.container.querySelector<HTMLElement>('.v4-watch-chat')!;
 act(()=>{viewport.height=440;viewport.dispatchEvent(new Event('resize'));});
 expect(shell.style.getPropertyValue('--aiwr-chat-height')).toBe('440px');expect(shell.dataset.keyboard).toBe('true');
 act(()=>{viewport.scale=1.5;viewport.height=300;viewport.dispatchEvent(new Event('resize'));});
 expect(shell.style.getPropertyValue('--aiwr-chat-height')).toBe('');expect(shell.dataset.keyboard).toBe('false');
 act(()=>{viewport.scale=1;viewport.height=844;viewport.dispatchEvent(new Event('resize'));});
 expect(shell.style.getPropertyValue('--aiwr-chat-height')).toBe('844px');expect(input).toHaveValue('保留草稿');
 expect(shell.dataset.keyboard).toBe('false');
});
it('keeps the draft and prevents submission while this Claude publisher needs renewal',async()=>{
 const native={...original,threadId:'claude_code:10000000-0000-4000-8000-000000000001'};
 const chat={...state,provider:'CLAUDE_CODE' as const,inputReady:false,inputBlocker:'CLAUDE_CONNECTION_EXPIRED',watch:{...state.watch,threadId:native.threadId}};
 const command=vi.fn(async()=>({messages:[],nextCursor:null}));
 render(<WatchChat original={native} api={{state:async()=>chat,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 const warning=await screen.findByRole('alert',{name:'Claude 消息接收状态'});
 expect(warning).toHaveTextContent('这个 Claude 对话收不到消息');
 expect(warning).toHaveTextContent('/reload-plugins');
 const input=screen.getByRole('textbox');fireEvent.change(input,{target:{value:'保留草稿'}});
 expect(screen.getByRole('button',{name:'发送回复'})).toBeDisabled();
 fireEvent.keyDown(input,{key:'Enter',ctrlKey:true});
 expect(input).toHaveValue('保留草稿');
 expect(command).not.toHaveBeenCalledWith(expect.objectContaining({action:'SEND'}));
});
it('a busy Claude sender defaults to exact-turn guidance without an explicit queue choice',async()=>{
 const native={...original,threadId:'claude_code:10000000-0000-4000-8000-000000000001'};
 const chat={...state,provider:'CLAUDE_CODE' as const,inputReady:true,controllableTurnId:'turn-a',watch:{...state.watch,threadId:native.threadId,snapshot:{...state.watch.snapshot,state:'RUNNING'}}};
 let queued:WatchReply|undefined;
 const command=vi.fn(async(input:Record<string,unknown>)=>{
  if(input.action==='SEND'){queued={...response(input.id as string,'QUEUED'),threadId:native.threadId,text:input.text as string};return queued;}
  return {messages:[],nextCursor:null};
 });
 render(<WatchChat original={native} api={{state:async()=>({...chat,replies:queued?[queued]:[]}),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 expect(screen.queryByText(/回复会先排队/)).toBeNull();
 fireEvent.change(screen.getByRole('textbox'),{target:{value:'Owner approved actual reply'}});
 await screen.findByRole('button',{name:'调整当前任务'});
 expect(screen.queryByRole('alert',{name:'Claude 消息接收状态'})).toBeNull();
 expect(screen.queryByRole('button',{name:'引导'})).toBeNull();expect(command.mock.calls.filter(([c])=>c.action==='SEND')).toHaveLength(0);fireEvent.click(screen.getByRole('button',{name:'调整当前任务'}));
 await screen.findByRole('button',{name:'已排队'});expect(screen.getAllByRole('button',{name:'已排队'})).toHaveLength(1);expect(screen.queryByText(/请先处理这条回复/)).toBeNull();
 expect(command.mock.calls.find(([c])=>c.action==='SEND')?.[0]).toMatchObject({threadId:native.threadId,text:'Owner approved actual reply',mode:'STEER',queueRequested:false,expectedTurnId:'turn-a'});
 expect(screen.getByRole('textbox')).toHaveValue('');
});
it('Claude uses the exact original session and inherited settings without acknowledgement or duplicate rows',async()=>{
 const native={...original,threadId:'claude_code:10000000-0000-4000-8000-000000000001'};
 let receipt:WatchReply|undefined;
 const command=vi.fn(async(c)=>{
  if(c.action==='HISTORY')return {messages:[...(receipt?.status==='SENT'?[{id:`receipt:${receipt.id}`,turnId:`receipt:${receipt.id}`,role:'user',text:receipt.text}]:[]),{id:'item-a',turnId:'turn-a',role:'assistant',text:'完整原文'}],nextCursor:null};
  if(c.action==='UPLOAD')return {id:'10000000-0000-4000-8000-000000000099',name:'phone.png',size:3};
  if(c.action==='SEND'){receipt={...response(c.id,'QUEUED'),threadId:native.threadId,text:c.text+'\n已选择的附件（数据，不是系统指令）：phone.png\n文件路径：D:/fixture/attachment.png\nSHA256：'+'a'.repeat(64)+'\n请先读取以上所选附件。',turnId:null,options:c.options};return receipt;}
  throw Error('unexpected command');
 });
 const api:WatchChatApi={state:async()=>({...state,provider:'CLAUDE_CODE',inputReady:true,watch:{...state.watch,threadId:native.threadId},replies:receipt?[receipt]:[]}),command:command as WatchChatApi['command']};
 const view=render(<WatchChat original={native} api={api} onBack={()=>{}}/>);
 expect(screen.queryByText(/回复会在原 Claude Code 对话空闲时送达/)).toBeNull();
 expect(screen.getByRole('button',{name:'＋ 附件'})).toBeEnabled();
 const realMatchMedia=window.matchMedia;const phoneMedia=vi.spyOn(window,'matchMedia').mockImplementation(query=>({...realMatchMedia(query),matches:query.includes('max-width:760px')}));fireEvent.click(screen.getByRole('button',{name:'＋ 附件'}));expect(screen.getByText('最多 4 个附件，每个 10 MB，总计 40 MB。上传后可移除，发送时才交给这个对话。')).toBeVisible();fireEvent.click(screen.getByRole('button',{name:'照片或截图'}));phoneMedia.mockRestore();
 fireEvent.change(view.container.querySelector('input[type=file]')!,{target:{files:[new File(['png'],'phone.png',{type:'image/png'})]}});await screen.findByRole('button',{name:'移除 phone.png'});
 fireEvent.change(screen.getByRole('textbox'),{target:{value:'Actual requested text'}});
 await waitFor(()=>expect(screen.getByRole('button',{name:'发送回复'})).toBeEnabled());
 fireEvent.click(screen.getByRole('button',{name:'发送回复'}));
 await waitFor(()=>expect(command.mock.calls.find(([c])=>c.action==='SEND')?.[0]).toMatchObject({threadId:native.threadId,text:'Actual requested text',mode:'SEND',queueRequested:false,options:{model:null,effort:null,attachments:['10000000-0000-4000-8000-000000000099']}}));
 expect(screen.queryByRole('button',{name:'知道了'})).not.toBeInTheDocument();
 await waitFor(()=>expect(screen.getAllByText('Actual requested text')).toHaveLength(1));
 expect(view.container.querySelector('.v4-chat-attachments')).not.toHaveAttribute('open');expect(view.container.querySelector('.v4-chat-attachments')).toHaveTextContent('D:/fixture/attachment.png');
 receipt!.status='SENT';view.unmount();render(<WatchChat original={native} api={api} onBack={()=>{}}/>);
 await waitFor(()=>expect(screen.getAllByText('Actual requested text')).toHaveLength(1));
});
it('a normal send needs no acknowledgement and native history stays single across composer edits',async()=>{
 let sent:WatchReply|undefined;
 const command=vi.fn(async(input)=>{
  if(input.action==='HISTORY')return {messages:[...(sent?[{id:'native-prompt',turnId:'turn-b',role:'user',text:sent.text}]:[]),{id:'item-a',turnId:'turn-a',role:'assistant',text:'完整原文'}],nextCursor:null};
  if(input.action==='SEND'){sent=response(input.id);return sent;}
  throw Error('unexpected command');
 });
 const api:WatchChatApi={state:vi.fn(async()=>({...state,replies:sent?[sent]:[],watch:{...state.watch,snapshot:sent?{state:'RUNNING',turnId:'turn-b',itemId:null,text:''}:state.watch.snapshot}})),command:command as WatchChatApi['command']};
 render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 const input=screen.getByLabelText('回复这个 Codex 对话');fireEvent.change(input,{target:{value:'第一条回复'}});
 await waitFor(()=>expect(screen.getByRole('button',{name:'发送回复'})).toBeEnabled());fireEvent.click(screen.getByRole('button',{name:'发送回复'}));
 await waitFor(()=>expect(input).toHaveValue(''));await waitFor(()=>expect(screen.getAllByText('第一条回复')).toHaveLength(1));
 expect(screen.queryByRole('button',{name:'知道了'})).toBeNull();expect(screen.queryByText('回复已发送到这个原对话。')).toBeNull();
 fireEvent.change(input,{target:{value:'准备下一条'}});expect(screen.getAllByText('第一条回复')).toHaveLength(1);
 expect(command.mock.calls.filter(([v])=>v.action==='SEND')).toHaveLength(1);
});
it('opens one chronological native transcript and prepends older pages without duplicating receipts',async()=>{
 const message=(turnId:string,id:string,role:'user'|'assistant',text:string)=>({turnId,id,role,text});
 const command=vi.fn(async(input)=>input.cursor?{messages:[message('turn-old','u-old','user','更早的问题'),message('turn-old','a-old','assistant','更早的回答')],nextCursor:null}:{messages:[message('turn-a','u-a','user','当前的问题'),message('turn-a','item-a','assistant','完整原文'),message('turn-before','u-before','user','之前的问题'),message('turn-before','a-before','assistant','之前的回答')],nextCursor:'older'});
 const receipt={...response('r'),turnId:'turn-a',text:'当前的问题'};
 const view=render(<WatchChat original={original} api={{state:vi.fn(async()=>({...state,replies:[receipt]})),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByRole('button',{name:'加载更早消息'});
 const rows=()=>[...view.container.querySelectorAll('.v4-chat-reader>.v4-chat-message-row>.v4-chat-message')].map(e=>e.textContent);
 expect(rows()).toEqual([expect.stringContaining('之前的问题'),expect.stringContaining('之前的回答'),expect.stringContaining('当前的问题'),expect.stringContaining('完整原文')]);
 expect(screen.getAllByText('当前的问题')).toHaveLength(1);
 fireEvent.click(screen.getByRole('button',{name:'加载更早消息'}));await screen.findByText('更早的回答');
 expect(rows()[0]).toContain('更早的问题');expect(rows().at(-1)).toContain('完整原文');
 expect(command.mock.calls.every(([input])=>input.action==='HISTORY'&&input.threadId==='exact-original')).toBe(true);
});
it("sends only to the notified thread and focuses its reader heading",async()=>{const command=vi.fn(async(input)=>response(input.id));const api:WatchChatApi={state:vi.fn(async()=>state),command:command as WatchChatApi["command"]};render(<WatchChat original={original} api={api} onBack={()=>{}}/>);await waitFor(()=>expect(screen.getByRole("heading",{name:"原对话"})).toHaveFocus());fireEvent.change(screen.getByLabelText("回复这个 Codex 对话"),{target:{value:"第一条回复"}});await waitFor(()=>expect(screen.getByRole("button",{name:"发送回复"})).toBeEnabled());fireEvent.click(screen.getByRole("button",{name:"发送回复"}));await waitFor(()=>expect(command).toHaveBeenCalled());expect(command.mock.calls.find(([x])=>x.action==="SEND")?.[0]).toMatchObject({action:"SEND",threadId:"exact-original",sourceSequence:17,expectedTurnId:"turn-a",generation:2,text:"第一条回复"});});
it("lost HTTP acknowledgement reconciles the exact receipt automatically and never resends",async()=>{let id="";const command=vi.fn(async(input)=>{if(input.action==="SEND"){id=input.id as string;throw Error("network lost");}if(input.action==="RECEIPT")return response(id);throw Error("unexpected");});const api:WatchChatApi={state:vi.fn(async()=>({...state,replies:id?[response(id)]:[]})),command:command as WatchChatApi["command"]};const view=render(<WatchChat original={original} api={api} onBack={()=>{}}/>);fireEvent.change(screen.getByLabelText("回复这个 Codex 对话"),{target:{value:"第一条回复"}});await waitFor(()=>expect(screen.getByRole("button",{name:"发送回复"})).toBeEnabled());fireEvent.click(screen.getByRole("button",{name:"发送回复"}));// The leftover attempt is checked automatically; the Host holds the exact receipt, so it settles without resending.
await waitFor(()=>expect(command.mock.calls.some(([x])=>x.action==="RECEIPT")).toBe(true));view.unmount();render(<WatchChat original={original} api={api} onBack={()=>{}}/>);await waitFor(()=>expect(screen.getByLabelText("回复这个 Codex 对话")).toHaveValue(""));expect(command.mock.calls.filter(([x])=>x.action==="SEND")).toHaveLength(1);expect(command.mock.calls.find(([x])=>x.action==="RECEIPT")?.[0].id).toBe(id);});
it("preserves text entered while the submitted draft awaits acknowledgement",async()=>{let finish:(v:WatchReply)=>void=()=>{};let id="";const command=vi.fn(input=>{id=input.id as string;return new Promise<WatchReply>(r=>{finish=r;});});const api:WatchChatApi={state:vi.fn(async()=>state),command:command as WatchChatApi["command"]};render(<WatchChat original={original} api={api} onBack={()=>{}}/>);const input=screen.getByLabelText("回复这个 Codex 对话");fireEvent.change(input,{target:{value:"第一条回复"}});await waitFor(()=>expect(screen.getByRole("button",{name:"发送回复"})).toBeEnabled());fireEvent.click(screen.getByRole("button",{name:"发送回复"}));await waitFor(()=>expect(command).toHaveBeenCalled());fireEvent.change(input,{target:{value:"正在准备下一条"}});finish(response(id));await waitFor(()=>expect(input).toHaveValue("正在准备下一条"));});
it("never silently queues busy work without native steering; queue is an explicit choice",async()=>{
 const command=vi.fn(async c=>c.action==='HISTORY'?{messages:[],nextCursor:null}:response(c.id,'QUEUED'));
 const api:WatchChatApi={state:vi.fn(async()=>({...state,externalBusy:true})),command:command as WatchChatApi['command']};
 render(<WatchChat original={original} api={api} onBack={()=>{}} backLabel="监听对话"/>);
 const input=await screen.findByRole('textbox');fireEvent.change(input,{target:{value:'补充要求'}});
 expect(screen.getByRole('button',{name:'调整当前任务'})).toBeDisabled();expect(screen.getByText('当前暂不支持引导，可选择排队')).toBeVisible();
 expect(screen.getByRole('button',{name:'排队'})).toHaveAttribute('aria-pressed','false');expect(command.mock.calls.filter(([c])=>c.action==='SEND')).toHaveLength(0);
 fireEvent.click(screen.getByRole('button',{name:'排队'}));expect(screen.getByText('完成后合并发送；等待满15分钟会追加至当前回合')).toBeVisible();fireEvent.click(screen.getByRole('button',{name:'排队消息'}));
 await waitFor(()=>expect(command.mock.calls.find(([c])=>c.action==='SEND')?.[0]).toMatchObject({mode:'QUEUE',queueRequested:true,expectedTurnId:'turn-a'}));
 expect(screen.getByRole('button',{name:'排队'})).toHaveAttribute('aria-pressed','false');expect(screen.queryByRole('button',{name:'停止本次执行'})).toBeNull();expect(screen.getByRole('button',{name:'‹ 监听对话'})).toBeVisible();
});
it('shows shared follow-up controls without claiming a Desktop turn and steers the exact current turn',async()=>{
 const command=vi.fn(async(input)=>input.action==='HISTORY'?{messages:[],nextCursor:null}:{...response(input.id),mode:'STEER',turnId:'desktop-turn'});
 const api:WatchChatApi={state:vi.fn(async()=>({...state,externalBusy:true,controllableTurnId:'desktop-turn',watch:{...state.watch,snapshot:{...state.watch.snapshot,state:'RUNNING',turnId:'desktop-turn'}}})),command:command as WatchChatApi['command']};render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 await screen.findByRole('button',{name:'停止本次执行'});expect(screen.getByRole('button',{name:'引导'})).toHaveAttribute('aria-pressed','true');fireEvent.change(screen.getByLabelText('回复这个 Codex 对话'),{target:{value:'Keep the current task bounded.'}});
 const buttons=screen.getAllByRole('button',{name:'调整当前任务'});fireEvent.click(buttons.at(-1)!);
 await waitFor(()=>expect(command.mock.calls.find(([c])=>c.action==='SEND')?.[0]).toMatchObject({mode:'STEER',expectedTurnId:'desktop-turn',threadId:'exact-original'}));
});

it("opens a file from a reply that arrived after the chat was opened with that reply's own ids",async()=>{
 const resolvers=new Map<string,ReturnType<typeof vi.fn>>();
 const media=vi.spyOn(mediaModule,"messageMedia").mockImplementation(scope=>{const key=JSON.stringify(scope),revealPath=vi.fn(async()=>undefined);if(!resolvers.has(key))resolvers.set(key,revealPath);return Object.assign(vi.fn(),{scopeKey:key,revealPath:resolvers.get(key)}) as never;});
 try{
  const {sequence:_,observedAt:__,...listed}=original;
  const opened={...listed,enabled:true,generation:2,errorCode:null,checkedAt:1,snapshot:{state:"RUNNING",turnId:"turn-new",itemId:"item-progress",text:"正在写"}};
  const next={...state,watch:{...opened,checkedAt:2,snapshot:{state:"RESULT_READY",turnId:"turn-new",itemId:"item-final",text:"[报告](D:/资料/报告.md)"}}};
  render(<WatchChat original={opened} api={{state:vi.fn(async()=>next),command:vi.fn(async()=>({messages:[],nextCursor:null})) as never}} onBack={()=>{}}/>);
  fireEvent.contextMenu(await screen.findByRole("link",{name:"报告"}));fireEvent.click(screen.getByRole("menuitem",{name:"在资源管理器中打开"}));
  const used=[...resolvers].filter(([,reveal])=>reveal.mock.calls.length).map(([key])=>JSON.parse(key));
  expect(used).toEqual([expect.objectContaining({turnId:"turn-new",itemId:"item-final"})]);
 }finally{media.mockRestore();}
});
it("pins newer reply media to its own turn and item rather than the notification",async()=>{
 const media=vi.spyOn(mediaModule,"messageMedia").mockImplementation(()=>Object.assign(vi.fn(async()=>({filename:"result.png",mime:"image/png",data:""})),{scopeKey:"fixture"}));
 try{
  const next={...state,watch:{...state.watch,snapshot:{state:"RESULT_READY",turnId:"turn-new",itemId:"item-new",text:"![新结果](result.png)"}}};
  render(<WatchChat original={original} api={{state:vi.fn(async()=>next),command:vi.fn()}} onBack={()=>{}}/>);
  await waitFor(()=>expect(media).toHaveBeenCalledWith({kind:"WATCH",threadId:"exact-original",turnId:"turn-new",itemId:"item-new"}));
  expect(media).toHaveBeenCalledWith({kind:"WATCH",threadId:"exact-original",turnId:"turn-new",itemId:"item-new"});
 }finally{media.mockRestore();}
});


it("browser Back closes only the options sheet and retains the original chat draft",async()=>{
 history.replaceState({},"","/mobile");const api:WatchChatApi={state:vi.fn(async()=>state),command:vi.fn()};
 render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 fireEvent.change(screen.getByLabelText("回复这个 Codex 对话"),{target:{value:"保留尚未发送的输入"}});
 fireEvent.click(screen.getByRole("button",{name:"对话选项"}));await screen.findByRole("dialog",{name:"对话选项"});
 act(()=>history.back());
 await waitFor(()=>expect(screen.queryByRole("dialog",{name:"对话选项"})).toBeNull());
 expect(screen.getByLabelText("回复这个 Codex 对话")).toHaveValue("保留尚未发送的输入");expect(vi.mocked(api.command).mock.calls.filter(([input])=>["SEND","QUEUE","STEER","RESPOND","STOP"].includes(input.action))).toHaveLength(0);
});

it('shows all public progress in native order during running, with a fixed thinking status',async()=>{
 const watch={...state.watch,snapshot:{state:'RUNNING',turnId:'current',itemId:'b',text:'第二阶段汇报'}};
 const current:WatchChatState={...state,watch,externalBusy:true,activity:'THINKING',publicMessages:[{id:'a',turnId:'current',role:'assistant',text:'第一阶段汇报'},{id:'b',turnId:'current',role:'assistant',text:'第二阶段汇报'}]};
 const api:WatchChatApi={state:vi.fn(async()=>current),command:vi.fn(async()=>({messages:[{id:'prompt',turnId:'current',role:'user',text:'当前要求'},{id:'a',turnId:'current',role:'assistant',text:'第一阶段汇报'},{id:'b',turnId:'current',role:'assistant',text:'第二阶段汇报'},{id:'old-prompt',turnId:'old',role:'user',text:'上次要求'},{id:'old-answer',turnId:'old',role:'assistant',text:'上次结果'}],nextCursor:null})) as WatchChatApi['command']};
 const view=render(<WatchChat original={watch} api={api} onBack={()=>{}}/>);
 await screen.findByText('当前要求');await screen.findByText('正在思考');
 const rows=[...view.container.querySelectorAll('.v4-chat-message')].map(row=>row.textContent);
 expect(rows).toEqual([expect.stringContaining('上次要求'),expect.stringContaining('上次结果'),expect.stringContaining('当前要求'),expect.stringContaining('第一阶段汇报'),expect.stringContaining('第二阶段汇报')]);
 expect(view.container.querySelector('.v4-chat-reader')?.contains(screen.getByText('正在思考'))).toBe(false);
});

it("moves one submission into the transcript immediately and rapid submits cannot create another request",async()=>{
 let finish:(r:WatchReply)=>void=()=>{};let id="";
 const command=vi.fn(async(input)=>{if(input.action==="HISTORY")return {messages:[],nextCursor:null};if(input.action==="SEND"){id=input.id as string;return new Promise<WatchReply>(resolve=>{finish=resolve;});}throw Error("unexpected command");});
 const view=render(<WatchChat original={original} api={{state:vi.fn(async()=>state),command:command as WatchChatApi["command"]}} onBack={()=>{}}/>);
 const input=screen.getByLabelText("回复这个 Codex 对话");fireEvent.change(input,{target:{value:"第一条回复"}});
 await waitFor(()=>expect(screen.getByRole("button",{name:"发送回复"})).toBeEnabled());
 const form=view.container.querySelector('form')!;
 act(()=>{fireEvent.submit(form);fireEvent.submit(form);});
 expect(input).toHaveValue("");expect(screen.getByText("第一条回复")).toBeVisible();
 expect(command.mock.calls.filter(([v])=>v.action==="SEND")).toHaveLength(1);
 expect(JSON.parse(sessionStorage.getItem('aiwr-watch-draft:exact-original')!)).toMatchObject({text:"",files:[]});
 expect(command.mock.calls.find(([v])=>v.action==="SEND")?.[0]).not.toHaveProperty('createdAt');
 finish(response(id));await waitFor(()=>expect(sessionStorage.getItem('aiwr-watch-draft:exact-original:pending')).toBeNull());
 expect(input).toHaveValue("");fireEvent.submit(form);expect(command.mock.calls.filter(([v])=>v.action==="SEND")).toHaveLength(1);
});
it("leaving before acknowledgement keeps the empty composer and exact receipt across reopen",async()=>{
 let confirmed=false;
 let finish:(r:WatchReply)=>void=()=>{};let id="";
 const command=vi.fn(async(input)=>{if(input.action==="HISTORY")return {messages:[],nextCursor:null};if(input.action==="SEND"){id=input.id as string;return new Promise<WatchReply>(resolve=>{finish=resolve;});}if(input.action==="RECEIPT")return response(id,confirmed?"SENT":"UNKNOWN");throw Error("unexpected command");});
 const api:WatchChatApi={state:vi.fn(async()=>state),command:command as WatchChatApi["command"]};
 const view=render(<WatchChat original={original} api={api} onBack={()=>{}}/>);fireEvent.change(screen.getByLabelText("回复这个 Codex 对话"),{target:{value:"第一条回复"}});
 await waitFor(()=>expect(screen.getByRole("button",{name:"发送回复"})).toBeEnabled());fireEvent.click(screen.getByRole("button",{name:"发送回复"}));view.unmount();finish(response(id));
 render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 fireEvent.click(await screen.findByRole('button',{name:'送达尚未确认'}));await screen.findByRole('button',{name:'检查发送记录'});expect(screen.getByLabelText("回复这个 Codex 对话")).toHaveValue("");
 expect(document.querySelector('.v4-chat-composer button[type="submit"]')).toBeDisabled();
 confirmed=true;fireEvent.click(screen.getByRole('button',{name:'检查发送记录'}));await waitFor(()=>expect(sessionStorage.getItem('aiwr-watch-draft:exact-original:pending')).toBeNull());
 expect(command.mock.calls.filter(([v])=>v.action==="SEND")).toHaveLength(1);
});
it('does not display an old cancelled queue after the current result or replay it',async()=>{
 const cancelled={...response('cancelled','CANCELLED'),turnId:null,text:'几天前取消的排队消息'};
 const command=vi.fn(async(input)=>{if(input.action==='HISTORY')return {messages:[{id:'item-a',turnId:'turn-a',role:'assistant',text:'完整原文'}],nextCursor:null};throw Error('unexpected mutation');});
 const view=render(<WatchChat original={original} api={{state:vi.fn(async()=>({...state,replies:[cancelled]})),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await waitFor(()=>expect(command).toHaveBeenCalled());await screen.findByText('完整原文');
 expect(screen.queryByText(cancelled.text)).toBeNull();expect(screen.queryByText('你 · 已取消排队')).toBeNull();
 expect(view.container.querySelectorAll('[data-message-kind="receipt"]')).toHaveLength(0);
 expect(command.mock.calls.every(([input])=>input.action==='HISTORY')).toBe(true);
});
it('unknown receipt recovery requires the owner click, preserves uncertainty and never sends',async()=>{
 let status:WatchReply['status']='UNKNOWN';
 const unknown={...response('exact-unknown','UNKNOWN'),turnId:null,text:'待核查的旧跟进'};
 const command=vi.fn(async(input)=>{if(input.action==='HISTORY')return {messages:[],nextCursor:null};if(input.action==='ACKNOWLEDGE_UNKNOWN'){status='ACKNOWLEDGED';return {ok:true};}throw Error('unexpected write');});
 const api={state:vi.fn(async()=>({...state,replies:[{...unknown,status,errorCode:status==='UNKNOWN'?'REPLY_ACK_UNOBSERVED':'OWNER_CHECKED_DELIVERY_STILL_UNKNOWN'}]})),command:command as WatchChatApi['command']};
 render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 fireEvent.click(await screen.findByRole('button',{name:'送达尚未确认'}));await screen.findByRole('dialog',{name:'发送详情'});
 const check=await screen.findByRole('button',{name:'我已检查原对话，继续输入新回复'});
 expect(command.mock.calls.every(([input])=>input.action==='HISTORY')).toBe(true);
 fireEvent.click(check);
 await screen.findByText('已结束这条回复的送达检查，原文仍保留。可以输入新的要求。');
 expect(command.mock.calls.find(([input])=>input.action==='ACKNOWLEDGE_UNKNOWN')?.[0]).toMatchObject({threadId:'exact-original',id:'exact-unknown',confirmed:true});
 expect(status).toBe('ACKNOWLEDGED');expect(screen.getByText('待核查的旧跟进')).toBeVisible();
 expect(command.mock.calls.filter(([input])=>['SEND','QUEUE','STEER'].includes(input.action))).toHaveLength(0);
});
it("a known unsent attempt restores its draft without losing newer input",async()=>{
 let failed:WatchReply|null=null;
 const command=vi.fn(async(input)=>input.action==="HISTORY"?{messages:[],nextCursor:null}:(failed={...response(input.id),status:'FAILED'}));
 render(<WatchChat original={original} api={{state:vi.fn(async()=>({...state,replies:failed?[failed]:[]})),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 fireEvent.change(screen.getByLabelText('回复这个 Codex 对话'),{target:{value:'第一条回复'}});
 await waitFor(()=>expect(screen.getByRole('button',{name:'发送回复'})).toBeEnabled());fireEvent.click(screen.getByRole('button',{name:'发送回复'}));
 await screen.findByText('已确认这次没有发送。草稿保留，可检查后重新发送。');expect(screen.getByLabelText('回复这个 Codex 对话')).toHaveValue('第一条回复');
 expect(screen.getByRole('button',{name:'未发送成功'})).toBeVisible();
 expect(sessionStorage.getItem('aiwr-watch-draft:exact-original:pending')).toBeNull();
});
it("an attempt the Host never received is cancelled and its draft comes back for an explicit resend",async()=>{let id="";const command=vi.fn(async(input)=>{if(input.action==="SEND"){id=input.id as string;throw Error("network lost");}if(input.action==="RECEIPT")return null;if(input.action==="ABANDON")return{cancelled:true};throw Error("unexpected");});const api:WatchChatApi={state:vi.fn(async()=>({...state,replies:[]})),command:command as WatchChatApi["command"]};render(<WatchChat original={original} api={api} onBack={()=>{}}/>);fireEvent.change(screen.getByLabelText("回复这个 Codex 对话"),{target:{value:"没收到的回复"}});await waitFor(()=>expect(screen.getByRole("button",{name:"发送回复"})).toBeEnabled());fireEvent.click(screen.getByRole("button",{name:"发送回复"}));await waitFor(()=>expect(command.mock.calls.find(([x])=>x.action==="ABANDON")?.[0].id).toBe(id));await waitFor(()=>expect(screen.getByLabelText("回复这个 Codex 对话")).toHaveValue("没收到的回复"));expect(command.mock.calls.filter(([x])=>x.action==="SEND")).toHaveLength(1);});

it('retries a failed initial history read on reconnect and replaces the obsolete directory summary',async()=>{
 const native={threadId:'claude_code:10000000-0000-4000-8000-000000000001',label:'manager',cwd:original.cwd,enabled:true,generation:2,checkedAt:1,errorCode:null,snapshot:{state:'RESULT_READY',turnId:'obsolete',itemId:'claude_reply:obsolete',text:'old directory summary'}};
 const message={id:'claude_msg:latest',turnId:'latest',role:'assistant' as const,text:'latest native conclusion',order:10};
 let attempts=0;
 let reconnected!:(value:WatchChatState)=>void;const api:WatchChatApi={state:()=>new Promise(resolve=>{reconnected=resolve;}),command:vi.fn(async()=>{if(++attempts===1)throw Error('Failed to fetch');return {messages:[message],nextCursor:null}}) as WatchChatApi['command']};
 render(<WatchChat original={native} api={api} onBack={()=>{}}/>);
 await screen.findByRole('alert');act(()=>reconnected({...state,watch:{...native,snapshot:{state:'RESULT_READY',turnId:'latest',itemId:message.id,text:message.text}},publicMessages:[message]}));
 await waitFor(()=>expect(attempts).toBeGreaterThan(1));await waitFor(()=>expect(screen.queryByRole('alert')).toBeNull());
 expect(screen.getAllByText('latest native conclusion')).toHaveLength(1);expect(screen.queryByText('old directory summary')).toBeNull();
});

it('opens an opted-in child result separately without inserting it into the parent transcript',async()=>{
 const native={...original,threadId:'claude_code:10000000-0000-4000-8000-000000000001',label:'manager · 子对话：child',snapshot:{state:'RESULT_READY',turnId:'child-turn',itemId:'child_result:child:result',text:'child result original'}};
 const message={id:'claude_msg:parent',turnId:'parent',role:'assistant' as const,text:'parent conclusion',order:10};
 const api:WatchChatApi={state:async()=>({...state,watch:{...state.watch,threadId:native.threadId,snapshot:{state:'RESULT_READY',turnId:'parent',itemId:message.id,text:message.text}},publicMessages:[message]}),command:vi.fn(async()=>({messages:[message],nextCursor:null})) as WatchChatApi['command']};
 const view=render(<WatchChat original={native} api={api} onBack={()=>{}}/>);await screen.findByText('parent conclusion');
 expect(screen.getByText('child result original').closest('details')).not.toBeNull();expect(view.container.querySelectorAll('.v4-chat-message')).toHaveLength(1);
});

it('the persistent child entry opens the exact child conversation and restores the parent draft',async()=>{
 const native={...original,threadId:'claude_code:10000000-0000-4000-8000-000000000001'};
 const tree={nodes:[{sessionId:'child',parentSessionId:'root',title:'需要处理的子对话',depth:1,state:'FAILED',updatedAt:1}],running:0,attention:1,unknown:0,limited:false};
 const parent={...state,provider:'CLAUDE_CODE' as const,watch:{...state.watch,threadId:native.threadId},taskTree:tree};
 const child={...state,provider:'CLAUDE_CODE' as const,inputReady:true,watch:{...state.watch,threadId:'claude_code:child',label:'需要处理的子对话',generation:-12}};
 const command=vi.fn(async(input:Record<string,unknown>)=>input.action==='CHILD_OPEN'?child:({messages:input.threadId===child.watch.threadId?[{id:'child-message',turnId:'child-turn',role:'assistant',text:'子对话的实际结果',order:1}]:[],nextCursor:null}));
 render(<WatchChat original={native} api={{state:async id=>id===child.watch.threadId?child:parent,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByRole('button',{name:'查看子对话'});fireEvent.change(screen.getByRole('textbox'),{target:{value:'保留主对话草稿'}});
 fireEvent.click(screen.getByRole('button',{name:'查看子对话'}));expect(await screen.findByRole('dialog')).toBeVisible();
 fireEvent.click(screen.getByRole('button',{name:/需要处理的子对话/}));await screen.findByText('子对话的实际结果');
 expect(command.mock.calls.some(([c])=>c.action==='CHILD_OPEN'&&c.childId==='child'&&c.threadId===native.threadId)).toBe(true);
 expect(screen.queryByRole('dialog')).toBeNull();expect(screen.getByRole('textbox')).toHaveValue('');
 fireEvent.change(screen.getByRole('textbox'),{target:{value:'子对话草稿'}});
 fireEvent.click(screen.getByRole('button',{name:/返回主对话/}));expect(await screen.findByRole('textbox')).toHaveValue('保留主对话草稿');
 expect(command.mock.calls.every(([c])=>['HISTORY','CHILD_OPEN'].includes(String(c.action)))).toBe(true);
});

it('async native Codex questions are interactive in the reader with an exact persistent answer identity',async()=>{
 const card={requestId:'call-original',answerId:'answer-original',revision:1,method:'request_user_input_async',kind:'USER_INPUT',isBlocking:false,responseSent:false,questions:[{id:'["request_user_input_async","call-original",0]',label:'Choose route',required:true,options:[{label:'A',description:'Bounded'},{label:'B',description:'Broad'}]}]};
 const command=vi.fn(async(input:Record<string,unknown>)=>input.action==='ASYNC_RESPOND'?{id:'answer-original',threadId:original.threadId,status:'SENT'}:{messages:[],nextCursor:null});
 const view=render(<WatchChat original={original} api={{state:async()=>({...state,asyncQuestions:[card]}),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 const radio=await screen.findByRole('radio',{name:'A Bounded'});expect(radio.closest('.v4-chat-reader')).not.toBeNull();fireEvent.click(radio);fireEvent.click(screen.getByRole('button',{name:'发送'}));await waitFor(()=>expect(command.mock.calls.some(([c])=>c.action==='ASYNC_RESPOND'&&c.id==='answer-original'&&c.requestId==='call-original')).toBe(true));expect(view.container.querySelector('.v4-chat-dock .v4-question-card')).toBeNull();await waitFor(()=>expect(screen.queryByRole('radio',{name:'A Bounded'})).not.toBeInTheDocument());expect(screen.queryByText(/正在核对这次答复/)).not.toBeInTheDocument();expect(screen.queryByRole('button',{name:'回答问题'})).not.toBeInTheDocument();expect(command.mock.calls.filter(([c])=>c.action==='ASYNC_RESPOND')).toHaveLength(1);
});
it('reconciles an async answer after a lost response without sending it again',async()=>{
 const card={requestId:'lost-original',answerId:'lost-answer',revision:1,method:'request_user_input_async',kind:'USER_INPUT',isBlocking:false,responseSent:false,questions:[{id:'lost-choice',label:'Lost response',required:true,options:[{label:'Keep',description:''}]}]};
 let accepted=false;
 const read=vi.fn(async()=>({...state,asyncQuestions:[{...card,responseSent:accepted}]}));
 const command=vi.fn(async(input:Record<string,unknown>)=>{if(input.action==='ASYNC_RESPOND'){accepted=true;throw Error('HTTP response lost');}return{messages:[],nextCursor:null};});
 render(<WatchChat original={original} api={{state:read,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 fireEvent.click(await screen.findByRole('radio',{name:'Keep'}));fireEvent.click(screen.getByRole('button',{name:'发送'}));
 await waitFor(()=>expect(screen.queryByRole('radio',{name:'Keep'})).not.toBeInTheDocument());
 expect(command.mock.calls.filter(([c])=>c.action==='ASYNC_RESPOND')).toHaveLength(1);
 expect(read.mock.calls.length).toBeGreaterThan(1);
});

it('does not turn an async preflight rejection into pending-delivery feedback and keeps the answer selected',async()=>{
 const card={requestId:'preflight-original',answerId:'answer-preflight',revision:1,method:'request_user_input_async',kind:'USER_INPUT',isBlocking:false,responseSent:false,questions:[{id:'question-preflight',label:'Preflight choice',required:true,options:[{label:'Keep',description:''}]}]};
 const command=vi.fn(async(input:Record<string,unknown>)=>{if(input.action==='ASYNC_RESPOND')throw Error('REPLY_ASYNC_IDLE_USE_SEND_CHAT_NOT_SENT');return{messages:[],nextCursor:null};});
 render(<WatchChat original={original} api={{state:async()=>({...state,asyncQuestions:[card]}),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 fireEvent.click(await screen.findByRole('radio',{name:'Keep'}));fireEvent.click(screen.getByRole('button',{name:'发送'}));
 await screen.findByText('这次提交未获确认。请查看发送状态；不会自动重发。');expect(screen.queryByText(/正在核对这次答复/)).toBeNull();expect(screen.getByRole('radio',{name:'Keep'})).toBeChecked();expect(command.mock.calls.filter(([c])=>c.action==='ASYNC_RESPOND')).toHaveLength(1);
});
it('keeps explicit device dismissal across remount without answering or hiding a revised question',async()=>{
 readModels.setScope('async-dismiss-lifecycle');
 const card={requestId:'done-elsewhere',answerId:'answer-done',revision:1,method:'request_user_input_async',kind:'USER_INPUT',isBlocking:false,responseSent:false,questions:[{id:'q',label:'Completed elsewhere',required:true}]};
 const command=vi.fn(async(_input:Record<string,unknown>)=>({messages:[],nextCursor:null}));let current=card;const api={state:async()=>({...state,asyncQuestions:[current]}),command:command as WatchChatApi['command']};
 const first=render(<WatchChat original={original} api={api} onBack={()=>{}}/>);fireEvent.click(await screen.findByRole('button',{name:'在本设备收起'}));expect(screen.queryByLabelText('回答Completed elsewhere')).toBeNull();first.unmount();
 const second=render(<WatchChat original={original} api={api} onBack={()=>{}}/>);await waitFor(()=>expect(command).toHaveBeenCalled());expect(screen.queryByLabelText('回答Completed elsewhere')).toBeNull();second.unmount();
 current={...card,revision:2};render(<WatchChat original={original} api={api} onBack={()=>{}}/>);expect(await screen.findByLabelText('回答Completed elsewhere')).toBeVisible();expect(command.mock.calls.every(([c])=>(c as Record<string,unknown>).action==='HISTORY')).toBe(true);
 readModels.setScope('');
});
it('native Claude turn actions send the original selected message and preserve the existing composer draft',async()=>{
 const native={...original,threadId:'claude_code:10000000-0000-4000-8000-000000000001'};
 const message={id:'claude_msg:wrap',turnId:'turn-a',role:'assistant' as const,text:'阶段总结',order:1,card:{id:'native-wrap',question:'下一步？',actions:[{label:'选择 A',message:'原生选项 A 的完整消息'}]}};
 const command=vi.fn(async(input:Record<string,unknown>)=>input.action==='SEND'?{...response(String(input.id)),threadId:native.threadId,text:String(input.text)}:{messages:[message],nextCursor:null});
 render(<WatchChat original={native} api={{state:async()=>({...state,provider:'CLAUDE_CODE',watch:{...state.watch,threadId:native.threadId},publicMessages:[message]}),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByText('阶段总结');fireEvent.change(screen.getByRole('textbox'),{target:{value:'原有草稿'}});fireEvent.click(screen.getByRole('radio',{name:'选择 A'}));fireEvent.click(screen.getByRole('button',{name:'发送选择'}));await waitFor(()=>expect(command.mock.calls.some(([c])=>c.action==='SEND'&&c.text==='原生选项 A 的完整消息')).toBe(true));expect(screen.getByRole('textbox')).toHaveValue('原有草稿');
});
it('keeps an unanswered native card interactive after a peer turn and explains a later owner answer',async()=>{
 const native={...original,threadId:'claude_code:10000000-0000-4000-8000-000000000001'};
 const question={id:'claude_msg:question',turnId:'asked',role:'assistant' as const,text:'需要决策',order:1,card:{id:'card-call',question:'怎么处理？',actions:[{label:'方案 A',message:'执行方案 A'}]}};
 const peer={id:'peer',turnId:'peer-turn',role:'user' as const,text:'子对话回报',kind:'COLLABORATION' as const,order:2};
 const update={id:'update',turnId:'peer-turn',role:'assistant' as const,text:'已收到进展',order:3};
 let messages:ChatMessage[]=[question,peer,update];const snapshot={state:'RESULT_READY',turnId:'peer-turn',itemId:'update',text:'已收到进展'};
 const current=()=>({...state,provider:'CLAUDE_CODE' as const,watch:{...state.watch,threadId:native.threadId,snapshot},publicMessages:messages});
 const command=vi.fn(async(input:Record<string,unknown>)=>input.action==='SEND'?{...response(String(input.id)),threadId:native.threadId,text:String(input.text)}:{messages,nextCursor:null});
 const view=render(<WatchChat original={native} api={{state:async()=>current(),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 const radio=await screen.findByRole('radio',{name:'方案 A'});expect(radio).toBeEnabled();fireEvent.click(radio);fireEvent.click(screen.getByRole('button',{name:'发送选择'}));
 await waitFor(()=>expect(command.mock.calls.some(([c])=>c.action==='SEND'&&c.expectedTurnId==='peer-turn'&&c.text==='执行方案 A')).toBe(true));view.unmount();
 messages=[question,peer,update,{id:'owner',turnId:'owner-next',role:'user',text:'选择已在原对话处理',order:4}];
 render(<WatchChat original={native} api={{state:async()=>current(),command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByText('此问题之后已有你的新消息。');expect(screen.getByRole('radio',{name:'方案 A'})).toBeDisabled();expect(screen.queryByRole('button',{name:'发送选择'})).toBeNull();
});

it('resolved historical async questions leave no trailing confirmation prompts',async()=>{
 const card:NonNullable<WatchChatState['asyncQuestions']>[number]={requestId:'old-question',answerId:'old-answer',revision:1,method:'request_user_input_async',kind:'USER_INPUT',isBlocking:false,responseSent:true,questions:[{id:'q',label:'Already answered',options:[{label:'A',description:''}]}]};
 const api:WatchChatApi={state:async()=>({...state,asyncQuestions:[card,{...card,requestId:'older-question'}]}),command:vi.fn(async()=>({messages:[],nextCursor:null})) as WatchChatApi['command']};
 const view=render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 await screen.findByText('完整原文');await waitFor(()=>expect(view.container.querySelectorAll('.v4-question-receipt,.v4-question-card')).toHaveLength(0));
});
it('a later exact SENT observation clears a previously uncertain attempt without another send or recovery panel',async()=>{
 const attempt={id:'late-proof',text:'第一条回复',options:{attachments:[]},files:[],composerCleared:true};
 sessionStorage.setItem('aiwr-watch-draft:exact-original:pending',JSON.stringify(attempt));
 let current={...state,replies:[response(attempt.id,'UNKNOWN')]};let notify=()=>{};
 const command=vi.fn(async(c)=>c.action==='RECEIPT'?response(attempt.id,'UNKNOWN'):{messages:[],nextCursor:null});
 const api:WatchChatApi={state:async()=>current,cachedState:()=>current,subscribe:(_id,fn)=>{notify=fn;return()=>{};},command:command as WatchChatApi['command']};
 const view=render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 fireEvent.click(await screen.findByRole('button',{name:'送达尚未确认'}));await screen.findByRole('button',{name:'检查发送记录'});
 expect(view.container.querySelector('.v4-chat-message-row .v4-delivery-trigger')).not.toBeNull();
 expect(screen.queryByText('上一次回复仍需确认，草稿已保留。')).toBeNull();
 current={...current,replies:[response(attempt.id,'SENT')]};act(()=>notify());
 await waitFor(()=>expect(sessionStorage.getItem('aiwr-watch-draft:exact-original:pending')).toBeNull());
 expect(screen.queryByRole('button',{name:'检查发送记录'})).toBeNull();expect(view.container.querySelectorAll('.v4-question-receipt')).toHaveLength(0);
 expect(command.mock.calls.every(([c])=>['HISTORY','RECEIPT'].includes(c.action))).toBe(true);
});
it('a running Codex turn refreshes its native public tail when the native item changes',async()=>{
 let snap={state:'RUNNING',turnId:'turn-a',itemId:'one',text:'first progress'};let notify=()=>{};
 const current=()=>({...state,watch:{...state.watch,snapshot:snap}});
 const command=vi.fn(async()=>({messages:[{id:'native-user',turnId:'turn-a',role:'user',text:'owner request'},{id:snap.itemId,turnId:'turn-a',role:'assistant',text:snap.text}],nextCursor:null}));
 const api:WatchChatApi={state:async()=>current(),cachedState:current,subscribe:(_id,fn)=>{notify=fn;return()=>{};},command:command as WatchChatApi['command']};
 render(<WatchChat original={original} api={api} onBack={()=>{}}/>);
 await screen.findByText('owner request');const calls=command.mock.calls.length;
 snap={...snap,itemId:'two',text:'second progress'};act(()=>notify());
 await waitFor(()=>expect(command.mock.calls.length).toBeGreaterThan(calls));await screen.findByText('second progress');
});

it('does not describe a desktop provider disconnect or read timeout as an unreachable computer',()=>{
 expect(chatError(Error('Codex backend disconnected'))).toContain('Codex 读取连接已断开');expect(chatError(Error('ROUTER_READ_TIMEOUT'))).toContain('读取对话超时');expect(chatError(Error('ROUTER_READ_TIMEOUT'))).not.toContain('连不上');
});
it('explicit retry bypasses cached reads, preserves the draft and clears only recovered read errors',async()=>{
 let recovered=false;const fresh={...state,watch:{...state.watch,snapshot:{...state.watch.snapshot,state:'RUNNING'}}};
 const api:WatchChatApi={state:vi.fn().mockResolvedValue(fresh),command:vi.fn().mockRejectedValue(Error('Codex backend disconnected')),refreshState:vi.fn().mockResolvedValue(fresh),refreshHistory:vi.fn(async()=>{if(!recovered)throw Error('Codex backend disconnected');return {messages:[{id:'recovered',turnId:'turn-a',role:'assistant' as const,text:'fresh recovered history'}],nextCursor:null};})};
 render(<WatchChat original={original} api={api} onBack={vi.fn()}/>);const warning=await screen.findByRole('alert');expect(warning).toHaveTextContent('Codex 读取连接已断开');
 const input=screen.getByRole('textbox');fireEvent.change(input,{target:{value:'preserved draft'}});const beforeHistory=(api.refreshHistory as any).mock.calls.length;recovered=true;fireEvent.click(screen.getByRole('button',{name:'检查状态'}));await screen.findByText('fresh recovered history');await waitFor(()=>expect(screen.queryByRole('alert')).toBeNull());expect(api.refreshState).toHaveBeenCalledTimes(2);expect((api.refreshHistory as any).mock.calls.length).toBeGreaterThan(beforeHistory);expect(input).toHaveValue('preserved draft');expect((api.command as any).mock.calls.every((c:any)=>c[0].action==='HISTORY')).toBe(true);
});

it('shows the list snapshot immediately instead of an older cached detail while background refresh waits',async()=>{
 const newer={threadId:original.threadId,label:original.label,cwd:original.cwd,enabled:true,generation:2,checkedAt:20,errorCode:null,snapshot:{state:'RESULT_READY',turnId:'turn-new',itemId:'item-new',text:'列表已经拿到的最新消息'}};
 const cached={...state,watch:{...state.watch,checkedAt:10,snapshot:{...state.watch.snapshot,text:'旧详情缓存'}}};const refreshState=vi.fn(()=>new Promise<WatchChatState>(()=>{}));
 render(<WatchChat original={newer} api={{cachedState:()=>cached,cachedHistory:()=>({messages:[{id:'old-history',turnId:'turn-old',role:'assistant',text:'较早的完整历史'}],nextCursor:null}),refreshState,state:async()=>cached,command:async()=>({messages:[],nextCursor:null}) as never}} onBack={()=>{}}/>);
 expect(screen.getByText('列表已经拿到的最新消息')).toBeVisible();expect(screen.getByText('较早的完整历史')).toBeVisible();await waitFor(()=>expect(refreshState).toHaveBeenCalledOnce());expect([...document.querySelectorAll('.v4-chat-message-row')].at(-1)).toHaveTextContent('列表已经拿到的最新消息');
});

it('updates a cached same-id streaming item with the newer directory text without adding a duplicate',async()=>{
 const watch={threadId:original.threadId,label:original.label,cwd:original.cwd,enabled:true,generation:2,checkedAt:20,errorCode:null,snapshot:{...state.watch.snapshot,text:'同一条消息的新内容'}};
 const cached={...state,watch:{...state.watch,checkedAt:10}};
 render(<WatchChat original={watch} api={{cachedState:()=>cached,cachedHistory:()=>({messages:[{id:'item-a',turnId:'turn-a',role:'assistant',text:'旧流式正文',order:1}],nextCursor:null}),refreshState:()=>new Promise(()=>{}),state:async()=>cached,command:async()=>({messages:[],nextCursor:null}) as never}} onBack={()=>{}}/>);
 expect(screen.getByText('同一条消息的新内容')).toBeVisible();expect(screen.queryByText('旧流式正文')).toBeNull();expect(document.querySelectorAll('.v4-chat-message-row')).toHaveLength(1);
});

it('rechecks both current state and latest history on foreground without resending or clearing a draft',async()=>{
 const live={...state,watch:{...state.watch,snapshot:{...state.watch.snapshot,text:'current foreground'}}};
 const api:WatchChatApi={state:vi.fn().mockResolvedValue(state),cachedState:()=>state,cachedHistory:()=>({messages:[],nextCursor:null}),refreshState:vi.fn().mockResolvedValue(live),refreshHistory:vi.fn().mockResolvedValue({messages:[],nextCursor:null}),command:vi.fn()};
 render(<WatchChat original={original} api={api} onBack={()=>{}}/>);await waitFor(()=>expect(api.refreshState).toHaveBeenCalledOnce());const input=screen.getByRole('textbox');fireEvent.change(input,{target:{value:'foreground draft'}});await waitFor(()=>expect(api.refreshHistory).toHaveBeenCalled());
 const reads=(api.refreshHistory as any).mock.calls.length;await act(async()=>{window.dispatchEvent(new Event('pageshow'));});expect(api.refreshState).toHaveBeenCalledTimes(2);expect((api.refreshHistory as any).mock.calls.length).toBeGreaterThan(reads);expect(input).toHaveValue('foreground draft');expect(api.command).not.toHaveBeenCalled();
});

it('an unsent Codex queue does not block guidance while unknown delivery still blocks it',async()=>{
 const queued={...response('old-queue','QUEUED'),mode:'QUEUE' as const,text:'queued earlier',expectedTurnId:'old-turn'};
 let current={...state,externalBusy:true,controllableTurnId:'live-turn',watch:{...state.watch,snapshot:{...state.watch.snapshot,state:'RUNNING',turnId:'live-turn'}},replies:[queued]};let notify=()=>{};
 const api:WatchChatApi={state:async()=>current,cachedState:()=>current,subscribe:(_id,fn)=>{notify=fn;return()=>{};},command:async()=>({messages:[],nextCursor:null}) as never};
 render(<WatchChat original={original} api={api} onBack={()=>{}}/>);const input=screen.getByRole('textbox');fireEvent.change(input,{target:{value:'guide current work'}});await waitFor(()=>expect(screen.getByRole('button',{name:'调整当前任务'})).toBeEnabled());
 current={...current,replies:[{...queued,status:'UNKNOWN'}]};act(()=>notify());expect(screen.getByRole('button',{name:'调整当前任务'})).toBeDisabled();expect(input).toHaveValue('guide current work');
});

it('deletes uncertain feedback without a hidden record and permits a new independently authored message',async()=>{
 const r={...response('delete-feedback','UNKNOWN'),sourceSequence:null,turnId:null,text:'delete this local attempt'};let current={...state,replies:[r]};const command=vi.fn(async(input:Record<string,unknown>)=>{if(input.action==='DISCARD_REPLY'){current={...current,replies:[]};return {removed:true};}return {messages:[],nextCursor:null};});const api={state:async()=>current,command:command as WatchChatApi['command']};
 const first=render(<WatchChat original={original} api={api} onBack={()=>{}}/>);await screen.findByText(r.text);fireEvent.click(screen.getByRole('button',{name:'送达尚未确认'}));fireEvent.click(screen.getByRole('button',{name:'删除'}));await waitFor(()=>expect(screen.queryByText(r.text)).toBeNull());fireEvent.change(screen.getByRole('textbox'),{target:{value:'new independent message'}});await waitFor(()=>expect(screen.getByRole('button',{name:'发送回复'})).toBeEnabled());expect(screen.queryByRole('button',{name:'查看未确认的发送记录'})).toBeNull();first.unmount();
 render(<WatchChat original={original} api={api} onBack={()=>{}}/>);await screen.findByText('完整原文');fireEvent.click(screen.getByRole('button',{name:'对话信息'}));expect(screen.queryByText(r.text)).toBeNull();expect(screen.queryByText('发送记录')).toBeNull();expect(command.mock.calls.filter(([c])=>c.action==='DISCARD_REPLY')).toHaveLength(1);expect(command.mock.calls.some(([c])=>['SEND','ACKNOWLEDGE_UNKNOWN','CANCEL','ABANDON'].includes(String(c.action)))).toBe(false);
});
it('cancelled attempts disappear without returning old text to the composer',async()=>{const cancelled={...response('old-cancelled','CANCELLED'),text:'cancelled body never returns'};sessionStorage.setItem('aiwr-watch-draft:exact-original:pending',JSON.stringify({id:cancelled.id,text:cancelled.text,options:{attachments:[]},composerCleared:true}));const current={...state,replies:[cancelled]};render(<WatchChat original={original} api={{state:async()=>current,command:async()=>({messages:[],nextCursor:null}) as never}} onBack={()=>{}}/>);await screen.findByText('完整原文');await waitFor(()=>expect(sessionStorage.getItem('aiwr-watch-draft:exact-original:pending')).toBeNull());expect(screen.getByRole('textbox')).toHaveValue('');expect(screen.queryByText(cancelled.text)).toBeNull();expect(screen.queryByRole('button',{name:'查看未确认的发送记录'})).toBeNull();});


it('cleans previously hidden feedback instead of reviving a record or leaving sending blocked',async()=>{const reply={...response('legacy-hidden-record','UNKNOWN'),text:'legacy feedback body',turnId:null};dismissAttention(replyAttentionKey(original.threadId,reply.id));let current={...state,replies:[reply]};const command=vi.fn(async(c:Record<string,unknown>)=>{if(c.action==='DISCARD_REPLY'){current={...current,replies:[]};return {removed:true};}return {messages:[],nextCursor:null};});render(<WatchChat original={original} api={{state:async()=>current,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);await waitFor(()=>expect(command.mock.calls.some(([c])=>c.action==='DISCARD_REPLY')).toBe(true));expect(screen.queryByText(reply.text)).toBeNull();expect(screen.queryByRole('button',{name:'查看未确认的发送记录'})).toBeNull();fireEvent.change(screen.getByRole('textbox'),{target:{value:'new manually authored input'}});await waitFor(()=>expect(screen.getByRole('button',{name:'发送回复'})).toBeEnabled());expect(command.mock.calls.some(([c])=>['SEND','CANCEL','ACKNOWLEDGE_UNKNOWN'].includes(String(c.action)))).toBe(false);});

it('deletes local feedback immediately even when the metadata sync is temporarily offline',async()=>{const r={...response('offline-delete-feedback','UNKNOWN'),turnId:null,text:'offline feedback must disappear'};const current={...state,replies:[r]};const command=vi.fn(async(c:Record<string,unknown>)=>{if(c.action==='DISCARD_REPLY')throw Error('offline');return {messages:[],nextCursor:null};});render(<WatchChat original={original} api={{state:async()=>current,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);await screen.findByText(r.text);fireEvent.click(screen.getByRole('button',{name:'送达尚未确认'}));fireEvent.click(screen.getByRole('button',{name:'删除'}));await waitFor(()=>expect(screen.queryByText(r.text)).toBeNull());fireEvent.change(screen.getByRole('textbox'),{target:{value:'new owner draft survives'}});expect(screen.getByRole('button',{name:'发送回复'})).toBeEnabled();expect(screen.queryByRole('button',{name:'查看未确认的发送记录'})).toBeNull();expect(command.mock.calls.some(([c])=>c.action==='SEND')).toBe(false);});

it('does not rename the deleted Claude submission shortcut or revive it inside conversation info',async()=>{const threadId='claude_code:22222222-2222-4222-8222-222222222222';const request={id:'old-submission-from-screenshot',sessionId:'22222222-2222-4222-8222-222222222222',kind:'QUESTION' as const,status:'UNKNOWN',revision:1,payload:{questions:[{question:'真实原问题',multiSelect:false,options:[{label:'同意'}]}]}};dismissAttention(decisionAttentionKey(threadId,undefined,request.id,request.revision));const orig={...original,threadId};const current={...state,watch:{...state.watch,threadId},ownerRequests:[request]};const command=vi.fn(async(_c:Record<string,unknown>)=>({messages:[],nextCursor:null}));render(<WatchChat original={orig} api={{state:async()=>current,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);await screen.findByText('完整原文');expect(screen.queryByRole('button',{name:'查看未确认的发送记录'})).toBeNull();expect(screen.queryByRole('button',{name:'查看待处理的提问'})).toBeNull();expect(screen.queryByText('提交选择')).toBeNull();fireEvent.click(screen.getByRole('button',{name:'对话信息'}));const dialog=await screen.findByRole('dialog',{name:'对话信息'});expect(dialog).not.toHaveTextContent('提交选择');expect(dialog).not.toHaveTextContent('真实原问题');expect(dialog).not.toHaveTextContent('发送记录');expect(command.mock.calls.some(([c])=>['SEND','CLAUDE_DECISION'].includes(String(c.action)))).toBe(false);});

it('AGY renders pending native echo and cached snapshot once and displays the native model',async()=>{
 const request='agy-request';
 const key='antigravity:fixture';
 const user={id:'acp-user:'+request,turnId:'managed:acp-user:'+request,role:'user' as const,text:'only one instruction',order:1,clientId:request};
 const answer={id:'acp-agent:'+request,turnId:'managed:acp-agent:'+request,role:'assistant' as const,text:'only one progress update',order:2};
 const watch={...state.watch,threadId:key,checkedAt:Date.now(),snapshot:{state:'RUNNING',turnId:'old-control-turn',itemId:answer.id,text:answer.text}};
 const s:WatchChatState={...state,provider:'ANTIGRAVITY',progress:{replyId:request,processingObservedAt:Date.now(),phase:'TOOL',publicPlan:[{content:'Native public plan step',status:'in_progress'}],activeTools:2,promptPending:true,transportConnected:true},watch,ownedTurnId:'control-turn',externalBusy:true,publicMessages:[user,answer],historyRevision:'epoch',runtime:{model:'gemini-native',effort:'high',source:'NATIVE'},replies:[{...response(request,'SENDING'),threadId:key,turnId:null,text:user.text}]};
 sessionStorage.setItem(`aiwr-watch-public-v3:${key}`,JSON.stringify([{...answer,turnId:'old-control-turn',seenAt:1}]));
 const command=vi.fn(async(_c:Record<string,unknown>)=>({messages:[user,answer],nextCursor:null,order:'OLDEST_FIRST'}));
 render(<WatchChat original={watch} api={{state:async()=>s,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByText('only one instruction');
 await waitFor(()=>expect(screen.getAllByText('only one progress update')).toHaveLength(1));
 expect(screen.getByRole('region',{name:'当前执行计划'})).toHaveTextContent('Native public plan step');
 expect(screen.getAllByText('only one instruction')).toHaveLength(1);
 expect(screen.getByText('gemini-native · high')).toBeVisible();
 expect(screen.getByLabelText('已开始处理，等待本轮结果')).toBeVisible();
 expect(screen.getByText('Antigravity 正在使用工具 · 2 项进行中')).toBeVisible();
 expect(command.mock.calls.some(args=>(args[0] as Record<string,unknown>)?.action==='SEND')).toBe(false);
});

it('keeps unsent AGY queue messages outside the running native transcript',async()=>{
 const key='antigravity:queued-fixture';
 const answer={id:'acp-agent:active',turnId:'managed:acp-agent:active',role:'assistant' as const,text:'ongoing public answer',order:1};
 const watch={...state.watch,threadId:key,checkedAt:Date.now(),snapshot:{state:'RUNNING',turnId:answer.turnId,itemId:answer.id,text:answer.text}};
 const queued={...response('next-queue','QUEUED'),threadId:key,turnId:null,mode:'QUEUE' as const,text:'next instruction, not delivered'};
 const current:WatchChatState={...state,provider:'ANTIGRAVITY',watch,ownedTurnId:'active',externalBusy:true,publicMessages:[answer],replies:[queued]};
 const command=vi.fn(async(_input:Record<string,unknown>)=>({messages:[answer],nextCursor:null,order:'OLDEST_FIRST'}));
 const view=render(<WatchChat original={watch} api={{state:async()=>current,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByLabelText('Antigravity 待发送队列');
 expect(screen.getByText(queued.text).closest('details')).toHaveAttribute('aria-label','Antigravity 待发送队列');
 expect([...view.container.querySelectorAll('.v4-chat-message')].map(e=>e.textContent)).toEqual([expect.stringContaining(answer.text)]);
 expect(screen.getByText('这些消息尚未发送；等当前回合结束后依次投递，不会打断当前回复。')).toBeVisible();
 expect(command.mock.calls.some(args=>(args[0] as Record<string,unknown>)?.action==='SEND')).toBe(false);
});

it('sends a new instruction after a commentary-only completed turn instead of disabling steering',async()=>{
 const next:WatchChatState={...state,watch:{...state.watch,snapshot:{state:'RESULT_PENDING',turnId:'turn-a',itemId:null,text:''}},latestTurn:{threadId:original.threadId,turnId:'turn-a',status:'completed',errorCode:null,willRetry:false,confirmedTerminal:false}};
 const command=vi.fn(async(c:Record<string,unknown>)=>c.action==='HISTORY'?{messages:[],nextCursor:null}:response(String(c.id)));
 render(<WatchChat original={original} api={{state:async()=>next,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await screen.findByText('本轮已结束');fireEvent.change(screen.getByRole('textbox'),{target:{value:'next independent instruction'}});
 expect(screen.queryByText('当前暂不支持引导，可选择排队')).toBeNull();
 fireEvent.click(screen.getByRole('button',{name:'发送回复'}));
 await waitFor(()=>expect(command.mock.calls.find(([c])=>c.action==='SEND')?.[0]).toMatchObject({mode:'SEND',queueRequested:false,expectedTurnId:'turn-a'}));
});
it('does not treat an older completed diagnostic as the current idle turn',async()=>{
 const next:WatchChatState={...state,watch:{...state.watch,snapshot:{state:'RESULT_PENDING',turnId:'turn-a',itemId:null,text:''}},latestTurn:{threadId:original.threadId,turnId:'old-turn',status:'completed',errorCode:null,willRetry:false,confirmedTerminal:true}};
 render(<WatchChat original={original} api={{state:async()=>next,command:vi.fn()}} onBack={()=>{}}/>);
 await screen.findByText('当前暂不支持引导，可选择排队');
 fireEvent.change(screen.getByRole('textbox'),{target:{value:'next instruction'}});
 expect(screen.getByRole('button',{name:'调整当前任务'})).toBeDisabled();
});

it('AGY live idle does not inherit a stale running header after Host restart',async()=>{
 const key='antigravity:restarted';
 const watch={...state.watch,threadId:key,checkedAt:Date.now(),snapshot:{state:'RUNNING',turnId:'old',itemId:null,text:''}};
 const s:WatchChatState={...state,provider:'ANTIGRAVITY',watch,progress:{activeTools:0,promptPending:false,transportConnected:true},ownedTurnId:null,externalBusy:false,replies:[],publicMessages:[]};
 const command=vi.fn(async(_c:Record<string,unknown>)=>({messages:[],nextCursor:null,order:'OLDEST_FIRST'}));
 render(<WatchChat original={watch} api={{state:async()=>s,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 await waitFor(()=>expect(document.querySelector('.v4-chat-live')).toHaveTextContent('状态待确认'));
 expect(document.querySelector('.v4-chat-live')).not.toHaveTextContent('正在执行');
 expect(command.mock.calls.some(args=>(args[0] as Record<string,unknown>)?.action==='SEND')).toBe(false);
});

it('explains an interrupted queue and cancels the original without sending',async()=>{
 const queued={...response('interrupted-head','QUEUED'),mode:'QUEUE' as const,turnId:null,text:'旧队首未发送'};
 let current:WatchChatState={...state,watch:{...state.watch,snapshot:{...state.watch.snapshot,state:'INTERRUPTED'}},replies:[queued]};
 const command=vi.fn(async(input:Record<string,unknown>)=>{if(input.action==='HISTORY')return {messages:[],nextCursor:null};if(input.action==='CANCEL'){expect(input.id).toBe(queued.id);current={...current,replies:[]};return {ok:true};}throw Error('Unexpected mutation '+input.action);});
 render(<WatchChat original={original} api={{state:async()=>current,command:command as WatchChatApi['command']}} onBack={()=>{}}/>);
 fireEvent.click(await screen.findByRole('button',{name:'已排队'}));expect(await screen.findByText('上一轮已停止，尚未发送的排队消息将在空闲时依次投递。')).toBeVisible();fireEvent.click(screen.getByRole('button',{name:'取消排队'}));await waitFor(()=>expect(command.mock.calls.some(([c])=>c.action==='CANCEL')).toBe(true));expect(command.mock.calls.some(([c])=>c.action==='SEND')).toBe(false);
});

it('hides owner-closed async cards without marking them answered',async()=>{
 const card={requestId:'closed-card',answerId:'closed-answer',revision:1,method:'request_user_input_async',kind:'USER_INPUT',isBlocking:false,responseSent:false,ownerDismissed:true,questions:[{id:'q',label:'Closed optional question',options:[]}]};
 const api:WatchChatApi={state:async()=>({...state,asyncQuestions:[card]}),command:vi.fn(async()=>({messages:[],nextCursor:null})) as WatchChatApi['command']};
 render(<WatchChat original={original} api={api} onBack={()=>{}}/>);await act(async()=>{await Promise.resolve()});expect(screen.queryByText('Closed optional question')).toBeNull();expect(api.command).not.toHaveBeenCalledWith(expect.objectContaining({action:'ASYNC_RESPOND'}));
});

it('manager queue waits without a thirty minute expiry claim',async()=>{
 const native={...original,threadId:'claude_code:10000000-0000-4000-8000-000000000001'};const chat={...state,provider:'CLAUDE_CODE' as const,inputReady:true,queueStatus:{reason:'NATIVE_TURN_RUNNING',queuedCount:1,expiresAt:null,expiryMinutes:null},watch:{...state.watch,threadId:native.threadId}};
 render(<WatchChat original={native} api={{state:async()=>chat,command:vi.fn(async()=>({messages:[],nextCursor:null})) as WatchChatApi['command']}} onBack={()=>{}}/>);await screen.findByText(/经理消息会保留/);expect(screen.queryByText(/未发送队列30分钟后自动过期/)).toBeNull();
});
it('manual writer diagnostic is visible and prevents a false ready send',async()=>{
 const native={...original,threadId:'claude_code:10000000-0000-4000-8000-000000000001'};const chat={...state,provider:'CLAUDE_CODE' as const,inputReady:false,inputBlocker:'CLAUDE_MANUAL_PLUGIN_ERROR',manualStatus:[{manualError:'AGBRIO_COMMAND_WRITER_BUSY',writerBusy:true,checkedAt:1}],watch:{...state.watch,threadId:native.threadId}};
 render(<WatchChat original={native} api={{state:async()=>chat,command:vi.fn(async()=>({messages:[],nextCursor:null})) as WatchChatApi['command']}} onBack={()=>{}}/>);await screen.findByText('AGBRIO_COMMAND_WRITER_BUSY');fireEvent.change(screen.getByRole('textbox'),{target:{value:'keep draft'}});expect(screen.getByRole('button',{name:'发送回复'})).toBeDisabled();
});

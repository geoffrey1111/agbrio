import type {ManagedConversation,ManagementSnapshot} from '../../src/features/workbench/managementZoneApi';
import type {CodexWatch} from '../../src/features/workbench/CodexNotifications';
// ?tour : a small, healthy team in Chinese or English, for the website and the README pictures.
type Provider=ManagedConversation['provider'];
const args=new URLSearchParams(location.search);
export const tour=args.has('tour');
export const tourLanguage=args.get('lang')??(navigator.language.toLowerCase().startsWith('zh')?'zh-CN':'en');
const say=(zh:string,en:string)=>tourLanguage.startsWith('zh')?zh:en,now=Date.now();
const id=(provider:Provider,name:string)=>provider==='CLAUDE_CODE'?`claude_code:${name}`:provider==='ANTIGRAVITY'?`antigravity:${name}`:name;
const talk=(name:string,label:string,provider:Provider,state:string):ManagedConversation=>({threadId:id(provider,name),label,provider,cwd:'D:/projects/bookshop',generation:1,state,checkedAt:now,available:true,watchEnabled:true});
const area=(name:string,title:string,boss:ManagedConversation,people:ManagedConversation[],target?:string):ManagementSnapshot['zones'][number]=>({id:name,name:title,managerId:boss.threadId,manager:boss,revision:1,updatedAt:now,members:people.map(conversation=>({threadId:conversation.threadId,generation:1,conversation})),reporting:target?{mode:'IMPORTANT',state:'ON',targetZoneId:target,sourceId:boss.threadId,receiverId:lead.threadId}:{mode:'OFF',state:'OFF',targetZoneId:null,sourceId:null,receiverId:null}}) as ManagementSnapshot['zones'][number];
const lead=talk('lead',say('产品负责人','Product lead'),'CLAUDE_CODE','RUNNING');
const zones=[
 area('product',say('产品','Product'),lead,[talk('research',say('整理用户反馈','Sort user feedback'),'ANTIGRAVITY','RESULT_READY'),talk('copy',say('改写首页文案','Rewrite the home page'),'CLAUDE_CODE','IDLE')]),
 area('engineering',say('工程','Engineering'),talk('eng',say('工程负责人','Engineering lead'),'CODEX','RUNNING'),[talk('checkout',say('结账流程改版','New checkout flow'),'CODEX','RUNNING'),talk('search',say('搜索结果排序','Search ranking'),'CODEX','RUNNING'),talk('tests',say('补齐订单测试','Order tests'),'ANTIGRAVITY','RESULT_READY'),talk('login',say('修复登录超时','Fix sign-in timeout'),'CODEX','RUNNING'),talk('sync',say('库存同步','Stock sync'),'CODEX','ACTION_REQUIRED')],'product'),
 area('design',say('设计','Design'),talk('art',say('设计负责人','Design lead'),'ANTIGRAVITY','IDLE'),[talk('icons',say('重画图标','Redraw icons'),'ANTIGRAVITY','RUNNING'),talk('covers',say('活动封面','Campaign covers'),'ANTIGRAVITY','RUNNING'),talk('review',say('检查手机页面','Check phone pages'),'CLAUDE_CODE','IDLE')],'product'),
 area('release',say('发布','Release'),talk('ship',say('发布负责人','Release lead'),'CODEX','IDLE'),[talk('notes',say('写更新说明','Write release notes'),'CLAUDE_CODE','RESULT_READY'),talk('package',say('打包与回传','Package and verify'),'CODEX','IDLE')],'product'),
];
const everyone=zones.flatMap(zone=>[zone.manager!,...zone.members.map(member=>member.conversation!)]);
export const tourSnapshot:ManagementSnapshot={zones,candidates:everyone,legacyAssignments:[]};
const split=say('好。我拆成了三件，已经派出去：\n\n1. **结账流程改版** 给 Codex，从五步减到三步\n2. **补齐订单测试** 给 Antigravity\n3. **检查手机页面** 给另一个 Claude\n\n我会自己验收，今天下午把结果给你看。','Good. I split it into three pieces and handed them out:\n\n1. **New checkout flow** to Codex, from five steps to three\n2. **Order tests** to Antigravity\n3. **Check phone pages** to another Claude\n\nI will check the work myself and show you this afternoon.');
const last:Record<string,string>={
 lead:split,
 checkout:say('新流程少了两步，正在补测试。','The new flow is two steps shorter. Adding tests now.'),
 tests:say('【交付】订单测试 24 条，全部通过。','[Delivery] 24 order tests, all passing.'),
 sync:say('仓库的接口有两个版本，用哪一个？','The warehouse has two API versions. Which one should I use?'),
 covers:say('三张封面画好两张。','Two of three covers are done.'),
 notes:say('【待审】更新说明初稿。','[Review] First draft of the release notes.'),
};
const watch=(row:ManagedConversation,index:number):CodexWatch=>{const name=row.threadId.split(':').at(-1)!;return {threadId:row.threadId,label:row.label,cwd:row.cwd,enabled:true,generation:1,checkedAt:now,lastMessageAt:now-index*7*60000,errorCode:null,snapshot:{state:row.state,turnId:name==='lead'?'b':`${name}-turn`,itemId:name==='lead'?'t4':`${name}-item`,text:last[name]??''}} as CodexWatch;};
export const tourWatches=['lead','checkout','sync','tests','covers','notes'].map(name=>everyone.find(row=>row.threadId.split(':').at(-1)===name)!).map(watch);
// Newest turn first, as the app reads it.
export const tourHistory=(threadId:string)=>threadId===lead.threadId?[
 {id:'t3',turnId:'b',role:'user',text:say('可以，不用登录。','Yes, no sign-in needed.')},
 {id:'t4',turnId:'b',role:'assistant',text:split},
 {id:'t1',turnId:'a',role:'user',text:say('结账太长了，很多人走到一半就放弃。这周想改好。','Checkout is too long and people give up halfway. I want it fixed this week.')},
 {id:'t2',turnId:'a',role:'assistant',text:say('开始前先确认一件事：游客不登录能不能直接付款？这会决定要不要改账号部分。','One question before I start: can guests pay without signing in? It decides whether we touch accounts.')},
]:[{id:`${threadId.split(':').at(-1)}-item`,turnId:`${threadId.split(':').at(-1)}-turn`,role:'assistant',text:last[threadId.split(':').at(-1)!]??say('收到，开始做。','Got it. Starting now.')}];

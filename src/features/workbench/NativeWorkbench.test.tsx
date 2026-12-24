import {act,cleanup,fireEvent,render,screen,waitFor,within} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {useState} from "react";
import {cachedBridgeActivity} from "./bridgeActivity";
import {ReadModelCache} from "./readModelCache";
import {CodexQuota} from "./CodexQuota";
import {UnifiedWorkbench,type UnifiedWorkbenchProps,type WorkbenchSurface} from "./UnifiedWorkbench";

afterEach(()=>{cleanup();localStorage.clear();});
const base:UnifiedWorkbenchProps={items:[{id:"exact-a",name:"同名 Bridge",lifecycle:"ACTIVE"},{id:"exact-b",name:"同名 Bridge",lifecycle:"ACTIVE"}],onSelectWorkstream:()=>{}};
it('offers interface updates under mobile app maintenance',()=>{
 const previous=location.pathname;history.replaceState({},'', '/mobile');
 try{render(<UnifiedWorkbench {...base} surface='SETTINGS'/>);fireEvent.click(screen.getByRole('link',{name:'通用'}));fireEvent.click(screen.getByText('版本与更新'));const section=screen.getByRole('region',{name:'通用'});return waitFor(()=>expect(within(section).getByRole('button',{name:'检查界面更新'})).toBeVisible()).finally(()=>history.replaceState({},'',previous));}
 finally{history.replaceState({},'',previous);}
});
it("lists boards and to-dos on the computer and has no Bridge entries",()=>{
 render(<UnifiedWorkbench {...base}/>);
 const nav=screen.getByRole("navigation",{name:"桌面导航"});
 expect(within(nav).getAllByRole("button").map(button=>button.textContent)).toEqual(["对话","管理区","看板","待办"]);
 expect(within(screen.getByRole("navigation",{name:"主导航",hidden:true})).getAllByRole("button",{hidden:true}).map(button=>button.textContent)).toEqual(["对话","管理区","工作台"]);
 expect(screen.queryByRole("button",{name:"项目"})).not.toBeInTheDocument();
 expect(screen.queryByText(/Bridge/)).toBeNull();expect(within(screen.getByRole("group",{name:"筛选"})).queryByRole("button",{name:"Bridge"})).toBeNull();
});
it("keeps to-dos and boards on one workbench page and returns to the last one",()=>{
 function App(){const[surface,setSurface]=useState<WorkbenchSurface>("BRIDGES");return <UnifiedWorkbench {...base} surface={surface} onSurfaceChange={setSurface}/>;}
 render(<App/>);const nav=screen.getByRole("navigation",{name:"主导航",hidden:true});
 fireEvent.click(within(nav).getByRole("button",{name:"工作台",hidden:true}));
 const tabs=screen.getByRole("group",{name:"工作台内容"});expect(within(tabs).getByRole("button",{name:"待办"})).toHaveAttribute("aria-pressed","true");
 fireEvent.click(within(tabs).getByRole("button",{name:"看板"}));expect(within(nav).getByRole("button",{name:"工作台",hidden:true})).toHaveAttribute("aria-current","page");
 fireEvent.click(within(nav).getByRole("button",{name:"对话"}));expect(screen.queryByRole("group",{name:"工作台内容"})).toBeNull();
 fireEvent.click(within(nav).getByRole("button",{name:"工作台"}));expect(within(screen.getByRole("group",{name:"工作台内容"})).getByRole("button",{name:"看板"})).toHaveAttribute("aria-pressed","true");
});
it("keeps MCP & CLI in the computer rail and leaves the page header free of it",()=>{
 render(<UnifiedWorkbench {...base} surface="BRIDGES"/>);
 expect(within(document.querySelector(".r2-rail") as HTMLElement).getByRole("button",{name:"MCP & CLI"})).toBeVisible();
 expect(within(document.querySelector("header.r2-header") as HTMLElement).queryByRole("button",{name:"MCP & CLI"})).toBeNull();
 cleanup();render(<UnifiedWorkbench {...base} surface="SETTINGS" assistantPanel={<div>assistant</div>}/>);expect(document.querySelector(".settings-index .r2-settings-automation")).toHaveTextContent("MCP & CLI");
});
it("keeps the role reader mounted but hidden while navigating utilities",()=>{
 const {rerender}=render(<UnifiedWorkbench {...base} selectedWorkstreamId="exact-a" surface="WORKSPACE" bridgePanel={<div>exact role content</div>}/>);
 expect(screen.getByText("exact role content")).toBeVisible();
 rerender(<UnifiedWorkbench {...base} selectedWorkstreamId="exact-a" surface="SETTINGS" bridgePanel={<div>exact role content</div>}/>);
 expect(screen.getByText("exact role content")).not.toBeVisible();expect(screen.getByRole("link",{name:"通知"})).toBeVisible();
});
it("removes immediately without confirmation, then rolls back a failed persistence",async()=>{
 let reject!:(cause:Error)=>void;const remove=vi.fn(()=>new Promise<void>((_,fail)=>{reject=fail;}));
 render(<UnifiedWorkbench {...base} items={[base.items[0]]} selectedWorkstreamId="exact-a" surface="WORKSPACE" onLifecycleChange={remove}/>);
 fireEvent.click(screen.getByRole("button",{name:"Bridge 操作"}));fireEvent.click(screen.getByRole("button",{name:"删除 Bridge"}));
 expect(screen.getByText("已移除 Bridge")).toBeInTheDocument();
 await waitFor(()=>expect(remove).toHaveBeenCalledWith("exact-a","TRASHED"));
 reject(new Error("busy"));await screen.findByText("删除未完成，条目已恢复。");
});
it("serializes an immediate undo after a pending deletion and preserves the exact identity",async()=>{
 let finish!:()=>void;const change=vi.fn().mockImplementationOnce(()=>new Promise<void>(resolve=>{finish=resolve;})).mockResolvedValue(undefined);
 render(<UnifiedWorkbench {...base} items={[base.items[0]]} selectedWorkstreamId="exact-a" surface="WORKSPACE" onLifecycleChange={change}/>);
 fireEvent.click(screen.getByRole("button",{name:"Bridge 操作"}));fireEvent.click(screen.getByRole("button",{name:"删除 Bridge"}));
 await waitFor(()=>expect(change).toHaveBeenCalledTimes(1));
 fireEvent.click(screen.getByRole("button",{name:"撤销"}));expect(change).toHaveBeenCalledTimes(1);
 finish();await waitFor(()=>expect(change).toHaveBeenLastCalledWith("exact-a","ACTIVE"));expect(change).toHaveBeenCalledTimes(2);
});
it("puts notification preferences and device actions inside Settings",()=>{
 function App(){const[surface,setSurface]=useState<WorkbenchSurface>("SETTINGS");return <UnifiedWorkbench {...base} surface={surface} onSurfaceChange={setSurface} notificationSettings={<div>real notification controls</div>} devicePanel={<button>退出本设备</button>}/>;}
 render(<App/>);const nav=screen.getByRole('navigation',{name:'设置分类'});
 fireEvent.click(within(nav).getByRole('link',{name:'通知'}));
 expect(screen.getByRole('heading',{name:'通知',level:2})).toHaveFocus();
 expect(within(screen.getByRole('region',{name:'通知'})).getByText('real notification controls')).toBeVisible();
 expect(screen.queryByRole('button',{name:'退出本设备'})).toBeNull();
 fireEvent.click(within(nav).getByRole('link',{name:'手机'}));expect(within(screen.getByRole('region',{name:'手机'})).getByRole('button',{name:'退出本设备'})).toBeVisible();
});
it("renames the exact Bridge once without changing its binding or sending",async()=>{
 const rename=vi.fn().mockResolvedValue(undefined),select=vi.fn();
 render(<UnifiedWorkbench {...base} selectedWorkstreamId="exact-a" surface="WORKSPACE" onRenameBridge={rename} onSelectWorkstream={select}/>);
 fireEvent.click(screen.getByRole("button",{name:"Bridge 操作"}));fireEvent.click(screen.getByRole("button",{name:"重命名"}));
 fireEvent.change(screen.getByRole("textbox",{name:"名称"}),{target:{value:"  owner title  "}});
 fireEvent.click(screen.getByRole("button",{name:"保存"}));await waitFor(()=>expect(rename).toHaveBeenCalledExactlyOnceWith("exact-a","owner title"));expect(select).not.toHaveBeenCalled();
});


it("browser Back returns an exact Bridge reader to the directory",async()=>{
 history.replaceState({},"","/mobile");let open:(id:string)=>void=()=>{};
 function App(){const[surface,setSurface]=useState<WorkbenchSurface>("BRIDGES");const[selected,setSelected]=useState<string>();open=id=>{setSelected(id);setSurface("WORKSPACE");};return <UnifiedWorkbench {...base} surface={surface} onSurfaceChange={setSurface} selectedWorkstreamId={selected} onSelectWorkstream={setSelected} bridgePanel={<div>retained reader</div>}/>;}
 render(<App/>);act(()=>{open("exact-a");});
 await waitFor(()=>expect(history.state?.aiwrRoute?.surface).toBe("WORKSPACE"));
 act(()=>history.back());
 await screen.findByRole("heading",{name:/^对话$/});
 expect(screen.getByText("retained reader")).not.toBeVisible();
});

it("menu-to-rename waits for the old history layer without closing the new sheet",async()=>{
 history.replaceState({},"","/mobile");
 render(<UnifiedWorkbench {...base} selectedWorkstreamId="exact-a" surface="WORKSPACE" onRenameBridge={vi.fn().mockResolvedValue(undefined)}/>);
 fireEvent.click(screen.getByRole("button",{name:"Bridge 操作"}));
 const menuEntry=history.state.aiwrLayer;
 fireEvent.click(screen.getByRole("button",{name:"重命名"}));
 await waitFor(()=>expect(history.state.aiwrLayer).toBeTruthy());
 await waitFor(()=>expect(history.state.aiwrLayer).not.toBe(menuEntry));
 expect(screen.getByRole("textbox",{name:"名称"})).toBeVisible();
 act(()=>history.back());
 await waitFor(()=>expect(screen.queryByRole("textbox",{name:"名称"})).not.toBeInTheDocument());
});

it.each(["/","/mobile"])("%s quick navigation reuses the to-do activity reading; only the shared clock requests again",async(path)=>{
 vi.useFakeTimers();const oldPath=location.pathname;history.replaceState({},"",path);
 const bounds=vi.spyOn(Element.prototype,"getBoundingClientRect").mockReturnValue({x:20,y:100,top:100,bottom:218,left:20,right:400,width:380,height:118,toJSON:()=>({})});
 const cache=new ReadModelCache(()=>undefined);const load=vi.fn(async()=>[{workstreamId:"exact-a",bindingRevision:1,sides:[{role:"EXECUTION" as const,endpointId:"e",state:"THINKING" as const,checkedAt:Date.now()}]}]);const api=cachedBridgeActivity(load,cache);
 function App(){const[surface,setSurface]=useState<WorkbenchSurface>("NOTIFICATIONS");return <UnifiedWorkbench {...base} surface={surface} onSurfaceChange={setSurface} bridgeActivityApi={api}/>;}
 try{
  render(<App/>);await act(async()=>{});expect(load).toHaveBeenCalledTimes(1);
  const nav=document.querySelector("main") as HTMLElement;const go=(name:string)=>within(name==="设置"?nav:screen.getByRole("navigation",{name:path==="/mobile"?"主导航":"桌面导航"})).getAllByRole("button",{name})[0];
  for(let n=0;n<5;n++)for(const name of ["对话","设置","对话",path==="/mobile"?"工作台":"待办"]){await act(async()=>{fireEvent.click(go(name));});}
  expect(load).toHaveBeenCalledTimes(1);
  await act(async()=>{await vi.advanceTimersByTimeAsync(5000);});expect(load).toHaveBeenCalledTimes(2);
  await act(async()=>{fireEvent.click(go(path==="/mobile"?"工作台":"待办"));await vi.advanceTimersByTimeAsync(5000);});expect(load).toHaveBeenCalledTimes(3);
  await act(async()=>{fireEvent.click(go("对话"));});expect(load).toHaveBeenCalledTimes(3);
 }finally{cleanup();cache.dispose();bounds.mockRestore();history.replaceState({},"",oldPath);vi.useRealTimers();}
});

it("keeps the real quota reading mounted in Settings across rapid main navigation",async()=>{
 vi.useFakeTimers();const read=vi.fn(async()=>({status:"AVAILABLE" as const,reason:null,observedAt:Date.now(),buckets:[{id:"codex",windows:[{slot:"primary",usedPercent:36,remainingPercent:64,windowDurationMins:10080,resetsAt:null}]}]}));const quotaApi={read};
 function App(){const[surface,setSurface]=useState<WorkbenchSurface>("SETTINGS");return <UnifiedWorkbench {...base} surface={surface} onSurfaceChange={setSurface} quotaPanel={<CodexQuota api={quotaApi}/>}/>;}
 try{render(<App/>);await act(async()=>{});fireEvent.click(screen.getByRole("link",{name:"用量"}));expect(screen.getByText("每周剩余 64%")).toBeVisible();const settings=screen.getByText("每周剩余 64%").closest("section");const nav=document.querySelector(".r2-rail") as HTMLElement;
  for(let n=0;n<4;n++)for(const name of ["待办","对话","设置","对话"]){await act(async()=>{fireEvent.click(within(nav).getByRole("button",{name}));});if(name==="设置"){expect(screen.getByText("每周剩余 64%")).toBeVisible();expect(screen.queryByText("读取中…")).toBeNull();expect(read).toHaveBeenCalledTimes(1);expect(screen.getByText("每周剩余 64%").closest("section")).toBe(settings);}}
  expect(read).toHaveBeenCalledTimes(1);
 }finally{cleanup();vi.useRealTimers();}
});

it('exposes AGY permission controls in the desktop Connections settings',async()=>{render(<UnifiedWorkbench {...base} surface="SETTINGS" antigravitySettingsPanel={<div>AGY permission control fixture</div>}/>);fireEvent.click(screen.getByText('Antigravity'));expect(await screen.findByText('AGY permission control fixture')).toBeVisible();});

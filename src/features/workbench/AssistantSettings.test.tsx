import {StrictMode} from "react";
import {cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {afterEach,it,expect,vi} from "vitest";
import {AssistantSettings,type AssistantSettingsApi} from "./AssistantSettings";
import {setLanguagePreference} from "../../i18n";
afterEach(()=>{cleanup();setLanguagePreference("zh-CN");});
function api():AssistantSettingsApi{return {view:vi.fn().mockResolvedValue({mcpUrl:"https://qa.invalid/mcp",grants:[],bridges:[]}),create:vi.fn().mockResolvedValue({}),revoke:vi.fn().mockResolvedValue({})};}
it("connects the whole instance by explicit owner action without requiring a business brief",async()=>{
 setLanguagePreference("zh-CN");const a=api();render(<AssistantSettings api={a}/>);expect(a.create).not.toHaveBeenCalled();fireEvent.click(await screen.findByRole("button",{name:"添加助手"}));
 expect(screen.queryByLabelText("Brief / Insight")).toBeNull();expect(screen.queryByLabelText("Bridge")).toBeNull();expect(screen.getByRole("button",{name:"连接助手"})).toBeEnabled();fireEvent.click(screen.getByRole("button",{name:"连接助手"}));
 await waitFor(()=>expect(a.create).toHaveBeenCalledExactlyOnceWith({label:"Dot",expiresAt:expect.any(Number)}));expect(await screen.findByRole("status")).toHaveTextContent("授权已添加");
});
it("keeps the assistant name after failure and uses English chrome",async()=>{
 setLanguagePreference("en");const a=api();vi.mocked(a.create).mockRejectedValue(Error("ASSISTANT_GRANT_INVALID"));render(<AssistantSettings api={a}/>);fireEvent.click(await screen.findByRole("button",{name:"Add assistant"}));fireEvent.change(screen.getByLabelText("Assistant name"),{target:{value:"我的 Dot"}});fireEvent.click(screen.getByRole("button",{name:"Connect assistant"}));
 expect(await screen.findByRole("alert")).toHaveTextContent("The operation did not complete");expect(screen.getByLabelText("Assistant name")).toHaveValue("我的 Dot");
});
it("identifies old grants without elevating them and allows explicit revocation in Traditional Chinese",async()=>{
 setLanguagePreference("zh-TW");const a=api();vi.mocked(a.view).mockResolvedValue({mcpUrl:null,bridges:[],grants:[{id:"old",scope:"BRIDGE",workstreamId:"old-bridge",sourceRole:"DECISION",label:"Old client",rules:[],expiresAt:Date.now()+86400000,revokedAt:null}]});render(<AssistantSettings api={a}/>);
 expect(await screen.findByText(/舊授權/)).toBeVisible();fireEvent.click(screen.getByRole('button',{name:'撤銷 Old client 的授權'}));expect(a.revoke).not.toHaveBeenCalled();fireEvent.click(screen.getByRole('button',{name:'確認撤銷授權'}));await waitFor(()=>expect(a.revoke).toHaveBeenCalledExactlyOnceWith('old'));
 fireEvent.click(screen.getByRole('button',{name:'新增助手'}));expect(screen.getByText(/可以操作整個 Starling/)).toBeVisible();fireEvent.change(screen.getByLabelText('助手名稱'),{target:{value:' '}});expect(screen.getByRole('button',{name:'連接助手'})).toBeDisabled();
});

it("copies the complete locale-specific deployment and delegation prompt with the configured endpoint without creating authority",async()=>{
 const write=vi.fn().mockResolvedValue(undefined);Object.defineProperty(navigator,"clipboard",{value:{writeText:write},configurable:true});setLanguagePreference("en");const a=api();render(<AssistantSettings api={a}/>);fireEvent.click(await screen.findByRole("button",{name:/ChatGPT/}));fireEvent.click(screen.getByRole("button",{name:"Copy for AI assistant"}));await waitFor(()=>expect(write).toHaveBeenCalledOnce());const prompt=write.mock.calls[0][0];expect(prompt).toContain("https://qa.invalid/mcp");expect(prompt).toContain("scope=INSTANCE");expect(prompt).toContain("401/invalid_token is expected");expect(prompt).toContain("requestId");expect(prompt).toContain("actual user-message reference");expect(a.create).not.toHaveBeenCalled();expect(a.revoke).not.toHaveBeenCalled();
});
it("blocks copying setup until a real HTTPS MCP entrance exists",async()=>{
 const a=api();vi.mocked(a.view).mockResolvedValue({mcpUrl:null,grants:[],bridges:[]});render(<AssistantSettings api={a}/>);fireEvent.click(await screen.findByRole("button",{name:/ChatGPT/}));fireEvent.click(screen.getByText("预览要复制的指令"));expect(screen.getByRole("button",{name:"复制给 AI 助手"})).toBeDisabled();expect(screen.queryByText(/<MCP_URL_FROM_AGBRIO_SETTINGS>/)).toBeNull();expect(a.create).not.toHaveBeenCalled();
});

it('refreshes a real address after the existing phone connection becomes available and copies complete manual steps',async()=>{
 const a=api();vi.mocked(a.view).mockResolvedValueOnce({mcpUrl:null,bridges:[],grants:[]});const write=vi.fn().mockResolvedValue(undefined);Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:write}});render(<AssistantSettings api={a}/>);fireEvent.click(await screen.findByRole('button',{name:'Claude Code'}));expect(screen.getByRole('button',{name:'去 Claude 添加连接'})).toBeDisabled();fireEvent.click(screen.getByRole('button',{name:'刷新连接信息'}));await waitFor(()=>expect(screen.getByRole('region',{name:'当前 MCP 地址'})).toHaveTextContent('https://qa.invalid/mcp'));expect(screen.getByRole('region',{name:'当前 MCP 地址'})).toHaveTextContent('https://qa.invalid/mcp');fireEvent.click(screen.getByRole('navigation',{name:'Claude 连接步骤'}).querySelectorAll('button')[1]);fireEvent.click(screen.getByText('复制完整手动步骤'));fireEvent.click(screen.getByRole('button',{name:'复制手动添加步骤'}));await waitFor(()=>expect(write).toHaveBeenCalled());const text=write.mock.calls[0][0];for(const value of ['https://qa.invalid/mcp','claude mcp get starling','PowerShell','starling_read_app','codex_wait'])expect(text).toContain(value);expect(text).not.toContain('<');expect(a.create).not.toHaveBeenCalled();expect(a.revoke).not.toHaveBeenCalled();
});
it('reads fresh connection details when returning from Claude authorization without installing plugins or granting access',async()=>{const a=api();render(<AssistantSettings api={a}/>);fireEvent.click(await screen.findByRole('button',{name:'Claude Code'}));vi.mocked(a.view).mockResolvedValue({mcpUrl:'https://user-b.invalid/mcp',grants:[],bridges:[]});fireEvent(window,new Event('focus'));await waitFor(()=>expect(screen.getByRole('region',{name:'当前 MCP 地址'})).toHaveTextContent('https://user-b.invalid/mcp'));expect(a.create).not.toHaveBeenCalled();expect(a.revoke).not.toHaveBeenCalled();});
it('retains the newest connection read across StrictMode remounts',async()=>{const a=api();let first!:(v:Awaited<ReturnType<AssistantSettingsApi['view']>>)=>void;vi.mocked(a.view).mockImplementationOnce(()=>new Promise(resolve=>{first=resolve;}));render(<StrictMode><AssistantSettings api={a}/></StrictMode>);fireEvent.click(await screen.findByRole('button',{name:'Claude Code'}));first({mcpUrl:null,bridges:[],grants:[]});await waitFor(()=>expect(screen.getByRole('region',{name:'当前 MCP 地址'})).toHaveTextContent('https://qa.invalid/mcp'));expect(a.create).not.toHaveBeenCalled();});
it('renews one connection with one press and leaves older kinds of grants without the button',async()=>{
 const a=api(),row={workstreamId:'',sourceRole:'BOTH',rules:[],revokedAt:null,expiresAt:Date.now()+5*86400000};a.renew=vi.fn().mockResolvedValue({});
 vi.mocked(a.view).mockResolvedValue({mcpUrl:null,bridges:[],grants:[{...row,id:'g1',scope:'INSTANCE',approvalMode:'CONVERSATION_REVIEW',label:'claude'},{...row,id:'old',scope:'BRIDGE',label:'Old'}] as never});
 render(<AssistantSettings api={a}/>);expect(await screen.findAllByText(/还剩 5 天/)).toHaveLength(2);expect(screen.queryByRole('button',{name:'给 Old 续期 30 天'})).toBeNull();
 fireEvent.click(screen.getByRole('button',{name:'给 claude 续期 30 天'}));await waitFor(()=>expect(a.renew).toHaveBeenCalledExactlyOnceWith('g1'));expect(await screen.findByRole('status')).toHaveTextContent('不用重新登录');
 vi.mocked(a.renew!).mockRejectedValueOnce(Error('X'));fireEvent.click(screen.getByRole('button',{name:'给 claude 续期 30 天'}));expect(await screen.findByRole('alert')).toHaveTextContent('操作未完成');
});

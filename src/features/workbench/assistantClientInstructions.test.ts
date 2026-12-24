import {describe,expect,it} from "vitest";
import {assistantMcpConfig} from "./assistantClientInstructions";
import {assistantSetupInstructions,assistantTakeoverInstructions} from "./assistantSetupInstructions";
import {claudeCodeAddCommand} from "./claudeConnectionInstructions";

it.each(['zh-CN','zh-TW','en'] as const)('Claude setup in %s requires actual installation, authentication and tool evidence',language=>{
 const prompt=assistantSetupInstructions('https://fixture.invalid/mcp',language,'claude');
 for(const expected of ['claude --version','claude mcp list','claude mcp get starling','claude mcp add --transport http --scope user starling','/mcp','starling_read_app','approvalMode','expiresAt','Add connectors','sourceSequence','nextActionInput','UNKNOWN'])expect(prompt).toContain(expected);
 expect(prompt).not.toContain('https://chatgpt.com/plugins');expect(prompt).toContain('claude plugin install starling-agents@starling --scope user --json');expect(prompt).toContain('claude plugin marketplace add');
 if(language==='en')expect(prompt).not.toMatch(/[\u3400-\u9fff]/);
 expect(assistantTakeoverInstructions(language,'claude')).toContain('sourceSequence');
});
it('never produces an executable add command for missing or credential-bearing entrances',()=>{
 for(const url of [null,'http://fixture.invalid/mcp','https://user:secret@fixture.invalid/mcp','https://fixture.invalid/mcp?token=secret','not-a-url'])expect(claudeCodeAddCommand(url)).toBeNull();
 expect(claudeCodeAddCommand('https://fixture.invalid/mcp')).toBe("claude mcp add --transport http --scope user starling 'https://fixture.invalid/mcp'");
});
describe("client-independent connection instructions",()=>{
 it("exports only credential-free standard configuration",()=>{
  expect(JSON.parse(assistantMcpConfig("https://fixture.invalid/mcp")!)).toEqual({mcpServers:{starling:{type:"streamableHttp",url:"https://fixture.invalid/mcp"}}});
  for(const url of [null,"http://fixture.invalid/mcp","https://user:secret@fixture.invalid/mcp","https://fixture.invalid/mcp?token=private","https://fixture.invalid/mcp#private","https://fixture.invalid/other","not a url"]){expect(assistantMcpConfig(url)).toBeNull();}
 });
 it.each(["zh-CN","zh-TW","en"] as const)("keeps both general routes independent of Dot in %s",language=>{
  for(const route of ["workbuddy","generic"] as const){
   const prompt=assistantSetupInstructions("https://fixture.invalid/mcp",language,route);
   expect(prompt).toContain(route==="workbuddy"?'"type": "streamableHttp"':"Transport: Streamable HTTP");expect(prompt).toContain("OAuth");expect(prompt).toContain("PKCE");expect(prompt).toContain("Dot");
   expect(prompt).not.toContain("https://chatgpt.com/plugins");expect(prompt).not.toContain("https://learn.chatgpt.com/docs/dots");
   const takeover=assistantTakeoverInstructions(language,route);for(const guard of ["requestId","payloadHash","UNKNOWN","ruleId=null","decisionId=null","receipt","bindingRevision"]){expect(takeover).toContain(guard);}
   if(language==="en")expect(prompt).not.toMatch(/[\u3400-\u9fff]/);
  }
 });
 it("gates event wake and reports instead of claiming every MCP client can run unattended",()=>{
  const prompt=assistantSetupInstructions("https://fixture.invalid/mcp","en","workbuddy");
  expect(prompt).toContain("ON-DEMAND ONLY");expect(prompt).toContain("do not create a polling task");expect(prompt).toContain("not installed tools");expect(prompt).toContain("no pasted bearer token");expect(prompt).toContain("refresh_token");expect(prompt).toContain('"mcpServers"');
  expect(assistantSetupInstructions("https://fixture.invalid/mcp","en","cloud")).toContain("ChatGPT Plugins");
  expect(assistantSetupInstructions("https://fixture.invalid/mcp","en","local")).toContain("local Codex");
 });
});

it.each(['zh-CN','zh-TW','en'] as const)('creation instructions expose live model, reasoning and speed choices in %s',language=>{const text=assistantTakeoverInstructions(language,'generic');for(const key of ['starling_list_codex_models','model','effort','serviceTier','default','settings'])expect(text).toContain(key);});

it.each(['zh-CN','zh-TW','en'] as const)('does not output executable or credential-bearing setup when the address is missing (%s)',language=>{for(const url of [null,'<MCP_URL>','https://user:private-key@fixture.invalid/mcp'])for(const route of ['claude','cloud','workbuddy','generic','local'] as const){const text=assistantSetupInstructions(url,language,route);expect(text).not.toContain('<MCP_URL');expect(text).not.toContain('private-key');expect(text).not.toContain('claude mcp add');expect(text).not.toContain('mcpServers');}});

it.each(['cloud','local','claude','generic','workbuddy'] as const)('exposes a discoverable failure protocol on the %s route',route=>{const p=assistantSetupInstructions('https://fixture.invalid/mcp','en',route);for(const word of ['DeliveryHelp','SendConversationFallback','READ_ONLY_FAILED','RequestId','NOT_SENT','authorized','receipt'])expect(p).toContain(word);expect(p).toContain('BLOCKED_MCP');});

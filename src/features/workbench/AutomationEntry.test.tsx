import {cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {AutomationEntry} from './AutomationEntry';

afterEach(()=>{cleanup();vi.unstubAllGlobals();});

it('opens a single launcher and copies the real endpoint and installed CLI command',async()=>{
 const writeText=vi.fn().mockResolvedValue(undefined);
 vi.stubGlobal('navigator',Object.assign(Object.create(navigator),{clipboard:{writeText}}));
 const api={mcp:vi.fn().mockResolvedValue('https://example.test/mcp'),cli:vi.fn().mockResolvedValue("D:/Owner's Programs/Agbrio/app-control/control.ps1")};
 render(<AutomationEntry api={api}/>);
 expect(api.mcp).not.toHaveBeenCalled();
 fireEvent.click(screen.getByRole('button',{name:'MCP & CLI'}));
 expect(await screen.findByRole('dialog',{name:'Starling MCP & CLI'})).toBeVisible();
 fireEvent.click(await screen.findByRole('button',{name:'复制提示词'}));
 fireEvent.click(await screen.findByRole('button',{name:'复制命令'}));
 await waitFor(()=>expect(writeText).toHaveBeenCalledTimes(2));
 expect(writeText.mock.calls[0][0]).toContain('https://example.test/mcp');
 expect(writeText.mock.calls[0][0]).toContain('starling_capabilities');
 expect(writeText.mock.calls[1][0]).toBe("pwsh -NoProfile -File 'D:/Owner''s Programs/Agbrio/app-control/control.ps1' -Command Capabilities");
 fireEvent.click(screen.getByRole('button',{name:'关闭'}));
 expect(screen.queryByRole('dialog')).toBeNull();
});

it('routes missing MCP setup to the actual settings and does not offer a fabricated CLI path',async()=>{
 const onConfigure=vi.fn();
 render(<AutomationEntry api={{mcp:async()=>null,cli:async()=>null}} onConfigure={onConfigure}/>);
 fireEvent.click(screen.getByRole('button',{name:'MCP & CLI'}));
 expect(await screen.findByText('暂时无法读取本机 CLI 路径。')).toBeVisible();
 for(const name of ['复制提示词','复制 MCP 地址','复制命令','复制规范'])expect(screen.getByRole('button',{name})).toBeDisabled();
 fireEvent.click(await screen.findByRole('button',{name:'打开 AI 助手设置'}));
 expect(onConfigure).toHaveBeenCalledOnce();
 expect(screen.queryByRole('dialog')).toBeNull();
});

it('shows web AI instructions and copies only the actual MCP URL',async()=>{
 const writeText=vi.fn().mockResolvedValue(undefined);
 vi.stubGlobal('navigator',Object.assign(Object.create(navigator),{clipboard:{writeText}}));
 render(<AutomationEntry api={{mcp:async()=> 'https://owner.example/mcp'}}/>);
 fireEvent.click(screen.getByRole('button',{name:'MCP & CLI'}));
 fireEvent.click(await screen.findByRole('button',{name:'复制 MCP 地址'}));
 await waitFor(()=>expect(writeText).toHaveBeenCalledWith('https://owner.example/mcp'));
 expect(screen.getByText(/打开网页 AI 的设置、应用或插件/)).toBeVisible();
 expect(screen.getByText(/身份验证选 OAuth/)).toBeVisible();
 expect(document.querySelector('details')).toBeNull();
 expect(screen.getByText(/打开侧边栏的 MCP & CLI 获取本机命令/)).toBeVisible();
});

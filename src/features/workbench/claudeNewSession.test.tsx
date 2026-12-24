import {cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {NewConversationForm} from './NewConversationForm';
import {claudeSessionLink} from './claudeNewSession';
import type {ConversationCreationApi} from './conversationCreationApi';

afterEach(()=>{cleanup();localStorage.clear();vi.unstubAllGlobals();});
it('fills the prompt and folder, and leaves out a prompt that is too long for a Windows link',()=>{
 const link=claudeSessionLink(' D:/项目 A&B ','先读 README\n再列计划');const url=new URL(link.url);
 expect(link.prefilled).toBe(true);expect(link.url.startsWith('claude://code/new?')).toBe(true);
 expect(url.searchParams.get('q')).toBe('先读 README\n再列计划');expect(url.searchParams.get('folder')).toBe('D:/项目 A&B');
 const long=claudeSessionLink('D:/a','长'.repeat(400));expect(long.prefilled).toBe(false);expect(long.url).toBe('claude://code/new?folder=D%3A%2Fa');
 expect(claudeSessionLink('','hi').url).toBe('claude://code/new?q=hi');
});
const api=():ConversationCreationApi=>({options:vi.fn(async()=>({providers:[{id:'CODEX',label:'Codex',available:true},{id:'CLAUDE_CODE',label:'Claude Code',available:false,reason:'CLAUDE_DESKTOP_NATIVE_CREATION_PENDING'}],projects:['D:/fixture'],models:[]})),create:vi.fn(),receipt:vi.fn()});
async function choose(text:string){await waitFor(()=>expect(screen.getByLabelText('Agent 平台')).toBeEnabled());fireEvent.change(screen.getByLabelText('Agent 平台'),{target:{value:'CLAUDE_CODE'}});fireEvent.change(screen.getByLabelText('项目目录'),{target:{value:'D:/fixture'}});fireEvent.change(screen.getByLabelText('第一条指令'),{target:{value:text}});}
it('opens Claude on the computer without creating or sending anything itself',async()=>{
 const value=api(),openLink=vi.fn();render(<NewConversationForm api={value} onCreated={vi.fn()} onComputer openLink={openLink}/>);await choose('开始');
 fireEvent.click(screen.getByRole('button',{name:'在 Claude 里打开'}));expect(await screen.findByText(/按回车就开始/)).toBeVisible();
 expect(openLink).toHaveBeenCalledExactlyOnceWith(claudeSessionLink('D:/fixture','开始').url);expect(value.create).not.toHaveBeenCalled();
 expect(screen.queryByLabelText('模型')).toBeNull();expect(screen.getByLabelText('第一条指令')).toHaveValue('开始');
});
it('copies a long prompt first, and does not open Claude when copying fails',async()=>{
 const writeText=vi.fn().mockRejectedValueOnce(Error('denied')).mockResolvedValue(undefined);vi.stubGlobal('navigator',Object.assign(Object.create(navigator),{clipboard:{writeText}}));
 const openLink=vi.fn(),text='长'.repeat(400);render(<NewConversationForm api={api()} onCreated={vi.fn()} onComputer openLink={openLink}/>);await choose(text);
 fireEvent.click(screen.getByRole('button',{name:'在 Claude 里打开'}));expect(await screen.findByRole('alert')).toHaveTextContent('没能自动复制');expect(openLink).not.toHaveBeenCalled();
 fireEvent.click(screen.getByRole('button',{name:'在 Claude 里打开'}));expect(await screen.findByText(/已帮你复制/)).toBeVisible();expect(writeText).toHaveBeenLastCalledWith(text);expect(openLink).toHaveBeenCalledOnce();
});
it('sends phone users to the computer',async()=>{
 render(<NewConversationForm api={api()} onCreated={vi.fn()} onComputer={false}/>);await choose('开始');
 expect(screen.getByText('请到电脑上的 Starling 新建 Claude 对话。')).toBeVisible();expect(screen.getByRole('button',{name:'在 Claude 里打开'})).toBeDisabled();
});

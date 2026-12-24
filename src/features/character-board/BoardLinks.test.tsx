import {afterEach,expect,it,vi} from 'vitest';
import {act,cleanup,fireEvent,render,screen} from '@testing-library/react';
import {BoardLinks} from './BoardLinks';
import {PublishedBoardSettings} from './PublishedBoardSettings';
import type {publishedBoardApi} from './publishedBoardApi';
import {selectBoard,selectedBoard} from './boardSelection';
afterEach(()=>{cleanup();localStorage.clear();sessionStorage.clear();});
const rows=[{id:'chain',title:'生产链路',revision:'1',available:true},{id:'other',title:'方案对比',revision:'1',available:true}];
it('opens a board by name from the navigation and follows a choice made on the board page',async()=>{
 const open=vi.fn(),api={list:vi.fn(async()=>rows)};render(<BoardLinks active enabled open={open} api={api}/>);
 fireEvent.click(await screen.findByRole('button',{name:'生产链路'}));expect(open).toHaveBeenCalledOnce();expect(selectedBoard()).toBe('chain');expect(screen.getByRole('button',{name:'生产链路'})).toHaveAttribute('aria-pressed','true');
 act(()=>selectBoard('other'));expect(screen.getByRole('button',{name:'方案对比'})).toHaveAttribute('aria-pressed','true');
});
it('stays out of the way with no boards, and reads nothing on a phone',async()=>{
 const api={list:vi.fn(async()=>[])};const view=render(<BoardLinks active enabled open={vi.fn()} api={api}/>);await act(async()=>{});expect(view.container).toBeEmptyDOMElement();view.unmount();
 api.list.mockClear();render(<BoardLinks active enabled={false} open={vi.fn()} api={api}/>);await act(async()=>{});expect(api.list).not.toHaveBeenCalled();
});
it("shows the built-in production chain, which cannot be disconnected",async()=>{
 const chain={id:'production-chain',title:'生产链路',revision:'',available:true,kind:'CHAIN' as const},open=vi.fn();
 const api={list:async()=>[chain],help:async()=>({boards:{cliPath:null}}),publish:vi.fn(),remove:vi.fn()} as unknown as typeof publishedBoardApi;
 render(<PublishedBoardSettings api={api} onOpen={open}/>);
 expect(await screen.findByText('生产链路')).toBeVisible();expect(screen.getByText(/内置 · 跟着电脑上的链路服务更新/)).toBeVisible();
 expect(screen.queryByRole('button',{name:'取消接入'})).toBeNull();
 fireEvent.click(screen.getByRole('button',{name:'打开'}));expect(selectedBoard()).toBe('production-chain');expect(open).toHaveBeenCalledOnce();
});

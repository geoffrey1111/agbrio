import {afterEach,expect,it} from 'vitest';
import {act,cleanup,fireEvent,render,screen,within} from '@testing-library/react';
import {useState} from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import {MarkdownMessage} from './MarkdownMessage';
import {useBackLayer} from '../workbench/navigationHistory';

const media=async(source:string)=>({filename:source,mime:'application/octet-stream',data:btoa(source==='a.md'?'# First document\n\n[second](b.md)':'# Second document')});
function Conversation(){
 const [open,setOpen]=useState(true);
 useBackLayer(open,()=>setOpen(false));
 return <><p>{open?'Conversation retained':'Conversation closed'}</p><Dialog.Root open={open} onOpenChange={setOpen}><Dialog.Portal><Dialog.Overlay/><Dialog.Content aria-describedby={undefined}><Dialog.Title>Original conversation</Dialog.Title><MarkdownMessage text="[first](a.md)" media={media}/></Dialog.Content></Dialog.Portal></Dialog.Root></>;
}
afterEach(()=>{cleanup();history.replaceState(null,'','/');window.dispatchEvent(new PopStateEvent('popstate'));});
async function openSecond(){
 render(<Conversation/>);fireEvent.click(screen.getByRole('link',{name:'first'}));
 const first=await screen.findByRole('dialog',{name:'a.md'});
 fireEvent.click(await within(first).findByRole('link',{name:'second'}));
 return screen.findByRole('dialog',{name:'b.md'});
}
it('closing a linked document returns to its parent file and retains the conversation',async()=>{
 const second=await openSecond();fireEvent.click(within(second).getByRole('button',{name:'关闭预览'}));
 const first=await screen.findByRole('dialog',{name:'a.md'});
 await act(async()=>{await new Promise(resolve=>setTimeout(resolve,25));});
 expect(first.isConnected).toBe(true);expect(screen.getByText('Conversation retained')).toBeInTheDocument();
 fireEvent.click(within(first).getByRole('button',{name:'关闭预览'}));
 await screen.findByRole('dialog',{name:'Original conversation'});
});
it('browser Back dismisses only the top file in a nested preview',async()=>{
 await openSecond();act(()=>history.back());
 await screen.findByRole('dialog',{name:'a.md'});
 expect(screen.getByText('Conversation retained')).toBeInTheDocument();
});
it('the explicit return button retains the parent file and conversation',async()=>{
 const second=await openSecond();
 fireEvent.click(within(second).getByRole('button',{name:'返回上一文件'}));
 await screen.findByRole('dialog',{name:'a.md'});
 await act(async()=>{await new Promise(resolve=>setTimeout(resolve,25));});
 expect(screen.getByText('Conversation retained')).toBeInTheDocument();
 expect(screen.getByRole('dialog',{name:'a.md'})).toBeInTheDocument();
});
it('Escape dismisses only the top file',async()=>{
 await openSecond();fireEvent.keyDown(document,{key:'Escape',code:'Escape'});
 await screen.findByRole('dialog',{name:'a.md'});
 await act(async()=>{await new Promise(resolve=>setTimeout(resolve,25));});
 expect(screen.getByText('Conversation retained')).toBeInTheDocument();
});

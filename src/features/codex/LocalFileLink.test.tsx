import {afterEach,expect,it,vi} from 'vitest';
import {cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {MarkdownMessage} from './MarkdownMessage';
afterEach(cleanup);
const source='file:///D:/desktop/%E4%B8%B4%E6%97%B6%E5%A4%84%E7%90%86/v-tiger-pounce-formal_fixture/r2/%E9%98%B6%E6%AE%B51_%E4%BA%A4%E4%BB%98%E8%AF%B4%E6%98%8E.md';
it('copies the user’s Chinese Windows folder from the local link context menu without loading it',async()=>{
 const copy=vi.fn().mockResolvedValue(undefined),media=vi.fn();Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:copy}});
 render(<MarkdownMessage text={`[交付说明](${source})`} media={media}/>);
 fireEvent.contextMenu(screen.getByRole('link',{name:'交付说明'}));
 fireEvent.click(screen.getByRole('menuitem',{name:'复制所在目录'}));
 await waitFor(()=>expect(copy).toHaveBeenCalledWith('D:\\desktop\\临时处理\\v-tiger-pounce-formal_fixture\\r2'));
 expect(media).not.toHaveBeenCalled();expect(screen.queryByRole('menu')).not.toBeInTheDocument();
 fireEvent.contextMenu(screen.getByRole('link',{name:'交付说明'}));fireEvent.click(screen.getByRole('menuitem',{name:'复制文件路径'}));
 await waitFor(()=>expect(copy).toHaveBeenLastCalledWith('D:\\desktop\\临时处理\\v-tiger-pounce-formal_fixture\\r2\\阶段1_交付说明.md'));
});
it('keeps remote links normal and dismisses the local menu with Escape or outside pointer',()=>{
 render(<MarkdownMessage text={`[local](${source}) [web](https://example.invalid/a)`}/>);
 const web=screen.getByRole('link',{name:'web'});expect(fireEvent.contextMenu(web)).toBe(true);expect(screen.queryByRole('menu')).not.toBeInTheDocument();
 const link=screen.getByRole('link',{name:'local'});fireEvent.contextMenu(link);fireEvent.keyDown(document,{key:'Escape'});expect(screen.queryByRole('menu')).not.toBeInTheDocument();expect(link).toHaveFocus();
 fireEvent.contextMenu(link);fireEvent.pointerDown(document.body);expect(screen.queryByRole('menu')).not.toBeInTheDocument();
});
it('reports clipboard failure without claiming success',async()=>{
 Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:vi.fn().mockRejectedValue(new Error('denied'))}});
 render(<MarkdownMessage text={`[local](${source})`}/>);fireEvent.contextMenu(screen.getByRole('link',{name:'local'}));fireEvent.click(screen.getByRole('menuitem',{name:'复制文件路径'}));
 expect(await screen.findByRole('status')).toHaveTextContent('复制未成功');
});
it('Escape dismisses only the path menu inside an open file preview',async()=>{
 const media=vi.fn().mockResolvedValue({filename:'doc.md',mime:'text/markdown',data:btoa('[child](child.md)')});
 render(<MarkdownMessage text='[doc](doc.md)' media={media}/>);fireEvent.click(screen.getByRole('link',{name:'doc'}));
 const child=await screen.findByRole('link',{name:'child'});fireEvent.contextMenu(child);
 fireEvent.keyDown(screen.getByRole('menuitem',{name:'复制文件路径'}),{key:'Escape'});
 expect(screen.queryByRole('menu')).not.toBeInTheDocument();expect(screen.getByRole('dialog')).toBeInTheDocument();
});

it('reveals Chinese space and line-number paths only on the explicit menu click',async()=>{
 const media=Object.assign(vi.fn(),{revealPath:vi.fn().mockResolvedValue(undefined)});const path='D:/资料/有 空格.md:12:3';render(<MarkdownMessage text={`[文件](<${path}>)`} media={media}/>);
 fireEvent.contextMenu(screen.getByRole('link',{name:'文件'}));expect(media.revealPath).not.toHaveBeenCalled();fireEvent.click(screen.getByRole('menuitem',{name:'在资源管理器中打开'}));await waitFor(()=>expect(decodeURIComponent(media.revealPath.mock.calls[0][0])).toBe(path));expect(media).not.toHaveBeenCalled();
});
it('plain text and directory code paths offer Explorer and report missing paths',async()=>{
 const media=Object.assign(vi.fn(),{revealPath:vi.fn().mockRejectedValue('MEDIA_FILE_UNAVAILABLE')});render(<MarkdownMessage text={'D:/资料/有 空格.md:10\n\n`./不存在目录`'} media={media}/>);
 fireEvent.contextMenu(screen.getByText('D:/资料/有 空格.md:10'));fireEvent.click(screen.getByRole('menuitem',{name:'在资源管理器中打开'}));await screen.findByText('电脑上找不到这个文件，可能已经移动、改名或删除。');expect(media.revealPath).toHaveBeenCalledWith('D:/资料/有 空格.md:10');
 fireEvent.contextMenu(screen.getByText('./不存在目录'));fireEvent.click(screen.getByRole('menuitem',{name:'在资源管理器中打开'}));await waitFor(()=>expect(media.revealPath).toHaveBeenCalledWith('./不存在目录'));
});

it('handles relative directories and plain relative filenames without changing left click',async()=>{
 const media=Object.assign(vi.fn(),{revealPath:vi.fn().mockResolvedValue(undefined)});render(<MarkdownMessage text={'`src/资料`\n\nREADME.md'} media={media}/>);fireEvent.contextMenu(screen.getByText('src/资料'));fireEvent.click(screen.getByRole('menuitem',{name:'在资源管理器中打开'}));await waitFor(()=>expect(media.revealPath).toHaveBeenCalledWith('src/资料'));fireEvent.contextMenu(screen.getByText('README.md'));fireEvent.click(screen.getByRole('menuitem',{name:'在资源管理器中打开'}));await waitFor(()=>expect(media.revealPath).toHaveBeenCalledWith('README.md'));
});

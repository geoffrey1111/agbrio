import {afterEach,expect,it,vi} from 'vitest';
import {cleanup,fireEvent,render,screen,within} from '@testing-library/react';
import {MarkdownMessage} from './MarkdownMessage';
import {csvRows} from './FilePreview';
afterEach(cleanup);
const file=(filename:string,text:string)=>({filename,mime:'application/octet-stream',data:btoa(unescape(encodeURIComponent(text)))});
it('opens a UTF8 Markdown document and scopes its relative image to that document',async()=>{
 const media=vi.fn(async(source:string)=>decodeURI(source)==='docs/指南.md'?file('指南.md','# 阅读标题\n\n![diagram](pic.png)'):{filename:'pic.png',mime:'image/png',data:'fixture'});
 render(<MarkdownMessage text='[指南](docs/指南.md)' media={media}/>);fireEvent.click(screen.getByRole('link',{name:'指南'}));
 const dialog=await screen.findByRole('dialog',{name:'指南.md'});expect(await within(dialog).findByRole('heading',{name:'阅读标题'})).toBeInTheDocument();await within(dialog).findByRole('img');expect(media).toHaveBeenCalledWith('pic.png',undefined,[encodeURI('docs/指南.md')]);
 fireEvent.click(within(dialog).getByRole('button',{name:'关闭预览'}));expect(screen.queryByRole('dialog')).not.toBeInTheDocument();expect(screen.getByRole('link',{name:'指南'})).toBeInTheDocument();
});
it('preserves the open document snapshot during message refresh',async()=>{const media=vi.fn(async()=>file('a.txt','original bytes'));const view=render(<MarkdownMessage text='[open](a.txt)' media={media}/>);fireEvent.click(screen.getByRole('link'));await screen.findByText('original bytes');view.rerender(<MarkdownMessage text='later reply' media={media}/>);expect(screen.getByText('original bytes')).toBeInTheDocument();expect(media).toHaveBeenCalledTimes(1);});
it('renders JSON as inert text and reports unavailable files',async()=>{const media=vi.fn(async()=>file('a.json','{"html":"<script>alert(1)</script>"}'));render(<MarkdownMessage text='[json](a.json)' media={media}/>);fireEvent.click(screen.getByRole('link'));await screen.findByRole('dialog',{name:'a.json'});expect(document.querySelector('script')).toBeNull();cleanup();render(<MarkdownMessage text='[missing](a.txt)' media={vi.fn().mockRejectedValue(Error('missing'))}/>);fireEvent.click(screen.getByRole('link'));expect(await screen.findByRole('alert')).toHaveTextContent('文件暂不可用');});
it('parses quoted CSV multiline fields, escaped quotes and CRLF with bounds',()=>{expect(csvRows('""')).toEqual([['']]);expect(csvRows('a,b\r\n"one,two","line1\nline2"\r\n"a""b",end')).toEqual([['a','b'],['one,two','line1\nline2'],['a"b','end']]);expect(()=>csvRows('"incomplete')).toThrow();expect(()=>csvRows('abc"def')).toThrow();expect(()=>csvRows('x\n'.repeat(2002))).toThrow();});
it('renders CSV cells without executing formulas or markup',async()=>{render(<MarkdownMessage text='[table](table.csv)' media={vi.fn(async()=>file('table.csv','name,value\n<script>,"=HYPERLINK(""x"")"'))}/>);fireEvent.click(screen.getByRole('link'));expect(await screen.findByRole('cell',{name:'<script>'})).toBeInTheDocument();expect(document.querySelector('script')).toBeNull();});

it('pops the transient history entry when the close button dismisses a file',async()=>{const back=vi.spyOn(history,'back').mockImplementation(()=>{});const media=vi.fn(async()=>file('a.txt','content'));render(<MarkdownMessage text='[open](a.txt)' media={media}/>);fireEvent.click(screen.getByRole('link'));const dialog=await screen.findByRole('dialog',{name:'a.txt'});fireEvent.click(within(dialog).getByRole('button',{name:'关闭预览'}));expect(back).toHaveBeenCalledTimes(1);back.mockRestore();history.replaceState(null,'');window.dispatchEvent(new PopStateEvent('popstate'));});

it('opens an exact desktop directory through the owner command without reading bytes',async()=>{const media=Object.assign(vi.fn(),{inspect:vi.fn(async()=>({filename:'资料',mime:'',kind:'DIRECTORY' as const,size:0})),openDirectory:vi.fn(async()=>{})});render(<MarkdownMessage text="[目录](D:/work/docs)" media={media}/>);fireEvent.click(screen.getByRole('link'));await vi.waitFor(()=>expect(media.openDirectory).toHaveBeenCalledWith('D:/work/docs'));expect(media).not.toHaveBeenCalled();await vi.waitFor(()=>expect(screen.queryByRole('dialog')).toBeNull());});
it('streams a large video instead of loading base64 and refreshes expired links',async()=>{const media=Object.assign(vi.fn(),{inspect:vi.fn(async()=>({filename:'clip.mp4',mime:'video/mp4',kind:'FILE' as const,size:47*1024*1024,url:'/v1/mobile/media/files/fixture'}))});render(<MarkdownMessage text="[视频](clip.mp4)" media={media}/>);fireEvent.click(screen.getByRole('link'));const dialog=await screen.findByRole('dialog',{name:'clip.mp4'});const video=dialog.querySelector('video')!;expect(video).toHaveAttribute('src','/v1/mobile/media/files/fixture');expect(video).toHaveAttribute('playsinline');expect(within(dialog).getByRole('link',{name:'下载文件'})).toHaveAttribute('href','/v1/mobile/media/files/fixture?download=1');expect(media).not.toHaveBeenCalled();fireEvent.error(video);fireEvent.click(await screen.findByRole('button',{name:'重新读取文件'}));await vi.waitFor(()=>expect(media.inspect).toHaveBeenCalledTimes(2));});
it('does not attempt to open a desktop directory from a phone',async()=>{const media=Object.assign(vi.fn(),{inspect:vi.fn(async()=>({filename:'docs',mime:'',kind:'DIRECTORY' as const,size:0}))});render(<MarkdownMessage text="[目录](docs)" media={media}/>);fireEvent.click(screen.getByRole('link'));expect(await screen.findByText('这是电脑上的文件夹，请在桌面端点击打开。')).toBeInTheDocument();expect(media).not.toHaveBeenCalled();});

it('previews slash-prefixed Windows links and copies a file reference instead of the Tauri origin',async()=>{
 const writeText=vi.fn().mockResolvedValue(undefined);Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText}});
 const source='/D:/desktop/临时处理/report.md';const media=vi.fn(async()=>file('report.md','# Exact document'));
 render(<MarkdownMessage text={`[report](${source})`} media={media}/>);
 const link=screen.getByRole('link',{name:'report'});expect(link.getAttribute('href')).toBe('file:///D:/desktop/%E4%B8%B4%E6%97%B6%E5%A4%84%E7%90%86/report.md');
 fireEvent.click(link);await screen.findByRole('heading',{name:'Exact document'});
 fireEvent.click(screen.getByRole('button',{name:'复制文件路径'}));expect(writeText).toHaveBeenCalledWith('D:\\desktop\\临时处理\\report.md');
 fireEvent.click(screen.getByRole('button',{name:'复制所在目录'}));expect(writeText).toHaveBeenLastCalledWith('D:\\desktop\\临时处理');
 expect(media).toHaveBeenCalledWith(encodeURI(source),true);
});

it('the folder button opens the containing folder on the computer and says why when it cannot',async()=>{
 const openDirectory=vi.fn().mockResolvedValueOnce(undefined).mockRejectedValueOnce('MEDIA_FILE_UNAVAILABLE');
 const media=Object.assign(vi.fn(async()=>file('report.md','# Exact document')),{openDirectory});
 render(<MarkdownMessage text="[report](D:/资料/report.md)" media={media}/>);fireEvent.click(screen.getByRole('link',{name:'report'}));await screen.findByRole('heading',{name:'Exact document'});
 const button=screen.getByRole('button',{name:'打开所在文件夹'});fireEvent.click(button);
 expect(openDirectory).toHaveBeenCalledWith(encodeURI('D:/资料/report.md'),undefined,true);expect(screen.queryByRole('button',{name:'复制所在目录'})).not.toBeInTheDocument();
 fireEvent.click(button);expect(await screen.findByRole('status')).toHaveTextContent('电脑上找不到这个文件');
});

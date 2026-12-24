import {cleanup,fireEvent,render,screen,within} from '@testing-library/react';
import {strToU8,zipSync} from 'fflate';
import {afterEach,expect,it,vi} from 'vitest';
import {MarkdownMessage} from './MarkdownMessage';
import type {FileInfo} from './messageMedia';
import {readDocument,readWorkbook} from './officeFile';

afterEach(()=>{cleanup();vi.unstubAllGlobals();});
const zip=(files:Record<string,string>)=>zipSync(Object.fromEntries(Object.entries(files).map(([name,text])=>[name,strToU8(text)])));
const main='xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"';
const book=()=>zip({
 'xl/workbook.xml':`<workbook ${main} xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="审批" r:id="r1"/><sheet name="内部" state="hidden" r:id="r1"/><sheet name="空" r:id="r2"/></sheets></workbook>`,
 'xl/_rels/workbook.xml.rels':'<Relationships><Relationship Id="r1" Target="/xl/worksheets/sheet1.xml"/><Relationship Id="r2" Target="worksheets/sheet2.xml"/></Relationships>',
 'xl/sharedStrings.xml':`<sst ${main}><si><t>卡牌</t></si><si><r><t>伏</t></r><r><t>击</t></r><rPh><t>fu</t></rPh></si></sst>`,
 'xl/styles.xml':`<styleSheet ${main}><numFmts><numFmt numFmtId="164" formatCode="yyyy&quot;年&quot;m&quot;月&quot;d&quot;日&quot;"/></numFmts><cellXfs><xf numFmtId="0"/><xf numFmtId="164"/><xf numFmtId="9"/></cellXfs></styleSheet>`,
 'xl/worksheets/sheet1.xml':`<worksheet ${main}><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c></row><row r="3"><c r="A3" t="s"><v>1</v></c><c r="B3" s="1"><v>46380</v></c><c r="C3" s="2"><v>0.125</v></c><c r="D3"><f>1+1</f><v>0.30000000000000004</v></c><c r="E3" t="b"><v>1</v></c></row></sheetData><mergeCells><mergeCell ref="A1:C1"/></mergeCells></worksheet>`,
 'xl/worksheets/sheet2.xml':`<worksheet ${main}><sheetData/></worksheet>`,
});
it('reads visible sheets with saved values, dates, percentages and merged headers',()=>{
 const [sheet,empty,...rest]=readWorkbook(book());
 expect(rest).toHaveLength(0);expect(empty).toMatchObject({name:'空',rows:[]});expect(sheet.name).toBe('审批');expect(sheet.rows).toHaveLength(3);
 expect(sheet.rows[0][0]).toMatchObject({text:'卡牌',colSpan:3,rowSpan:1});expect(sheet.rows[0][1].hidden).toBe(true);
 expect(sheet.rows[2].map(c=>c.text)).toEqual(['伏击','2026-12-24','12.5%','0.3','TRUE']);
});
it('reads document headings, line breaks and tables, and rejects other archives',()=>{
 const w='xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"';
 const bytes=zip({'word/document.xml':`<w:document ${w}><w:body><w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:r><w:t>规则</w:t></w:r></w:p><w:p><w:r><w:t>甲</w:t><w:br/><w:t>乙</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>格</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:body></w:document>`});
 expect(readDocument(bytes)).toEqual([{kind:'heading',level:2,text:'规则'},{kind:'paragraph',text:'甲\n乙'},{kind:'table',rows:[['格']]}]);
 expect(()=>readDocument(book())).toThrow();expect(()=>readWorkbook(new Uint8Array([1,2,3]))).toThrow();
});
const served=(filename:string,bytes:Uint8Array,size=bytes.length)=>{const inspect=vi.fn(async():Promise<FileInfo>=>({filename,mime:'application/octet-stream',size,kind:'FILE',url:'/files/one'})),fetch=vi.fn(async()=>new Response(bytes as BodyInit));vi.stubGlobal('fetch',fetch);return {media:Object.assign(vi.fn(),{inspect}),inspect,fetch};};
it('opens a spreadsheet from a message as a table with sheet tabs',async()=>{
 const {media}=served('审批.xlsx',book());render(<MarkdownMessage text="[表](D:/a/审批.xlsx)" media={media}/>);fireEvent.click(screen.getByRole('link'));
 expect(await screen.findByRole('cell',{name:'伏击'})).toBeVisible();fireEvent.click(screen.getByRole('button',{name:'空'}));expect(screen.getByText('这个表格里没有可显示的内容。')).toBeVisible();
});
it('explains an unreadable office file instead of leaving a blank window',async()=>{
 const {media}=served('坏.xlsx',new Uint8Array([1,2,3]));render(<MarkdownMessage text="[表](D:/a/坏.xlsx)" media={media}/>);fireEvent.click(screen.getByRole('link'));
 expect(await screen.findByRole('alert')).toHaveTextContent('可能加了密码或已损坏');
});
it('shows unknown text types and the beginning of large text, but not binary data',async()=>{
 const large=served('运行.jsonl',strToU8('第一行\n第二行\n半'),9_000_000);render(<MarkdownMessage text="[日志](D:/a/运行.jsonl)" media={large.media}/>);fireEvent.click(screen.getByRole('link'));
 expect(await screen.findByText('文件较大，只显示开头部分。完整内容请下载查看。')).toBeVisible();expect(screen.getByText(/第二行/)).toBeVisible();expect(screen.queryByText(/半/)).toBeNull();
 expect(large.fetch).toHaveBeenCalledWith('/files/one',{headers:{Range:'bytes=0-524287'}});cleanup();
 const binary=served('存档.dat',new Uint8Array([0,255,0]));render(<MarkdownMessage text="[档](D:/a/存档.dat)" media={binary.media}/>);fireEvent.click(screen.getByRole('link'));
 expect(await screen.findByText('此文件暂不支持内置预览，可下载后查看。')).toBeVisible();
});
it('renders HTML files in a frame that cannot run scripts',async()=>{
 const media=vi.fn(async()=>({filename:'a.html',mime:'text/html',data:btoa('<script>parent.hacked=1</script><p>hi</p>')}));render(<MarkdownMessage text="[页](a.html)" media={media}/>);fireEvent.click(screen.getByRole('link'));
 await screen.findByRole('button',{name:'看源码'});const frame=document.querySelector('iframe')!;expect(frame).toHaveAttribute('sandbox','');
 fireEvent.click(screen.getByRole('button',{name:'看源码'}));expect(screen.getByText(/parent\.hacked/)).toBeVisible();
});
it('treats a bare file name as a mention: looked up on click, answered in place when absent',async()=>{
 const inspect=vi.fn(async(source:string):Promise<FileInfo>=>{if(source!=='说明.md')throw 'MEDIA_FILE_UNAVAILABLE';return {filename:'说明.md',mime:'',size:3,kind:'FILE'};});
 const media=Object.assign(vi.fn(async()=>({filename:'说明.md',mime:'',data:btoa('ok!')})),{inspect});
 render(<MarkdownMessage text={'`Battle.cs` `说明.md` `D:/a/完整.md` `*.png`'} media={media}/>);
 expect(inspect).not.toHaveBeenCalled();expect(screen.getAllByRole('link')).toHaveLength(1);expect(screen.getAllByRole('button')).toHaveLength(2);
 fireEvent.click(screen.getByRole('button',{name:'Battle.cs'}));expect(await screen.findByText('没找到这个文件，消息里只写了名字')).toBeVisible();expect(screen.queryByRole('dialog')).toBeNull();
 fireEvent.keyDown(screen.getByRole('button',{name:'说明.md'}),{key:'Enter'});expect(within(await screen.findByRole('dialog')).getByText('ok!')).toBeVisible();
});
it.each([['MEDIA_FILE_UNAVAILABLE','已经移动、改名或删除'],['MEDIA_SOURCE_EXPIRED','读不到这条消息的原始记录'],['MEDIA_NONLOCAL_REFERENCE','网络路径'],['something else','文件暂不可用']])('says what went wrong for %s',async(code,text)=>{
 const media=Object.assign(vi.fn(),{inspect:vi.fn(async()=>{throw Error(`${code} (Router HTTP 409)`);})});render(<MarkdownMessage text="[f](D:/a/b.md)" media={media}/>);fireEvent.click(screen.getByRole('link'));
 expect(await screen.findByRole('alert')).toHaveTextContent(text);
});

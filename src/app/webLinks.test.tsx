import {afterEach,expect,it,vi} from "vitest";
import {cleanup,createEvent,fireEvent,render,screen} from "@testing-library/react";
import {MarkdownMessage} from "../features/codex/MarkdownMessage";
import {openWebLinksInBrowser} from "./webLinks";
let stop=()=>{};
afterEach(()=>{stop();cleanup();});
it("hands a web address in a message to the default browser and leaves files alone",()=>{
 const open=vi.fn().mockResolvedValue(undefined);stop=openWebLinksInBrowser(open);
 render(<MarkdownMessage text={"[网页](https://example.invalid/a?b=1) http://example.invalid/plain [文件](D:/资料/报告.md) [段落](#here)"}/>);
 const web=screen.getByRole("link",{name:"网页"}),click=createEvent.click(web);fireEvent(web,click);
 expect(click.defaultPrevented).toBe(true);expect(open).toHaveBeenLastCalledWith("https://example.invalid/a?b=1");
 fireEvent.click(screen.getByRole("link",{name:"http://example.invalid/plain"}));expect(open).toHaveBeenLastCalledWith("http://example.invalid/plain");
 fireEvent.click(screen.getByRole("link",{name:"文件"}));fireEvent.click(screen.getByRole("link",{name:"段落"}));fireEvent.contextMenu(web);
 expect(open).toHaveBeenCalledTimes(2);
});

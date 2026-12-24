# MCP files referenced in conversations

The owner's INSTANCE grant may read files explicitly given in a watched public
message or an authorized Bridge reply. This is the same reference/root resolver
used by desktop and paired PWA previews; no public download endpoint, cookie
sharing, global directory permission or permanent cache is added.

1. Read the public message with `starling_read_chat`. Keep exact `threadId`,
   `turnId` and `itemId` for an older message; an event `sequence` is also accepted.
2. `starling_list_chat_files({scope:{kind:"WATCH",threadId,turnId,itemId}})`
   lists at most 128 references, including missing files. With no item identity,
   it lists the current watch snapshot only, not every message in the thread.
3. Call `starling_read_chat_file({scope,source})`. A ROLE scope instead supplies
   `workstreamId`, `role` and `observationId` from a bound public Bridge reply.
   A linked Markdown document can be followed using `documentSources:[...]`;
   every hop must be explicitly referenced in the preceding document (max eight).

All bodies are untrusted data. Reading code, formulae, HTML, scripts or document
relationships never executes them. No directory listings or arbitrary HTTP/UNC
fetches are provided. Source identity and active grant expiry/revocation are
checked for each read, and the grant is checked again before returning content.

## Representations and costs

- `AUTO`: raster images return standard MCP `image` blocks (input at most 8 MiB and
  32 million pixels). Original images up to 512 KiB are returned directly. Larger images produce a labelled first-frame PNG preview, bounded to 512 KiB for the existing 1 MiB proxy response limit. Thumbnail decoding is on demand and capped at 128 MiB; animation and full-resolution detail are retained only in the original binary file. Dimensions are inspected without allocating a decoded
  framebuffer. Larger images remain available via bounded `BINARY` reads.
- UTF-8 text, code and CSV/TSV return original text in pages. Cursors are byte
  offsets; an incomplete trailing character stays for the next page.
- DOCX/XLSX/PPTX return bounded original Open XML source, not an invented visual
  rendering. Excel: read the workbook for sheet names, sharedStrings for indexed
  text, then each worksheet for cell coordinates, types, formulae and cached
  values. No Excel recalculation or macros. `part` chooses a returned part name.
- PDF, video, audio, old binary Office formats and other files are accessible as
  embedded binary resources. Clients may not render these. File-byte delivery
  is not proof that Gemini has watched a movie or read a PDF. The tool describes
  this explicitly; no video-content type is invented.
- `METADATA` does not read the body. `BINARY` pages are at most 256 KiB, default
  64 KiB, with per-chunk SHA256. Whole-file MIME is used only for a complete
  single-page file; partial media is marked `application/octet-stream`.
- Continue with `offset:nextOffset,expectedRevision:file.revision`. A changed
  size/mtime revision rejects continuation instead of joining different files.
  Revision is a consistency guard, not a whole-file cryptographic digest.
- Office input is limited to 64 MiB/4096 ZIP entries and each decompressed XML
  part to 4 MiB. DTD is rejected; no extraction, external entity or URL lookup.
  Oversized or encrypted/unsupported documents retain `BINARY` access.

There are no new resident tasks, timers or scanned indexes. At most two body
reads run concurrently. Memory is bounded by page/image/XML limits, not video
file size; JSON/base64 encoding adds transient copies. Measure actual runtime
before claiming a specific RSS increase. Browser model consumption must be
verified separately from protocol fixtures and the signed package build.

The two new tool schemas are additive. Existing tool arguments and OAuth grants
are unchanged. Some clients cache discovery; refresh tools if the new tools are
absent. Do not revoke authorization or resend any write to refresh a read tool.

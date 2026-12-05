# MCP file image diagnosis (2026-12-06)

## Actual consumer observations

Production rc.216 was read-only tested in the existing Gemini diagnostic chat:
https://gemini.google.com/app/2bdfd7442d790041
No production execution thread received a test task.

| Input route | Payload | Actual result |
| --- | --- | --- |
| Agbrio read_chat_file IMAGE | 4336-byte PNG, ORIGINAL, 320 x 180 | Gemini correctly reported metadata but could not see pixels |
| Agbrio read_chat_file IMAGE | 4896-byte JPEG, ORIGINAL, same pixels | Gemini again could not see pixels |
| Direct Gemini attachment | Identical PNG, answer not disclosed in prompt | Random central token and all four corner colors matched local expected answer |

This excludes large-file resizing, the 512KiB preview cap, PNG alone and lack of
model vision as explanations for these reproductions. It identifies a failure
in the current Gemini custom-MCP image-consumption path. It does NOT establish
that every future Gemini version or every possible response envelope rejects
images. In particular, the new image-only envelope has not yet been tested in
installed production/Gemini. Do not call image viewing fixed merely because a
file is available or imageRepresentation exists.

Server implementation emits pure base64 in content[].type=image with mimeType;
it does not put pixels inside structuredContent or an embedded resource.
The hosted relay forwards the complete JSON body byte-for-byte, with a 16MiB
body limit; Agbrio file results have their own smaller 900KiB envelope limit.
Isolated real-HTTP and relay checks verify that typed image blocks survive.
Old discovery diagnostics intentionally did not retain tools/call bodies, so
there is no historical packet capture proving Gemini received the old image
blocks. Consumer observations and code/transport checks are distinct evidence.

Google documents a temporary TextContent JSON constraint and lack of
structuredContent support, but does not provide an explicit guarantee that an
arbitrary custom MCP image reaches model vision:
https://developers.google.com/connected-apps/mcp/server-optimization

## rc.217 changes

- Normal parallel file calls wait internally for one of two reader slots,
  up to 45 seconds, instead of failing the third call immediately with BUSY.
  Image decode remains limited to two readers / 128MiB per decode.
- Optional imageProfile=TINY_PNG or TINY_JPEG returns a labelled preview at
  most 128px on each edge and at most 16KiB encoded image bytes. AUTO is unchanged.
- Optional imageOnly=true with IMAGE emits only the image content block and
  omits text and structuredContent for envelope compatibility diagnosis.
  This is an experiment, not a claim that Gemini can consume it.
- Existing in-memory discovery diagnostics retain at most 16 file-response
  summaries: HTTP JSON built, response byte count, image MIME/base64 length,
  structuredContent presence. No filenames, paths, payloads or new disk log.
  Read via agbrio_read_app and mcpDiscovery.recentFileResponses. The phase is
  explicitly NOT a client receipt or proof of visual consumption.
- Directory links are identified as DIRECTORY with listingAllowed=false,
  rather than reported as an unavailable regular file. Directory expansion
  remains OFF: a directory reference is not blanket file authority. Deliver
  individual links in the reply or in an explicitly linked Markdown manifest.
  Existing documentSources exact-link chaining supports that manifest today.

## Reproducible image-only call after installation and schema sync

Use an already authorized scope/source from agbrio_list_chat_files:

```json
{"scope":{"kind":"WATCH","threadId":"<exact ID>","turnId":"<exact turn>","itemId":"<exact public item>"},"source":"<exact linked PNG>","format":"IMAGE","imageProfile":"TINY_JPEG","imageOnly":true}
```

Use TINY_PNG as the paired format control. Keep an unseen random image and a
normal uploaded-image positive control. Do not infer vision from successful
HTTP, base64 presence, metadata or a model's generic claim that it read a file.
A new schema may require Gemini Developer Mode Tool schemas / Sync schema;
no repeated OAuth login is prescribed.

Knowledge receipt: Level 1; METHOD-VALIDATION-002 used to separate protocol,
consumer and direct-upload control. No Candidate: this project-specific client
result does not add a new cross-project method beyond that existing entry.

## Follow-up: installed rc.217 real-consumer tests

The owner manually installed rc.217 after authorizing continuation. Native Host
Status confirmed version 0.1.35-rc.217 and a new instance. No further install
was automatically attempted.

- A fresh unknown-answer PNG with imageOnly=true produced one valid image/png
  block, base64 length 4692, complete JSON-RPC response 4816 bytes, no data URL
  prefix and no structuredContent. Gemini reported empty content / no pixels.
- The same fresh source with imageOnly=true and imageProfile=TINY_JPEG produced
  one image/jpeg block, base64 length 2444, complete response 2569 bytes, no
  structuredContent. Gemini again reported an empty result / no pixels.
- A separate 3061-byte random synthetic PNG was temporarily served through the
  existing PWA static-image route (200, image/png). Gemini reported that its
  current chat lacks a remote-image-URL-to-vision input tool. The origin fixture
  was moved out immediately after the test; no real file was publicly exposed.
- No new Google connection was added. The temporary localhost-only synthetic
  service was stopped; the new tunnel attempt was blocked by automatic review.

This establishes that neither the mixed envelope nor the tested minimal PNG or
JPEG envelope reaches vision in this current Gemini custom-app session. Normal
native attachments remain the verified working route. API URL Context support
does not prove that the consumer Gemini chat exposes that tool.

A browser attachment bridge is a separate client-side workflow, not a pure MCP
fix. The owner is being asked whether one-click native attachment delivery is
an acceptable next scope; do not silently build a new browser product or claim
that more backend format changes fixed the client limitation.

Owner scope clarification: the owner requested MCP-only trials and stopping if
those fail. A subsequent question asks only for attachment-bridge cost,
resource overhead and usage assessment; it does not authorize implementation.
Do not start extension/attachment-bridge development without a new instruction.

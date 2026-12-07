# benilla's `bevy_render` fork — what differs from upstream, and how to check

Upstream: [`bevyengine/bevy`](https://github.com/bevyengine/bevy), crate `bevy_render`, MIT OR
Apache-2.0, version `0.18.1` — the version the workspace lock resolves to. Wired in through
`[patch.crates-io]` in the workspace root, the way `kira` and `lua-src` are. The crate is copied
from the cargo registry as published (`src/`, `Cargo.toml`, `README.md` and the two licence
files); the registry's `Cargo.toml.orig`, `Cargo.lock` and cargo metadata files are left out.

## Why a fork exists at all

The stock Video window's Triple Buffering row (`gxTripleBuffer`) changes how many frames the
swapchain holds in flight, and the reference applies it at `RestartGx`, with no client restart.
`bevy_render` reads a window's `desired_maximum_frame_latency` only when it first creates that
window's surface: `extract_windows` copies it into the `ExtractedWindow` once, and the reconfigure
path in `create_surfaces` runs only on a size or present-mode change. The surface data is private,
so no code outside the crate can reconfigure it. Bevy's `main` branch has the same shape.

## Patch — `src/view/window/mod.rs`

`ExtractedWindow` gains `frame_latency_changed`, set by `extract_windows` when the window's
`desired_maximum_frame_latency` differs from the extracted copy, which it then updates. The flag
joins `size_changed` and `present_mode_changed` in the three places they decide a reconfigure:
`prepare_windows`' keep-the-swapchain-texture test, `need_surface_configuration`, and the
reconfigure branch of `create_surfaces`, which now also writes the latency into the surface
configuration.

## Patch — `src/render_resource/pipeline_cache.rs`

`create_pipeline_task` spawns each pipeline build onto the async-compute pool on macOS too, as it
does on every other native platform: the two `target_os = "macos"` lines are deleted from its
`cfg` pair. Upstream compiles inline on the render thread there, so a burst serialises naga's
WGSL→MSL translation into one frame: a Dalaran login on an M1 spent ~5 s of its loading screen on
the pipeline warm pass and still timed out. Async, the warm drains and the login clears in
8.5–9.0 s instead of 11.1–12.5 s. Upstream's exclusion rests on an unmeasured recollection
(bevyengine/bevy#10812); bevyengine/bevy#26151 proposes the same deletion.

### web_client: render pipelines compiled off the frame in the browser

Only on the `web_client` branch, and only for `wasm32`. Upstream's `create_pipeline_task` for
`wasm32` blocks on the build, and wgpu's WebGPU backend builds with
`GPUDevice.createRenderPipeline`. That call returns at once, but the browser's GPU process
compiles the pipeline in the order of the device's other commands, so the first frame that draws
a new shader variant is presented only after the compile: in Chrome a stall of 55 to 167 ms at
the start of a Hero Defense wave, with the page's own thread idle (14 to 22 ms of work in those
frames). The warm pass could not hide it either: its paced frames each waited on their
72 compiles, so the 10 s timeout cut it off before every variant had been shown.

The patch has three parts:

- `start_create_render_pipeline` asks the page for a ticket (`web_async::begin`), calls
  `device.create_render_pipeline` once to hand wgpu's descriptor to the page, awaits the page's
  promise and calls it again to collect the compiled pipeline. The page
  (`web/index.html`, `window.__benilla_pipeline`) wraps `GPUDevice.createRenderPipeline`: the
  first call starts `createRenderPipelineAsync` and returns a stand-in object, the second
  returns the compiled pipeline, or creates it the blocking way when the compile failed.
  wgpu 27 has no call for `createRenderPipelineAsync`, hence the detour through the page.
- `create_pipeline_task` for `wasm32` polls the build once. A build that finishes (a compute
  pipeline, or any pipeline on a page without the hook or with `?shadery=0`) is `Ok` or `Err`
  at once, as before. One that waits on the page's promise becomes `Creating`, a task on the
  async-compute pool, which on the web is the browser's microtask queue; `process_queue` picks
  it up as on native. Meanwhile the draw commands skip the batch, as they do on native.
- `block_on_render_pipeline` cannot block on a promise: only an idle main thread settles one.
  For a pipeline in `Creating` it builds the pipeline again the blocking way
  (`web_async::Inline`); `bevy_core_pipeline`'s upscaling is its one caller.

Measured in headless Chrome on a nine-wave Hero Defense run (`docs/WEB_KLIENT.md`): frames over
50 ms in 160 s went from 8 to 0, together with the non-blocking asset reads of the same change.

## Patch — `src/pipelined_rendering.rs`

`renderer_extract` takes the finished render app back as ever, and on a frame with an `AppExit`
keeps it in `RenderAppChannels` instead of handing it over, so the exit frame is not rendered and
no render frame runs beside `bevy_winit`'s teardown. Upstream starts that frame and then blocks in
`RenderAppChannels::drop`, with no timeout, as the windows go. Two waits on the render thread can
then never end: Metal's `nextDrawable`, whose timeout `wgpu-hal` turns off in `configure`, and a
non-Send render system (`create_surfaces` on macOS), queued for a main thread that serves nothing
in that drop. A `WOW_LIVE_FPS` run on an M1 sat at 0% CPU after its last saved-variables line.

## Patch — `src/renderer/render_device.rs`

`RenderDevice` reads the device's features and limits once, in `new`, and `features()` and
`limits()` answer from that copy; neither changes over a device's life. On native the wgpu call
is a field read. On the WebGPU backend `Device::features()` asks the browser for every feature by
name (`map_wgt_features`: a string into JS and a `GPUSupportedFeatures.has` call each) and
`limits()` reads every limit through a JS getter, and Bevy asks on each material prepare
(`StandardMaterial`'s bind-group layout entries and its bind group, for the bindless test). A Hero
Defense stress run in Chrome prepared about 340 materials a frame and spent 15 % of its CPU in
`map_wgt_features` (`web_client` branch, `docs/WEB_KLIENT.md`, phase 4).

## How to check

`diff -ru <registry>/bevy_render-0.18.1/src third_party/bevy_render/src` shows the four patches
(on the `web_client` branch a fifth, the browser part of `pipeline_cache.rs`) and nothing else;
every other file is byte-identical to the registry crate. `benilla-app`'s `video`
tests drive the window's latency through `gxTripleBuffer` and a `RestartGx`. The pipeline patch
shows on a login as `pipeline warm: N rigs drained` where it used to print `TIMED OUT`.
`benilla-app`'s `shutdown` tests exit on a non-Send render system, which hangs without the exit
patch.

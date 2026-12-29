# `egui_wgpu` destroys a texture when it frees it

Established: 2026-12-29, with `egui-wgpu` 0.38.0 and `wgpu` 30.0.2 (#288).

`egui_wgpu::Renderer::free_texture` calls `wgpu::Texture::destroy`. A command that names a destroyed texture fails validation in `Queue::submit`, and the client stops with "Texture with 'egui_texid_Managed(…)' label has been destroyed".

`egui` puts a texture in `TexturesDelta::free` of the same output that draws it for the last time, when its last `TextureHandle` is dropped in that run.

So:

- Free a texture only after the commands of the output that frees it have been submitted. SeriousX's `UiPainter` records commands that the renderer submits later, and paints one output many times over a video, so it waits for the next output.
- The `noop` backend validates this, so a test without a GPU finds it.

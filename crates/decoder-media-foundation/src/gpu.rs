//! The Direct3D 11 device that the decoder works on, and the way of its
//! pictures into memory.

use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::{
                D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                D3D11_MAP_FLAG_DO_NOT_WAIT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
                D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11CreateDevice,
                ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
            },
            Dxgi::{
                Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC},
                DXGI_ERROR_WAS_STILL_DRAWING,
            },
        },
        Media::MediaFoundation::{IMFDXGIBuffer, IMFDXGIDeviceManager},
    },
    core::{Error, Interface, Result},
};

use seriousx_core::Nv12Planes;

use crate::{
    picture::{Area, cut},
    platform::Platform,
};

/// A picture on its way from the GPU into memory.
pub(crate) struct Copy {
    texture: ID3D11Texture2D,
    size: (u32, u32),
    area: Area,
}

/// What reading a copy gives.
pub(crate) enum Read {
    Picture(Nv12Planes),
    /// The GPU is not done with it.
    Working,
    /// The picture's area does not lie in the texture.
    Outside,
}

/// A device of the first GPU, and textures that the processor can read.
pub(crate) struct Gpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    pub(crate) manager: IMFDXGIDeviceManager,
    /// The textures that no copy uses, each of `size`.
    free: Vec<ID3D11Texture2D>,
    size: (u32, u32),
}

impl Gpu {
    pub(crate) fn open(platform: &Platform) -> Result<Self> {
        let (mut device, mut context) = (None, None);
        // SAFETY: the two places outlive the call, which writes a device and
        // its context there.
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
        }
        let (Some(device), Some(context)) = (device, context) else {
            return Err(Error::empty());
        };
        let (manager, token) = platform.device_manager()?;
        // SAFETY: the decoder uses the device from threads of its own, which
        // this makes safe; the manager keeps its own reference.
        unsafe {
            let _ = device
                .cast::<ID3D11Multithread>()?
                .SetMultithreadProtected(true);
            manager.ResetDevice(&device, token)?;
        }
        Ok(Self {
            device,
            context,
            manager,
            free: Vec::new(),
            size: (0, 0),
        })
    }

    /// Copies the picture in `area` of the decoder's texture to where the
    /// processor can read it. The GPU does so after it has decoded the
    /// picture, and this does not wait for either. None when the texture is
    /// not NV12.
    pub(crate) fn start(&mut self, decoded: &IMFDXGIBuffer, area: Area) -> Result<Option<Copy>> {
        let mut texture: Option<ID3D11Texture2D> = None;
        // SAFETY: the buffer writes a reference to its texture, of the type
        // asked for by its ID.
        let index = unsafe {
            decoded.GetResource(&ID3D11Texture2D::IID, (&raw mut texture).cast())?;
            decoded.GetSubresourceIndex()?
        };
        let texture = texture.ok_or_else(Error::empty)?;
        let mut shape = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: the texture writes its description.
        unsafe { texture.GetDesc(&mut shape) };
        if shape.Format != DXGI_FORMAT_NV12 {
            return Ok(None);
        }
        let size = (shape.Width, shape.Height);
        let readable = self.readable(size)?;
        // SAFETY: both textures are NV12 and of the same size, and belong to
        // this device.
        unsafe {
            self.context
                .CopySubresourceRegion(&readable, 0, 0, 0, 0, &texture, index, None);
            // Without it the GPU can leave the copy for later.
            self.context.Flush();
        }
        Ok(Some(Copy {
            texture: readable,
            size,
            area,
        }))
    }

    /// Waits until the GPU is done with `copy`.
    pub(crate) fn finish(&self, copy: &Copy) -> Result<()> {
        // SAFETY: the memory is not read.
        unsafe {
            self.context
                .Map(&copy.texture, 0, D3D11_MAP_READ, 0, None)?;
            self.context.Unmap(&copy.texture, 0);
        }
        Ok(())
    }

    /// The picture that `copy` holds, when the GPU is done with it.
    pub(crate) fn read(&self, copy: &Copy) -> Result<Read> {
        let flags = D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: the mapped memory is read before it is unmapped: for NV12
        // it has the rows of luma and half as many of chroma, each
        // `RowPitch` bytes long.
        unsafe {
            match self
                .context
                .Map(&copy.texture, 0, D3D11_MAP_READ, flags, Some(&mut mapped))
            {
                Err(error) if error.code() == DXGI_ERROR_WAS_STILL_DRAWING => {
                    return Ok(Read::Working);
                }
                mapped => mapped?,
            }
            let (stride, rows) = (mapped.RowPitch as usize, copy.size.1 as usize);
            let picture = (!mapped.pData.is_null()).then(|| {
                let length = stride * (rows + rows / 2);
                let bytes = std::slice::from_raw_parts(mapped.pData.cast::<u8>(), length);
                cut(bytes, stride, rows, copy.area)
            });
            self.context.Unmap(&copy.texture, 0);
            Ok(picture.flatten().map_or(Read::Outside, Read::Picture))
        }
    }

    /// Takes back the texture of a copy that is not needed any more.
    pub(crate) fn give_back(&mut self, copy: Copy) {
        if copy.size == self.size {
            self.free.push(copy.texture);
        }
    }

    /// A texture of `size` that the processor can read and nothing uses.
    fn readable(&mut self, size: (u32, u32)) -> Result<ID3D11Texture2D> {
        if size != self.size {
            self.free.clear();
            self.size = size;
        }
        if let Some(texture) = self.free.pop() {
            return Ok(texture);
        }
        let shape = D3D11_TEXTURE2D_DESC {
            Width: size.0,
            Height: size.1,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_NV12,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..D3D11_TEXTURE2D_DESC::default()
        };
        let mut texture = None;
        // SAFETY: the description and the place outlive the call.
        unsafe {
            self.device
                .CreateTexture2D(&shape, None, Some(&mut texture))?;
        }
        texture.ok_or_else(Error::empty)
    }
}

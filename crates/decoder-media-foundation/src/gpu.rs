//! The Direct3D 11 device that the decoder works on, and the way of its
//! pictures into memory.

use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::{
                D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_MAP_READ,
                D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
                D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext,
                ID3D11Multithread, ID3D11Texture2D,
            },
            Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC},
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

/// A device of the first GPU, and a texture that the processor can read.
pub(crate) struct Gpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    pub(crate) manager: IMFDXGIDeviceManager,
    readable: Option<(ID3D11Texture2D, (u32, u32))>,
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
            readable: None,
        })
    }

    /// The picture in `area` of the decoder's texture. It waits until the
    /// GPU has decoded it. None when the area does not lie in the texture.
    pub(crate) fn read(
        &mut self,
        decoded: &IMFDXGIBuffer,
        area: Area,
    ) -> Result<Option<Nv12Planes>> {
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
        let readable = self.readable((shape.Width, shape.Height))?;
        // SAFETY: both textures are NV12 and of the same size, and belong to
        // this device. The mapped memory is read before it is unmapped: for
        // NV12 it has the rows of luma and half as many of chroma, each
        // `RowPitch` bytes long.
        unsafe {
            self.context
                .CopySubresourceRegion(&readable, 0, 0, 0, 0, &texture, index, None);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&readable, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let (stride, rows) = (mapped.RowPitch as usize, shape.Height as usize);
            let picture = (!mapped.pData.is_null()).then(|| {
                let length = stride * (rows + rows / 2);
                let bytes = std::slice::from_raw_parts(mapped.pData.cast::<u8>(), length);
                cut(bytes, stride, rows, area)
            });
            self.context.Unmap(&readable, 0);
            Ok(picture.flatten())
        }
    }

    /// The texture of `size` that the processor can read.
    fn readable(&mut self, size: (u32, u32)) -> Result<ID3D11Texture2D> {
        if let Some((texture, _)) = self.readable.as_ref().filter(|(_, of)| *of == size) {
            return Ok(texture.clone());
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
        let texture = texture.ok_or_else(Error::empty)?;
        self.readable = Some((texture.clone(), size));
        Ok(texture)
    }
}

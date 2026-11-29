//! Capture via Windows.Graphics.Capture (WGC).
//! Unlike GDI, this returns the DWM-composited content, so GPU-rendered windows
//! (Chrome, games, ...) are captured correctly instead of coming out black.

use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result};
use windows::{
    Foundation::TypedEventHandler,
    Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem},
    Graphics::DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    Win32::Foundation::{HMODULE, HWND},
    Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE,
    Win32::Graphics::Direct3D11::*,
    Win32::Graphics::Dxgi::IDXGIDevice,
    Win32::Graphics::Gdi::HMONITOR,
    Win32::System::WinRT::Direct3D11::{
        CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
    },
    Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop,
    core::{IInspectable, Interface, factory},
};

use crate::image_buf::Image;

pub struct Capturer {
    d3d: ID3D11Device,
    ctx: ID3D11DeviceContext,
    device: IDirect3DDevice,
}

impl Capturer {
    pub fn new() -> Result<Self> {
        let mut d3d = None;
        let mut ctx = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                Some(&mut ctx),
            )?;
        }
        let d3d: ID3D11Device = d3d.context("D3D11 device was not created")?;
        let ctx = ctx.context("D3D11 context was not created")?;
        let dxgi: IDXGIDevice = d3d.cast()?;
        let device: IDirect3DDevice =
            unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi)? }.cast()?;
        Ok(Self { d3d, ctx, device })
    }

    pub fn capture_window(&self, hwnd: HWND) -> Result<Image> {
        let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(hwnd)? };
        self.capture_item(&item, false)
    }

    pub fn capture_monitor(&self, hmon: HMONITOR) -> Result<Image> {
        let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForMonitor(hmon)? };
        self.capture_item(&item, true)
    }

    fn capture_item(&self, item: &GraphicsCaptureItem, opaque: bool) -> Result<Image> {
        let size = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &self.device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            1,
            size,
        )?;

        let (tx, rx) = mpsc::channel::<()>();
        let token = pool.FrameArrived(&TypedEventHandler::<
            Direct3D11CaptureFramePool,
            IInspectable,
        >::new(move |_, _| {
            let _ = tx.send(());
            Ok(())
        }))?;

        let session = pool.CreateCaptureSession(item)?;
        // Hide the cursor and the yellow capture border (Win11+; ignore failures on older builds)
        let _ = session.SetIsCursorCaptureEnabled(false);
        let _ = session.SetIsBorderRequired(false);
        session.StartCapture()?;

        rx.recv_timeout(Duration::from_secs(3))
            .context("timed out waiting for the first frame")?;
        let frame = pool.TryGetNextFrame()?;
        let content = frame.ContentSize()?;
        let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
        let tex: ID3D11Texture2D = unsafe { access.GetInterface()? };
        let img = self.read_texture(&tex, content.Width as u32, content.Height as u32, opaque);

        let _ = pool.RemoveFrameArrived(token);
        let _ = frame.Close();
        let _ = session.Close();
        let _ = pool.Close();
        img
    }

    fn read_texture(
        &self,
        tex: &ID3D11Texture2D,
        width: u32,
        height: u32,
        opaque: bool,
    ) -> Result<Image> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { tex.GetDesc(&mut desc) };
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        desc.MiscFlags = 0;

        let mut staging = None;
        unsafe { self.d3d.CreateTexture2D(&desc, None, Some(&mut staging))? };
        let staging = staging.context("staging texture was not created")?;
        unsafe { self.ctx.CopyResource(&staging, tex) };

        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            self.ctx
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?
        };

        let w = width.min(desc.Width);
        let h = height.min(desc.Height);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let src = mapped.pData as *const u8;
        for y in 0..h {
            let row = unsafe {
                std::slice::from_raw_parts(
                    src.add((y * mapped.RowPitch) as usize),
                    (w * 4) as usize,
                )
            };
            let dst = &mut rgba[(y * w * 4) as usize..((y + 1) * w * 4) as usize];
            for (d, s) in dst
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(row.as_chunks::<4>().0)
            {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = if opaque { 255 } else { s[3] };
            }
        }
        unsafe { self.ctx.Unmap(&staging, 0) };

        Ok(Image {
            width: w,
            height: h,
            rgba,
        })
    }
}

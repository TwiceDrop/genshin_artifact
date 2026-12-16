//! All Windows resource ownership and shader dispatch is isolated here.
use super::{error, Adapter};
use bytemuck::Pod;
use kuutar_core::Result;
use std::mem::size_of;
use std::mem::size_of_val;
use windows::core::{s, PCSTR};
use windows::Win32::Graphics::{
    Direct3D::{
        Fxc::*, ID3DBlob, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
        D3D_SRV_DIMENSION_BUFFER,
    },
    Direct3D11::*,
    Dxgi::*,
};

pub(super) struct Device {
    pub adapter: Adapter,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
}

fn factory() -> Result<IDXGIFactory1> {
    // SAFETY: The generated bindings request the matching IDXGIFactory1 IID.
    unsafe { CreateDXGIFactory1() }.map_err(|e| error("DXGI.factory", e))
}

fn description(index: u32, adapter: &IDXGIAdapter1) -> Result<Adapter> {
    let desc = unsafe { adapter.GetDesc1() }.map_err(|e| error("DXGI.description", e))?;
    let device_name = String::from_utf16_lossy(&desc.Description);
    Ok(Adapter {
        index,
        name: device_name.trim_end_matches('\0').into(),
        vendor: desc.VendorId,
        device: desc.DeviceId,
        dedicated_bytes: desc.DedicatedVideoMemory,
        software: desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0,
        double_precision: false,
        extended_doubles: false,
        unavailable: None,
    })
}

pub(super) fn enumerate() -> Result<Vec<Adapter>> {
    let dxgi = factory()?;
    let mut list = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for index in 0.. {
        let adapter = match unsafe { dxgi.EnumAdapters1(index) } {
            Ok(a) => a,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(e) => return Err(error("DXGI.enumerate", e)),
        };
        let luid = unsafe { adapter.GetDesc1() }
            .map_err(|e| error("DXGI.description", e))?
            .AdapterLuid;
        if !seen.insert((luid.HighPart, luid.LowPart)) {
            continue;
        }
        let mut info = description(index, &adapter)?;
        if let Err(e) = create(&adapter, &mut info) {
            info.unavailable = Some(e.to_string());
        }
        list.push(info);
    }
    Ok(list)
}

pub(super) fn peak_working_set() -> Result<usize> {
    use windows::Win32::System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut m = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: m is writable and the pseudo-handle refers to this process.
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb) }
        .map_err(|e| error("memory.peak_working_set", e))?;
    Ok(m.PeakWorkingSetSize)
}

pub(super) struct Kernel(ID3D11ComputeShader);
pub(super) struct Storage {
    buffer: ID3D11Buffer,
    read: ID3D11ShaderResourceView,
    write: Option<ID3D11UnorderedAccessView>,
    bytes: u32,
    stride: u32,
}

fn contents(blob: &ID3DBlob) -> &[u8] {
    // SAFETY: ID3DBlob holds the returned bytes for the borrowed lifetime.
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}

impl Device {
    /// Compile only fixed, embedded compute programs. Scripts never supply
    /// shader source. Strict floating point preserves the CPU operation order.
    pub fn compile(&self, label: &str, code: &'static str) -> Result<Kernel> {
        let (mut blob, mut diagnostic) = (None, None);
        let flags = D3DCOMPILE_ENABLE_STRICTNESS
            | D3DCOMPILE_IEEE_STRICTNESS
            | D3DCOMPILE_OPTIMIZATION_LEVEL3;
        // SAFETY: code is static, length-delimited. The two output blobs
        // and the created shader are owned by the generated COM wrappers.
        let status = unsafe {
            D3DCompile(
                code.as_ptr().cast(),
                code.len(),
                PCSTR::null(),
                None,
                None,
                s!("main"),
                s!("cs_5_0"),
                flags,
                0,
                &mut blob,
                Some(&mut diagnostic),
            )
        };
        if let Err(e) = status {
            let reason = diagnostic
                .as_ref()
                .map(|b| {
                    String::from_utf8_lossy(contents(b))
                        .trim_end_matches('\0')
                        .to_owned()
                })
                .unwrap_or_else(|| e.to_string());
            return Err(error(label, reason));
        }
        let blob = blob.ok_or_else(|| error(label, "shader compiler returned no bytecode"))?;
        let mut shader = None;
        unsafe {
            self.device
                .CreateComputeShader(contents(&blob), None, Some(&mut shader))
        }
        .map_err(|e| error(label, e))?;
        shader
            .map(Kernel)
            .ok_or_else(|| error(label, "missing compute shader"))
    }

    pub fn upload<T: Pod>(&self, items: &[T]) -> Result<Storage> {
        self.storage(
            size_of::<T>(),
            items.len(),
            Some(bytemuck::cast_slice(items)),
        )
    }

    pub fn writable<T: Pod>(&self, count: usize) -> Result<Storage> {
        self.storage(size_of::<T>(), count, None)
    }

    fn storage(&self, stride: usize, count: usize, data: Option<&[u8]>) -> Result<Storage> {
        let bytes = stride
            .checked_mul(count)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| {
                error(
                    "buffer",
                    "empty buffer or byte size exceeds D3D11 address range",
                )
            })?;
        let stride = stride as u32;
        let count = count as u32;
        let output = data.is_none();
        let mut bind = D3D11_BIND_SHADER_RESOURCE.0 as u32;
        if output {
            bind |= D3D11_BIND_UNORDERED_ACCESS.0 as u32;
        }
        let desc = D3D11_BUFFER_DESC {
            ByteWidth: bytes,
            Usage: if output {
                D3D11_USAGE_DEFAULT
            } else {
                D3D11_USAGE_IMMUTABLE
            },
            BindFlags: bind,
            MiscFlags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32,
            StructureByteStride: stride,
            ..Default::default()
        };
        let initial = data.map(|slice| D3D11_SUBRESOURCE_DATA {
            pSysMem: slice.as_ptr().cast(),
            ..Default::default()
        });
        let mut buffer = None;
        // SAFETY: data is a contiguous POD slice with exactly ByteWidth
        // bytes. CreateBuffer copies it before returning.
        unsafe {
            self.device.CreateBuffer(
                &desc,
                initial.as_ref().map(std::ptr::from_ref),
                Some(&mut buffer),
            )
        }
        .map_err(|e| error("CreateBuffer", format!("{bytes} bytes: {e}")))?;
        let buffer = buffer.ok_or_else(|| error("CreateBuffer", "missing resource"))?;
        let srv = D3D11_SHADER_RESOURCE_VIEW_DESC {
            ViewDimension: D3D_SRV_DIMENSION_BUFFER,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                Buffer: D3D11_BUFFER_SRV {
                    Anonymous1: D3D11_BUFFER_SRV_0 { FirstElement: 0 },
                    Anonymous2: D3D11_BUFFER_SRV_1 { NumElements: count },
                },
            },
            ..Default::default()
        };
        let mut read = None;
        // SAFETY: Structured SRV and UAV address the complete buffer with
        // matching element counts. Only output resources are bound as UAVs.
        unsafe {
            self.device
                .CreateShaderResourceView(&buffer, Some(&srv), Some(&mut read))
        }
        .map_err(|e| error("CreateShaderResourceView", e))?;
        let read = read.ok_or_else(|| error("CreateShaderResourceView", "missing view"))?;
        let mut write = None;
        if output {
            let uav = D3D11_UNORDERED_ACCESS_VIEW_DESC {
                ViewDimension: D3D11_UAV_DIMENSION_BUFFER,
                Anonymous: D3D11_UNORDERED_ACCESS_VIEW_DESC_0 {
                    Buffer: D3D11_BUFFER_UAV {
                        FirstElement: 0,
                        NumElements: count,
                        Flags: 0,
                    },
                },
                ..Default::default()
            };
            unsafe {
                self.device
                    .CreateUnorderedAccessView(&buffer, Some(&uav), Some(&mut write))
            }
            .map_err(|e| error("CreateUnorderedAccessView", e))?;
        }
        Ok(Storage {
            buffer,
            read,
            write,
            bytes,
            stride,
        })
    }

    pub fn dispatch(
        &mut self,
        kernel: &Kernel,
        inputs: &[&Storage],
        outputs: &[&Storage],
        count: usize,
    ) -> Result<()> {
        let groups = count.div_ceil(64);
        if groups > 65535 {
            return Err(error(
                "dispatch",
                format!("{count} work items exceed one D3D11 grid"),
            ));
        }
        let mut srvs: Vec<_> = inputs.iter().map(|s| Some(s.read.clone())).collect();
        let mut uavs: Vec<_> = outputs.iter().map(|s| s.write.clone()).collect();
        if uavs.iter().any(Option::is_none) {
            return Err(error("dispatch", "missing writable buffer view"));
        }
        // SAFETY: The binding arrays live until unbind. All kernels have
        // 64 lanes and guard the last group against the actual row count.
        unsafe {
            self.context.CSSetShader(&kernel.0, None);
            self.context.CSSetShaderResources(0, Some(&srvs));
            self.context
                .CSSetUnorderedAccessViews(0, uavs.len() as u32, Some(uavs.as_ptr()), None);
            self.context.Dispatch(groups as u32, 1, 1);
            // Release resources before a later pass changes SRV/UAV roles.
            srvs.fill(None);
            uavs.fill(None);
            self.context
                .CSSetUnorderedAccessViews(0, uavs.len() as u32, Some(uavs.as_ptr()), None);
            self.context.CSSetShaderResources(0, Some(&srvs));
        }
        Ok(())
    }

    pub fn read<T: Pod>(&mut self, source: &Storage) -> Result<Vec<T>> {
        if size_of::<T>() != source.stride as usize {
            return Err(error("readback", "output layout mismatch"));
        }
        let mut out = vec![T::zeroed(); (source.bytes / source.stride) as usize];
        let desc = D3D11_BUFFER_DESC {
            ByteWidth: source.bytes,
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..Default::default()
        };
        let mut staging = None;
        unsafe { self.device.CreateBuffer(&desc, None, Some(&mut staging)) }
            .map_err(|e| error("readback.buffer", e))?;
        let staging =
            staging.ok_or_else(|| error("readback.buffer", "staging resource missing"))?;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        let len = size_of_val(out.as_slice());
        // SAFETY: The staging copy has the same byte width as the source.
        // Map waits for queued writes. Copy only into the owned POD slice
        // and release the mapping before leaving this block.
        unsafe {
            self.context.CopyResource(&staging, &source.buffer);
            self.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .map_err(|e| error("readback.map", e))?;
            std::ptr::copy_nonoverlapping(mapped.pData.cast::<u8>(), out.as_mut_ptr().cast(), len);
            self.context.Unmap(&staging, 0);
            self.device
                .GetDeviceRemovedReason()
                .map_err(|e| error("device", e))?;
        }
        Ok(out)
    }
}

fn create(
    adapter: &IDXGIAdapter1,
    info: &mut Adapter,
) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    if info.software {
        return Err(error(
            "adapter",
            "Software rasterizers are not hardware compute devices",
        ));
    }
    let (mut device, mut context) = (None, None);
    // SAFETY: DXGI owns the selected adapter. All pointers refer to stack
    // variables for the duration of the calls. No implicit driver selection.
    unsafe {
        D3D11CreateDevice(
            adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            Default::default(),
            D3D11_CREATE_DEVICE_FLAG(0),
            Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
    }
    .map_err(|e| error("D3D11CreateDevice", e))?;
    let device = device.ok_or_else(|| error("D3D11CreateDevice", "device missing"))?;
    let context = context.ok_or_else(|| error("D3D11CreateDevice", "immediate context missing"))?;
    let mut doubles = D3D11_FEATURE_DATA_DOUBLES::default();
    let mut options = D3D11_FEATURE_DATA_D3D11_OPTIONS::default();
    // SAFETY: Each feature uses its documented structure and exact byte size.
    unsafe {
        device
            .CheckFeatureSupport(
                D3D11_FEATURE_DOUBLES,
                (&mut doubles as *mut D3D11_FEATURE_DATA_DOUBLES).cast(),
                size_of::<D3D11_FEATURE_DATA_DOUBLES>() as u32,
            )
            .map_err(|e| error("D3D11_FEATURE_DOUBLES", e))?;
        device
            .CheckFeatureSupport(
                D3D11_FEATURE_D3D11_OPTIONS,
                (&mut options as *mut D3D11_FEATURE_DATA_D3D11_OPTIONS).cast(),
                size_of::<D3D11_FEATURE_DATA_D3D11_OPTIONS>() as u32,
            )
            .map_err(|e| error("D3D11_FEATURE_D3D11_OPTIONS", e))?;
    }
    info.double_precision = doubles.DoublePrecisionFloatShaderOps.as_bool();
    info.extended_doubles = options.ExtendedDoublesShaderInstructions.as_bool();
    if !info.double_precision || !info.extended_doubles {
        return Err(error(
            "adapter",
            format!(
                "{} lacks D3D11 double precision arithmetic or division",
                info.name
            ),
        ));
    }
    Ok((device, context))
}

impl Device {
    pub fn open(index: u32) -> Result<Self> {
        let adapter =
            unsafe { factory()?.EnumAdapters1(index) }.map_err(|e| error("adapter", e))?;
        let mut info = description(index, &adapter)?;
        let (device, context) = create(&adapter, &mut info)?;
        Ok(Self {
            adapter: info,
            device,
            context,
        })
    }
}

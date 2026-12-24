//! Automatic Windows default playback device switching (FxSound-style).
//!
//! Uses the undocumented `IPolicyConfig::SetDefaultEndpoint` COM interface to
//! temporarily switch Windows' default output to `CABLE Input` while Orbit8D is
//! active, and automatically restores your real headphones on Stop / exit.

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{
        DEVICE_STATE_ACTIVE, eCommunications, eConsole, eMultimedia, eRender, IMMDevice,
        IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        STGM_READ,
    };
    use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR};

    // CPolicyConfigClient CLSID: {870af99c-171d-4f9e-af0d-e63df40c2bc9}
    const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    // IPolicyConfig IID (Win10/11): {f8679f50-850a-41cf-9c72-430f290290c8}
    const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

    #[repr(C)]
    struct IPolicyConfigVtbl {
        // IUnknown (slots 0..=2)
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        // IPolicyConfig (slots 3..=12 unused stubs)
        get_mix_format: *const c_void,
        get_device_format: *const c_void,
        reset_device_format: *const c_void,
        set_device_format: *const c_void,
        get_processing_period: *const c_void,
        set_processing_period: *const c_void,
        get_share_mode: *const c_void,
        set_share_mode: *const c_void,
        get_property_value: *const c_void,
        set_property_value: *const c_void,
        // Slot 13: SetDefaultEndpoint(PCWSTR wszDeviceId, ERole eRole) -> HRESULT
        set_default_endpoint: unsafe extern "system" fn(*mut c_void, PCWSTR, i32) -> HRESULT,
        set_endpoint_visibility: *const c_void,
    }

    #[repr(C)]
    struct RawPolicyConfig {
        vtbl: *const IPolicyConfigVtbl,
    }

    #[derive(Clone, Debug)]
    struct EndpointInfo {
        id: String,
        name: String,
    }

    unsafe fn ensure_com() {
        // Ignore RPC_E_CHANGED_MODE if winit/eframe already initialized COM on this thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    }

    unsafe fn get_device_id(dev: &IMMDevice) -> Result<String, String> {
        let raw = unsafe { dev.GetId() }.map_err(|e| format!("GetId failed: {e}"))?;
        let s = unsafe { raw.to_string() }.map_err(|e| format!("Invalid device ID string: {e}"));
        unsafe { CoTaskMemFree(Some(raw.0 as *const c_void)) };
        s
    }

    unsafe fn get_device_name(dev: &IMMDevice) -> Result<String, String> {
        let store = unsafe { dev.OpenPropertyStore(STGM_READ) }
            .map_err(|e| format!("OpenPropertyStore failed: {e}"))?;
        let prop = unsafe { store.GetValue(&PKEY_Device_FriendlyName) }
            .map_err(|e| format!("GetValue failed: {e}"))?;
        Ok(prop.to_string())
    }

    fn enumerate_render_endpoints() -> Result<Vec<EndpointInfo>, String> {
        unsafe {
            ensure_com();
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("MMDeviceEnumerator failed: {e}"))?;
            let collection = enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                .map_err(|e| format!("EnumAudioEndpoints failed: {e}"))?;
            let count = collection
                .GetCount()
                .map_err(|e| format!("GetCount failed: {e}"))?;

            let mut out = Vec::with_capacity(count as usize);
            for i in 0..count {
                if let Ok(dev) = collection.Item(i) {
                    if let (Ok(id), Ok(name)) = (get_device_id(&dev), get_device_name(&dev)) {
                        out.push(EndpointInfo { id, name });
                    }
                }
            }
            Ok(out)
        }
    }

    pub fn get_default_output_id() -> Result<String, String> {
        unsafe {
            ensure_com();
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("MMDeviceEnumerator failed: {e}"))?;
            let dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .map_err(|e| format!("GetDefaultAudioEndpoint failed: {e}"))?;
            get_device_id(&dev)
        }
    }

    pub fn set_default_output_id(device_id: &str) -> Result<(), String> {
        unsafe {
            ensure_com();
            let unk: IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)
                .map_err(|e| format!("PolicyConfigClient create failed: {e}"))?;

            let mut raw_ptr: *mut c_void = std::ptr::null_mut();
            let qhr = unk.query(&IID_POLICY_CONFIG, &mut raw_ptr);
            if qhr.is_err() || raw_ptr.is_null() {
                return Err(format!("IPolicyConfig QueryInterface failed: {qhr:?}"));
            }

            let obj = raw_ptr as *mut RawPolicyConfig;
            let vtbl = &*(*obj).vtbl;

            let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
            let pcw = PCWSTR(wide.as_ptr());

            let mut last_err = Ok(());
            for role in [eConsole, eMultimedia, eCommunications] {
                let res = (vtbl.set_default_endpoint)(raw_ptr, pcw, role.0);
                if res.is_err() {
                    last_err = Err(format!("SetDefaultEndpoint failed: {res:?}"));
                }
            }
            (vtbl.release)(raw_ptr);
            last_err
        }
    }

    /// Find the active `CABLE Input` virtual playback endpoint ID.
    pub fn find_virtual_cable_input_id() -> Result<Option<(String, String)>, String> {
        let eps = enumerate_render_endpoints()?;
        Ok(eps
            .into_iter()
            .find(|e| {
                let l = e.name.to_lowercase();
                l.contains("cable input") || l.contains("vb-audio virtual cable")
            })
            .map(|e| (e.id, e.name)))
    }
}

#[cfg(windows)]
pub use imp::{find_virtual_cable_input_id, get_default_output_id, set_default_output_id};

#[cfg(not(windows))]
pub fn get_default_output_id() -> Result<String, String> {
    Err("Windows-only feature".to_string())
}

#[cfg(not(windows))]
pub fn set_default_output_id(_device_id: &str) -> Result<(), String> {
    Err("Windows-only feature".to_string())
}

#[cfg(not(windows))]
pub fn find_virtual_cable_input_id() -> Result<Option<(String, String)>, String> {
    Ok(None)
}

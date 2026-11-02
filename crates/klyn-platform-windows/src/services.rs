//! Serviços do Windows (somente leitura) via Service Control Manager.

use klyn_core::plan::ServiceStartMode;
use klyn_platform::model::{Access, ServiceInfo, ServiceState};
use klyn_platform::{PlatformError, ServiceControl};
use windows::Win32::Foundation::ERROR_MORE_DATA;
use windows::Win32::System::Services::{
    CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW, QueryServiceConfigW,
    ENUM_SERVICE_STATUS_PROCESSW, QUERY_SERVICE_CONFIGW, SC_ENUM_PROCESS_INFO,
    SC_MANAGER_ENUMERATE_SERVICE, SERVICE_AUTO_START, SERVICE_BOOT_START, SERVICE_DEMAND_START,
    SERVICE_DISABLED, SERVICE_QUERY_CONFIG, SERVICE_RUNNING, SERVICE_STATE_ALL, SERVICE_STOPPED,
    SERVICE_SYSTEM_START, SERVICE_WIN32,
};

#[derive(Debug, Default)]
pub struct WindowsServices;

struct Scm(windows::Win32::System::Services::SC_HANDLE);

impl Drop for Scm {
    fn drop(&mut self) {
        // SAFETY: handle válido, fechado uma única vez.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

fn start_mode(scm: &Scm, name: &windows::core::PCWSTR) -> Access<ServiceStartMode> {
    // SAFETY: `name` aponta para o buffer do SCM, válido durante a enumeração.
    let svc = match unsafe { OpenServiceW(scm.0, *name, SERVICE_QUERY_CONFIG) } {
        Ok(h) => Scm(h),
        Err(_) => return Access::Denied,
    };
    let mut needed = 0u32;
    // SAFETY: primeira chamada só descobre o tamanho necessário.
    let _ = unsafe { QueryServiceConfigW(svc.0, None, 0, &mut needed) };
    if needed == 0 {
        return Access::Unavailable {
            reason: "QueryServiceConfigW sem tamanho".into(),
        };
    }
    // u64 garante o alinhamento exigido por QUERY_SERVICE_CONFIGW.
    let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
    let cfg = buf.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    // SAFETY: `buf` tem ao menos `needed` bytes e alinhamento de 8.
    if unsafe { QueryServiceConfigW(svc.0, Some(cfg), needed, &mut needed) }.is_err() {
        return Access::Unavailable {
            reason: "QueryServiceConfigW falhou".into(),
        };
    }
    // SAFETY: a chamada acima preencheu a estrutura.
    let kind = unsafe { (*cfg).dwStartType };
    match kind {
        k if k == SERVICE_AUTO_START || k == SERVICE_BOOT_START || k == SERVICE_SYSTEM_START => {
            Access::Available(ServiceStartMode::Automatic)
        }
        k if k == SERVICE_DEMAND_START => Access::Available(ServiceStartMode::Manual),
        k if k == SERVICE_DISABLED => Access::Available(ServiceStartMode::Disabled),
        _ => Access::Unavailable {
            reason: "tipo de início desconhecido".into(),
        },
    }
}

impl ServiceControl for WindowsServices {
    fn services(&self) -> klyn_platform::Result<Vec<ServiceInfo>> {
        // SAFETY: nomes nulos selecionam a máquina local e o banco ativo.
        let scm = unsafe { OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) }
            .map(Scm)
            .map_err(|e| PlatformError::Os(format!("OpenSCManagerW falhou: {e}")))?;

        let mut buf: Vec<u64> = vec![0; 1 << 14];
        let mut resume = 0u32;
        let mut out = Vec::new();
        loop {
            let (mut needed, mut count) = (0u32, 0u32);
            // SAFETY: o slice cobre exatamente a memória de `buf`, que vive durante a chamada.
            let bytes = unsafe {
                std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<u8>(), buf.len() * 8)
            };
            // SAFETY: `bytes` cobre o buffer inteiro; ponteiros de saída são locais válidos.
            let result = unsafe {
                EnumServicesStatusExW(
                    scm.0,
                    SC_ENUM_PROCESS_INFO,
                    SERVICE_WIN32,
                    SERVICE_STATE_ALL,
                    Some(bytes),
                    &mut needed,
                    &mut count,
                    Some(&mut resume),
                    None,
                )
            };
            let more = matches!(&result, Err(e) if e.code() == ERROR_MORE_DATA.to_hresult());
            if let Err(e) = &result {
                if !more {
                    return Err(PlatformError::Os(format!(
                        "EnumServicesStatusExW falhou: {e}"
                    )));
                }
            }
            let entries = buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>();
            for i in 0..count as usize {
                // SAFETY: o SCM preencheu `count` entradas no início do buffer.
                let e = unsafe { &*entries.add(i) };
                // SAFETY: os nomes apontam para strings terminadas em zero dentro do buffer.
                let name = unsafe { e.lpServiceName.to_string() }.unwrap_or_default();
                let display = unsafe { e.lpDisplayName.to_string() }.unwrap_or_default();
                let state = match e.ServiceStatusProcess.dwCurrentState {
                    s if s == SERVICE_RUNNING => ServiceState::Running,
                    s if s == SERVICE_STOPPED => ServiceState::Stopped,
                    _ => ServiceState::Other,
                };
                out.push(ServiceInfo {
                    start_mode: start_mode(&scm, &windows::core::PCWSTR(e.lpServiceName.0)),
                    name,
                    display_name: display,
                    state,
                });
            }
            if !more {
                break;
            }
            if needed as usize > buf.len() * 8 {
                buf = vec![0; (needed as usize).div_ceil(8) + 1024];
                resume = 0;
                out.clear();
            }
        }
        Ok(out)
    }
}
